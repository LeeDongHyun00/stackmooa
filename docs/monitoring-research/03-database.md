# 데이터베이스: 감시 항목 조사

> 조사일 2026-12-21 · 조사 자료(제안)이며 최종 결정은 PRD를 따른다. "(미확인)"은 공식 문서로 확인하지 못한 내용이다.

## 범위
Supabase DB, AWS RDS, 직접 운영하는 Postgres를 다룬다. 수집 경로는 세 가지다. ① 읽기 전용 모니터링 계정으로 접속해 pg_stat_* 뷰 조회 ② 공급자 API(Supabase Management API의 로그·Prometheus 메트릭, RDS CloudWatch) ③ 자체 서버는 SSH로 Postgres 로그 파일 읽기.
Supabase Auth·Storage·Realtime은 'Supabase 플랫폼' 영역이, 백업·사용량·요금은 '운영 공통' 영역이 맡는다.

## 1. 감시 항목

| 항목 | 잡아내는 실무 문제 | 수집 방법 | 필요 권한·제약 | 기본 판단 기준 | 흐름도 표현 | 난이도 | 제안 |
|---|---|---|---|---|---|---|---|
| DB 접속 가능 여부·응답 시간 | DB 다운, 네트워크·방화벽 차단, 인증 실패 | `SELECT 1` 왕복 시간 측정 | 모니터링 계정 하나면 된다. Supabase 직접 연결은 IPv6 전용이므로 풀러 사용 | 연속 2회 실패 시 위험. 왕복 시간이 평소 대비 3배면 주의 | DB 노드 회색 또는 빨강, 앱→DB 연결선 끊김 | 하 | P0 |
| 연결 수 대 max_connections | 연결 고갈로 "too many clients" 발생, 서버리스 함수가 연결을 폭증시킴 | `pg_stat_activity` count, `SHOW max_connections`. RDS는 DatabaseConnections | pg_monitor(다른 세션 정보 열람에 필요) | 80% 주의, 90% 위험 | DB 노드에 게이지 링 표시, 앱→DB 연결선 굵기는 연결 수 | 하 | P0 |
| 상태별 세션 (active, idle, idle in transaction) | 트랜잭션을 열어 둔 채 방치한 코드 때문에 락을 잡고 연결이 샘 | `pg_stat_activity` state별 count와 `now()-xact_start` | pg_monitor | idle in transaction 세션이 1분 넘게 지속되면 주의 | DB 노드 옆에 "멈춘 연결 N개" 배지 | 하 | P0 |
| 풀러 포화 (Supavisor, PgBouncer) | 풀에서 대기가 생겨 API 지연·타임아웃 발생 | Supabase Prometheus 메트릭(Supavisor 계열, 지표명 미확인). PgBouncer는 `SHOW POOLS`의 cl_waiting | Supabase는 Management API 토큰(Logs 읽기 권한). PgBouncer 관리 DB는 stats_users 등록 필요 | 대기 클라이언트 0 초과 상태가 1분 지속되면 주의 | 앱과 DB 사이 풀러 노드에 대기열 점 표시 | 중 | P1 |
| 락 대기·차단 체인 | 마이그레이션이나 긴 UPDATE가 전체 요청을 멈춤 | `pg_stat_activity` wait_event_type='Lock'과 `pg_blocking_pids(pid)` | pg_monitor | 대기 세션이 10초 넘게 지속되면 주의, 차단 체인 길이 3 이상이면 위험 | DB 노드 자물쇠 아이콘. 클릭하면 "A가 B를 막음" 체인 표시 | 중 | P0 |
| 데드락 | 동시 처리 순서 문제로 트랜잭션 실패 | `pg_stat_database.deadlocks` 증분, 로그 SQLSTATE 40P01 | pg_monitor | 증분이 1 이상이면 알림 | DB 노드에 번개 표시 | 하 | P0 |
| 긴 트랜잭션·긴 쿼리 | vacuum 정체, bloat, 락 장기 점유 | `pg_stat_activity`에서 `now()-xact_start`가 가장 긴 세션 | pg_monitor. 쿼리 문자열은 화면에서 마스킹 | 5분 주의, 30분 위험 | DB 노드에 타이머 배지 | 하 | P0 |
| 느린 쿼리 Top N (pg_stat_statements) | 특정 쿼리가 CPU와 IO를 독점함, 배포 뒤 성능 회귀 | `pg_stat_statements`의 total_exec_time, mean_exec_time, calls 스냅샷 차이 | 확장 필요(Supabase 기본 활성화 미확인). pg_read_all_stats는 pg_monitor에 포함 | 쿼리별 평균 시간이 평소 대비 2배, 또는 상위 1개가 전체 시간의 50% 이상 | 앱→DB 연결선 색은 평균 지연. 클릭하면 Top 5 | 중 | P0 |
| 캐시 적중률 | 메모리 부족이나 워킹셋 증가로 디스크 IO가 급증 | `pg_stat_database`의 blks_hit/(blks_hit+blks_read) 증분 | pg_monitor | 99% 미만 주의, 95% 미만 위험(OLTP 기준) | DB 노드 툴팁 | 하 | P1 |
| 인덱스 누락 의심 | 테이블이 커지면서 seq scan이 늘어 지연 | `pg_stat_user_tables`의 seq_scan, seq_tup_read, idx_scan, n_live_tup | 통계만 보면 되고 테이블 데이터 권한은 필요 없음 | 1만 행 넘는 테이블에서 seq_scan 비율 50% 이상 | 점검 카드로 표시(흐름도에는 표시 안 함) | 중 | P1 |
| 테이블·인덱스 크기, 미사용 인덱스 | 디스크 증가, 쓰기 부하 | `pg_total_relation_size`, `pg_stat_user_indexes.idx_scan=0` | pg_monitor. 일 1회 수집 | 일 증가율이 평소 대비 3배면 주의 | DB 노드 크기 추이 스파크라인 | 하 | P1 |
| dead tuple·bloat 추정 | 성능 저하, 디스크 낭비 | `n_dead_tup/n_live_tup`, `last_autovacuum`. 정밀 bloat 추정 쿼리는 무거움 | pg_monitor | dead 비율 20% 이상이고 autovacuum이 24시간 넘게 없으면 주의 | 점검 카드 | 중 | P1 |
| 트랜잭션 ID wraparound | 방치하면 DB가 쓰기를 거부함(치명) | `max(age(datfrozenxid))` from pg_database. RDS는 MaximumUsedTransactionIDs | pg_monitor | 5억 주의, 10억 위험(한계 약 21억) | DB 노드 빨간 경고 | 하 | P0 |
| 디스크 용량 | 디스크가 차면 DB가 멈춤. Supabase는 디스크 사용률이 95%가 되면 읽기 전용 모드로 전환됨(문서 확인. Free 디스크는 2GB) | `pg_database_size`. Supabase 메트릭의 디스크 지표, RDS FreeStorageSpace, 자체 서버는 SSH `df` | 메트릭 토큰, CloudWatch 읽기 권한, SSH | 사용률 80% 주의, 90% 위험. 소진 예상일 7일 이내면 위험 | DB 노드 하단 용량 바 | 하 | P0 |
| 복제 지연·복제 슬롯 | 읽기 복제본의 오래된 데이터, 끊긴 슬롯 때문에 WAL이 쌓여 디스크가 참 | `pg_stat_replication`의 replay_lag, `pg_replication_slots`의 active와 retained WAL. RDS는 ReplicaLag, OldestReplicationSlotLag | pg_monitor | 지연 30초 주의. 비활성 슬롯 보유 WAL 1GB 이상이면 위험 | 주 DB→복제본 연결선 점선과 지연 초 표시 | 중 | P1 |
| DB 에러 로그 분류 | 멱등성 실패(23505), 타임아웃(57014), 권한 오류(42501), 연결 거부(53300) | Supabase는 Management API logs 엔드포인트에 SQL로 `log_attributes['parsed.sql_state_code']` 집계. 자체 서버는 SSH로 로그 파일 읽기. RDS는 DownloadDBLogFilePortion | Management API 토큰, 자체 서버는 로그 읽기 권한. 한 번에 24시간 이내 범위만 조회 | SQLSTATE별 분당 건수가 평소 대비 3배면 주의 | 앱→DB 연결선에 빨간 점(에러) 흐름 | 중 | P0 |
| 체크포인트·WAL 생성량 | 대량 쓰기, 체크포인트 폭주에 따른 IO 급증 | `pg_stat_bgwriter` 또는 `pg_stat_checkpointer`(PG17 이상), `pg_stat_wal` | pg_monitor. 버전마다 뷰 이름이 다름 | 요청형 체크포인트 비율 증가, WAL 생성량이 평소 대비 3배 | DB 노드 툴팁 | 중 | P2 |
| 인스턴스 CPU·메모리·IO | DB 서버 자원 포화 | Supabase Prometheus 메트릭, RDS CPUUtilization·FreeableMemory·DiskQueueDepth·BurstBalance, 자체 서버는 SSH | 메트릭 토큰, CloudWatch 읽기 권한 | CPU 85%가 5분 지속되면 주의, BurstBalance 20% 미만이면 위험 | DB 노드 배경색 | 중 | P0 |
| 보안 설정 점검 | 공개 스키마 테이블에 RLS 미적용, 과도한 권한 | `pg_class.relrowsecurity` 조회, 역할 목록 조회 | 카탈로그 읽기 권한 | RLS가 꺼진 public 테이블이 하나라도 있으면 경고 | 점검 카드 | 중 | P1(Supabase 플랫폼 영역과 경계 조율) |
| 쿼리 실행계획 자동 수집(auto_explain) | 느린 쿼리의 원인 분석 | `auto_explain` 로그 | 설정 변경 필요, 오버헤드 있음 | 해당 없음 | 해당 없음 | 상 | 제외(사용자 안내만) |

- 수집 방법: 구체적인 명령, API 엔드포인트, SQL, 로그 파일 경로
- 기본 판단 기준: 임계값 또는 평소 대비 기준
- 흐름도 표현: 구조도의 어느 노드·연결에 어떻게 보이는지
- 난이도: 하/중/상
- 제안: P0(첫 버전 필수) / P1(다음 버전) / P2(이후) / 제외(이 제품 방식으로는 어렵거나 가치 대비 비용이 큼)

## 2. 실무 문제 점검 후보

| 문제 | 감지 근거(데이터 패턴) | 초보자용 한 줄 설명 | AI 추천에 넘길 정보 |
|---|---|---|---|
| 중복 요청·멱등성 실패 | 23505(unique_violation)가 특정 제약에 몰려 급증하고, 같은 시간대에 POST 재시도가 증가 | "같은 주문이 두 번 들어오려다 DB가 막았어요" | 제약 이름, 테이블, 분당 건수 추이, 관련 엔드포인트 |
| 연결 누수 | idle in transaction이 증가하고 연결 수가 계단식으로 상승, 재배포 뒤 초기화 | "DB 연결을 빌려 가고 돌려주지 않는 코드가 있어요" | 상태별 세션 수, application_name, 가장 오래된 세션 시간 |
| 서버리스 연결 폭증 | 트래픽 급증과 동시에 연결 수가 max에 근접하고 53300 발생 | "요청마다 새로 DB에 접속해서 자리가 모자라요" | 접속 경로(직접 연결 또는 풀러), 포트(5432/6543), 연결 수 추이 |
| 락 경합·핫 로우 | 같은 테이블에 Lock 대기 반복, 데드락 증분 | "여러 요청이 같은 데이터를 동시에 고치려고 줄 서 있어요" | 차단 체인, 대기 쿼리(마스킹), 테이블명 |
| 마이그레이션 중 전체 정지 | ALTER나 CREATE INDEX(CONCURRENTLY 아님)가 AccessExclusiveLock을 잡고 대기열이 형성 | "테이블 구조를 바꾸는 동안 모두가 기다리고 있어요" | 블로커 쿼리 종류, 대기 세션 수, 경과 시간 |
| 느린 쿼리 회귀 | 배포 시각 이후 특정 queryid의 평균 시간이 2배 이상 증가 | "어제부터 이 조회가 2배 느려졌어요" | 정규화된 쿼리, 평균·호출 수 전후 비교, 관련 테이블의 seq scan 통계 |
| vacuum 정체와 wraparound 위험 | xid age 증가, 장기 트랜잭션 존재, last_autovacuum이 오래됨 | "DB 청소가 막혀서 언젠가 쓰기가 멈출 수 있어요" | xid age, 가장 오래된 트랜잭션, dead 비율 상위 테이블 |
| 디스크 소진 임박 | 일 증가율로 계산한 소진 예상일이 7일 이내, 비활성 복제 슬롯 존재 | "이 속도면 5일 뒤 DB 저장 공간이 가득 차요" | 크기 상위 테이블과 인덱스, 증가율, 슬롯 상태 |

## 3. 평소 대비 감지에 좋은 지표
- `pg_stat_statements` calls 증분(초당 쿼리 수): 트래픽 급증이 DB까지 닿았는지 직접 보여 준다.
- 쿼리별 mean_exec_time: 배포 뒤 회귀를 queryid 단위로 비교할 수 있다.
- SQLSTATE별 에러 건수(23505, 57014, 40P01): 시간대별 기준선과 비교하기 좋다.
- 활성 연결 수(시간대·요일별 기준선): 새벽 급증 같은 이상을 잡는다.
- DB 크기 일 증가량: 데이터 폭증이나 로그성 테이블 방치를 잡는다.

## 4. 앱이 꺼져 있던 동안 소급 수집할 수 있는 데이터
- Supabase Postgres 로그(Management API logs 엔드포인트): Free 1일, Pro 7일, Team 28일, Enterprise 90일 보존. 한 번에 24시간 이내 범위만 조회할 수 있어 창을 나눠 가져온다.
- `pg_stat_statements`·`pg_stat_database` 누적 카운터: 마지막 스냅샷과의 차이로 꺼져 있던 동안의 합계를 얻는다. 시간 분포는 알 수 없고, 통계 리셋이나 재시작 시 끊긴다.
- RDS CloudWatch 메트릭: 1분 단위는 15일, 5분 단위는 63일 보존(CloudWatch 일반 정책). GetMetricData 호출은 유료다.
- RDS 로그 파일(DownloadDBLogFilePortion): 보존 기간은 파라미터 rds.log_retention_period를 따르며 기본 3일이다(미확인).
- 자체 서버 Postgres 로그 파일: logrotate 설정에 따른다.
- Supabase Prometheus 메트릭: 현재 값만 반환하므로 소급할 수 없다.

## 5. 구현할 때 주의할 점
- **연결 경로**: Supabase 직접 연결(db.<ref>.supabase.co:5432)은 Free·Pro에서 IPv6 전용이다. 사용자 PC와 ISP 대부분이 IPv4라서 세션 풀러(5432, 사용자명 `role.<ref>`)를 기본으로 쓴다. 트랜잭션 풀러(6543)는 세션 상태가 유지되지 않는다. 모니터링은 연결 1개를 오래 유지하는 세션 모드가 맞다.
- **모니터링 계정**: Supabase에서 postgres 역할이 pg_read_all_stats를 직접 부여할 수는 없지만 pg_monitor는 부여할 수 있다는 커뮤니티 보고가 있다(미확인). 공식 문서에 근거가 없으므로 첫 실행 마법사에서 `CREATE ROLE ... LOGIN; GRANT pg_monitor` 스크립트를 실행한 뒤 실제 조회로 권한을 검증한다. NOINHERIT로 만든 역할은 PG15 이상에서 통계를 읽지 못한다.
- **자체 부하**: 모니터링 연결은 1개만 쓰고 `statement_timeout`과 `application_name`을 지정한다. 수집 주기는 활동 30초, 통계 1분, 크기와 bloat 1일로 둔다. `pg_stat_statements`는 상위 N개만 가져온다. 무거운 bloat 추정 쿼리와 전체 테이블 순회는 피한다.
- **Supabase API 제한**: 메트릭 API는 사용자·프로젝트당 분당 10회로 제한된다. 로그 쿼리는 `select *`와 `count(*)`를 거부하므로 명시적 컬럼, limit, 좁은 시간 범위로 조회한다. 접근 토큰의 기본 만료는 7일이므로 만료 안내 UX가 필요하다.
- **민감정보**: `pg_stat_activity.query`와 로그에는 이메일이나 토큰 같은 리터럴이 들어 있을 수 있다. 로컬 저장 전과 AI 전송 전에 마스킹하고, 기본값은 정규화된 쿼리만 보내는 것으로 한다.
- **버전 차이와 비용**: PG17에서 체크포인트 통계가 `pg_stat_checkpointer`로 옮겨 가는 등 뷰가 버전마다 다르므로 `server_version_num`으로 쿼리를 분기한다. RDS는 SQL 직접 조회를 우선하고 CloudWatch는 저빈도로만 호출해 요금을 억제한다.

## 참고 문서
- https://supabase.com/docs/guides/database/connecting-to-postgres
- https://supabase.com/docs/guides/telemetry/logs
- https://supabase.com/docs/guides/telemetry/advanced-log-filtering
- https://supabase.com/docs/guides/telemetry/metrics
- https://supabase.com/docs/guides/troubleshooting/insufficient-privilege-when-accessing-pgstatstatements-e5M_EQ
- https://www.postgresql.org/docs/18/predefined-roles.html
- https://docs.aws.amazon.com/AmazonRDS/latest/UserGuide/rds-metrics.html
