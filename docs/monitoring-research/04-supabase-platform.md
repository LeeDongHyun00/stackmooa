# Supabase 플랫폼: 감시 항목 조사

> 조사일 2026-12-21 · 조사 자료(제안)이며 최종 결정은 PRD를 따른다. "(미확인)"은 공식 문서로 확인하지 못한 내용이다.

## 범위
Supabase에서 DB 내부 지표를 뺀 서비스(Auth, Storage, Edge Functions, Realtime, Data API)와 프로젝트 수준 상태(헬스, 일시정지, Advisors, 상태 페이지, 메트릭 엔드포인트)를 다룬다. 수집은 Management API(`https://api.supabase.com`)와 스코프 지정 개인 액세스 토큰(Scoped PAT, 읽기 전용 권한만)을 기본으로 한다. Postgres 내부 지표는 '데이터베이스', 사용량·요금은 '운영 공통' 문서가 맡는다.

## 1. 감시 항목

| 항목 | 잡아내는 실무 문제 | 수집 방법 | 필요 권한·제약 | 기본 판단 기준 | 흐름도 표현 | 난이도 | 제안 |
|---|---|---|---|---|---|---|---|
| 프로젝트 상태 | 무료 플랜 일시정지(INACTIVE), 복원·업그레이드 중 접속 불가 | `GET /v1/projects/{ref}` 의 status | Scoped PAT: Project settings(읽기) | ACTIVE_HEALTHY 아님 → 위험 | Supabase 노드 전체 회색+자물쇠 아이콘 | 하 | P0 |
| 서비스별 헬스 | auth·rest·realtime·storage·pooler 중 일부만 죽은 부분 장애 | `GET /v1/projects/{ref}/health?services=auth,db,pooler,realtime,rest,storage` | Project settings(읽기), 120회/분 | status=UNHEALTHY 2회 연속 → 위험, COMING_UP 5분 지속 → 주의 | Supabase 노드 안 하위 칩(Auth/REST/Storage…)별 초록·빨강 | 하 | P0 |
| 무료 플랜 일시정지 위험 | 7일 저활동 → 자동 일시정지, 데모·사이드 프로젝트가 조용히 멈춤 | 플랜(조직 정보) + `usage.api-counts?interval=7day`(기록 없는 날은 행이 빠지므로 0으로 채운다) | Usage analytics·Organization settings(읽기), 10회/분(실측) | Free이고 최근 5일 요청 거의 0 → "의심"으로만 표시. 공식 기준 수치가 없어 정지 날짜는 말하지 않는다 | 노드 위 모래시계 배지 | 중 | P0 |
| Security Advisors | RLS 꺼진 public 테이블, 정책 없는 RLS, 노출된 auth.users, security definer view, 유출 키 | `GET /v1/projects/{ref}/advisors/security` (lints 배열) | Advisors(읽기). 실험적 API(변경 가능) | level=ERROR → 위험, WARN → 주의. 새 lint 등장 시 알림 | Supabase→클라이언트 연결선에 방패 경고 | 하 | P0 |
| Performance Advisors | 인덱스 없는 FK, 중복 인덱스, auth_rls_initplan(RLS 성능) | `GET /v1/projects/{ref}/advisors/performance` | Advisors(읽기) | WARN 이상 건수 증가 시 주의(즉시 알림 X, 일일 요약) | DB 노드 노란 점+건수 | 하 | P1 |
| 헬스 계열 lint | Data API·Auth·Storage·Edge 에러율 급증, 연결 한도 도달, Realtime 동시 접속 한도 근접 | 같은 advisors 응답의 categories=HEALTH (log_*_error_rate_high, db_connection_limit_reached, realtime_concurrent_users_near_limit 등) | Advisors(읽기). 판정 기준은 Supabase 측(미확인). 정상 프로젝트 실측에서는 0건이라, 문제가 있을 때 오는지 미확인 → v0.1은 로그·지표로 직접 판단 | 해당 lint 출현 즉시 위험 | 해당 하위 칩 빨강 깜빡임 | 하 | P0 |
| Data API(PostgREST) 오류·지연 | 4xx/5xx 급증, 느린 쿼리로 응답 지연, 스키마 캐시 오류(PGRST) | `GET /v1/projects/{ref}/analytics/endpoints/logs?sql=...` 로 API 게이트웨이 로그 집계(상태코드·경로·응답시간) | Logs(읽기). 1회 조회 범위 최대 24시간, 10회/분(2026-12-22 실측 헤더, 문서에는 없음). `logs` 테이블 하나에서 `source='edge_logs'`로 거르고, 필드는 `log_attributes['response.status_code']`처럼 읽는다 | 5xx 비율 2% 이상 또는 평소 대비 3배 → 위험 | 사용자→Supabase 연결선: 굵기=요청량, 빨간 점=5xx | 중 | P0 |
| 요청량 추이 | 트래픽 급증·급감(배포 실패, 봇, 크롤러) | `GET .../analytics/endpoints/usage.api-requests-count`, `usage.api-counts` (서비스별 rest/auth/storage/realtime 분리) | Usage analytics(읽기), 10회/분(실측. 문서는 30회) | 같은 요일·시간대 평균 대비 ±3배 | 연결선 굵기·애니메이션 속도 | 하 | P0 |
| Auth 실패·레이트 리밋 | 로그인 실패 급증(크리덴셜 스터핑), 429, 토큰 갱신 폭주(클라이언트 버그) | logs 엔드포인트로 Auth 로그 집계(상태·경로 /token /otp /verify) | Logs(읽기). `source='auth_logs'`(실측 확인) | 로그인 실패율 30% 이상, 429 발생, /token 요청 평소 3배 | Auth 칩 주황 + 자물쇠 깜빡임 | 중 | P0 |
| Auth 이메일 발송 실패 | 기본 SMTP 시간당 2통 한도 초과로 가입·비번 재설정 메일 미발송 | Auth 로그에서 메일 발송 오류 문자열 + Auth config로 커스텀 SMTP 사용 여부 확인 | Logs + Auth config(읽기). 오류 문자열 형식 (미확인) | 기본 SMTP 사용+운영 중 → 주의(설정 점검), 발송 오류 1건 이상 → 위험 | Auth 칩 옆 편지 아이콘 빨강 | 중 | P1 |
| Edge Functions 에러·실행시간 | 함수 5xx·타임아웃·부트 오류, 콜드스타트 지연, 무한 재호출 | 목록 `GET /v1/projects/{ref}/functions`, 통계 `GET .../analytics/endpoints/functions.combined-stats?interval=&function_id=`, 상세는 logs(`source`가 function_edge_logs, function_logs) | Edge Functions + Usage analytics + Logs(읽기). interval은 15min·1hr·3hr·1day | 에러율 5% 이상, p95 실행시간 평소 2배, 호출 수 평소 5배 | Edge Functions 노드(함수별 작은 점), 빨간 점=에러 | 중 | P0 |
| 함수 배포 변경 감지 | "방금 배포 후 에러" 상관관계 파악 | 함수 목록의 version·updated_at 변화 비교 | Edge Functions(읽기) | 배포 직후 10분 내 에러율 상승 → 원인 후보로 표시 | 타임라인에 배포 마커 | 하 | P1 |
| Storage 오류 | 업로드 실패(용량 초과·MIME 제한), 403(정책 누락), 5xx | logs 엔드포인트로 Storage 로그 집계, 버킷 목록 `GET .../storage/buckets` | Logs + Storage(읽기). 버킷별 사용 용량은 Management API로 불가(미확인), 용량은 '운영 공통' | 4xx 중 403 급증 → 주의, 5xx 1% 이상 → 위험 | Storage 칩, 빨간 점=5xx | 중 | P1 |
| 공개 버킷 노출 | 개인 파일이 public 버킷에 저장 | 버킷 목록의 public 플래그 | Storage(읽기) | public 버킷 새로 생김 → 정보성 알림 | 방패 아이콘 | 하 | P1 |
| Realtime 연결·오류 | 동시 연결 한도 근접, 채널 가입 실패, 인증 타임아웃, postgres_changes 폭주 | advisors HEALTH lint(realtime_*) + logs로 Realtime 로그 집계 | Advisors + Logs(읽기). 동시 연결 수 실시간 값은 (미확인) | lint 출현 → 위험, 오류 로그 평소 3배 → 주의 | 사용자↔Realtime 양방향 점선, 굵기=연결 수 | 중 | P1 |
| Prometheus 메트릭(약 200개 시계열) | CPU·IO·WAL·연결 수 등 인스턴스 상태 | `GET /v1/projects/{ref}/analytics/metrics` (Bearer Scoped PAT. 옛 경로 `/analytics/endpoints/metrics`는 deprecated) | Logs(읽기), 10회/분(같은 프로젝트 모든 스크레이퍼가 공유), 베타. 대체 경로 `/customer/v1/privileged/metrics` 는 secret 키 필요 → 쓰지 않음 | 해석은 '데이터베이스' 영역 기준 사용 | DB 노드 게이지 | 중 | P0(수집 통로만) |
| Supabase 상태 페이지 | 내 문제인지 Supabase 전체 장애인지 구분 | `https://status.supabase.com/api/v2/`의 `components.json`과 `incidents.json` (실측. `summary.json`은 형식이 바뀌어 믿지 않는다) | 인증 불필요. 서비스·리전 대응 정보와 사고의 영향 컴포넌트 정보 없음 | 해결되지 않은 사고의 제목·본문에 내 리전 이름 → "Supabase 쪽 장애 가능성" 표시 | Supabase 노드 바깥 구름 아이콘 | 하 | P0 |
| 네트워크 제한·SSL 설정 | DB가 전 세계에 열림, SSL 미강제 | advisors lint(network_restrictions_not_set, ssl_not_enforced) | Advisors(읽기) | lint 출현 → 주의 | DB 노드 입구 방패 | 하 | P1 |
| Auth 보안 설정 | 유출 비밀번호 보호 꺼짐, MFA 미설정, OTP 만료 과다 | advisors lint(auth_*) 또는 `GET .../config/auth` | Advisors 또는 Auth config(읽기) | lint 출현 → 주의(일일 요약) | Auth 칩 방패 | 하 | P1 |
| 트레이스·로그 드레인 | 요청 단위 원인 추적, 장기 보관 | `v2-get-trace`, 로그 드레인(Team 이상 추정, 미확인) | Logs. 드레인은 쓰기 작업이므로 사용자 직접 설정 | - | - | 상 | 제외(v0.1) |

범례
- 수집 방법: 구체적인 API 엔드포인트, 로그 SQL(ClickHouse 문법) 등
- 기본 판단 기준: 임계값 또는 평소 대비 기준(초기값이며 사용자가 조정)
- 흐름도 표현: 구조도의 어느 노드·연결에 어떻게 보이는지
- 난이도: 하/중/상
- 제안: P0(첫 버전 필수) / P1(다음 버전) / P2(이후) / 제외

## 2. 실무 문제 점검 후보

| 문제 | 감지 근거(데이터 패턴) | 초보자용 한 줄 설명 | AI 추천에 넘길 정보 |
|---|---|---|---|
| RLS 누락으로 데이터 공개 | security lint rls_disabled_in_public, rls_enabled_no_policy, policy_exists_rls_disabled | "누구나 이 테이블을 읽고 쓸 수 있어요" | lint name·detail·remediation, 테이블명(데이터 값 제외) |
| 크리덴셜 스터핑·무차별 로그인 | /token 실패율 급증, 소수 IP에 집중, 429 증가 | "누군가 비밀번호를 마구 넣어 보고 있어요" | 시간대별 실패 수, IP 분포(마스킹), 현재 레이트 리밋 설정 |
| 토큰 갱신 폭주(클라이언트 버그) | /token refresh 요청이 사용자 수 대비 비정상적으로 많음 | "앱이 로그인 갱신을 너무 자주 요청해요" | 요청 수 추이, user-agent 분포, 최근 배포 시각 |
| 가입·재설정 메일 미발송 | 기본 SMTP 사용 + 발송 오류·한도 초과 로그 | "인증 메일이 안 가서 가입이 막혀요" | SMTP 설정 여부, 오류 건수, 시간당 가입 시도 수 |
| 중복 처리(멱등성 결여) | 같은 Edge Function이 짧은 간격으로 동일 경로 다회 호출, 재시도 후 2xx 중복 | "결제·주문이 두 번 처리됐을 수 있어요" | 함수명, 호출 간격 분포, 재시도·타임아웃 비율(본문 제외) |
| 함수 타임아웃·콜드스타트 | 실행시간 p95 급등, 부트 오류, 배포 직후 에러율 상승 | "서버 함수가 느려지거나 시작에 실패해요" | combined-stats 추이, 배포 시각, 에러 메시지 상위 5개 |
| 무료 플랜 일시정지 | Free + 7일 저활동 | "곧 프로젝트가 잠들어 서비스가 멈출 수 있어요" | 플랜, 최근 7일 요청 수 |
| Realtime 폭주·한도 | realtime_postgres_changes_spike, concurrent_users_near_limit | "실시간 연결이 한계에 가까워요" | lint, 채널·테이블 구독 패턴, 플랜 |

## 3. 평소 대비 감지에 좋은 지표
- 서비스별 요청 수(usage.api-counts: rest/auth/storage/realtime), 같은 요일·시간대 기준
- Data API 5xx 비율과 p95 응답시간
- Auth 로그인 실패 수와 /token 요청 수
- Edge Function 함수별 호출 수·에러율·p95 실행시간
- Security/Performance lint 건수(새로 생긴 lint만 강조)

## 4. 앱이 꺼져 있던 동안 소급 수집할 수 있는 데이터
- API·Auth·Storage·Edge·Realtime 로그: 보존 Free 1일, Pro 7일, Team 28일, Enterprise 90일. 1회 조회 범위 최대 24시간이므로 구간을 나눠 조회
- 요청 수 집계(usage.api-requests-count, usage.api-counts): `usage.api-counts`는 최대 7일(interval 15min~7day). `usage.api-requests-count`는 기간 없이 숫자 하나만 준다
- Edge Function combined-stats: 최대 1일(interval 15min·1hr·3hr·1day)
- Advisors: 현재 상태 스냅샷만 제공(과거 이력 없음), observed_at으로 최초 감지 시점 일부 추정 가능
- 상태 페이지 지난 사고: incidents 이력(`/api/v2/incidents.json`, 실측에서 25건)
- Prometheus 메트릭: 현재 값만 반환하므로 소급 불가

## 5. 구현할 때 주의할 점
- 토큰은 Scoped PAT만 요구한다. v0.1에 필요한 권한은 모두 읽기 전용이고 11개다(Projects, Organizations, Organization settings, Project settings, Logs, Usage analytics, Advisors, Backups, Edge Functions, Disk config, Read-only mode). Storage와 Auth config 읽기는 이를 쓰는 P1 항목을 넣을 때 더한다. Legacy PAT(계정 전체 권한)와 secret/service_role 키는 받지 않는다. 토큰은 Windows 자격 증명 관리자 등 OS 보안 저장소에 둔다.
- 요청 한도(실측 헤더): 기본 120회/분, 로그 10회/분(`logs.all`은 2026-09 제거), `usage.*` 10회/분, `functions.combined-stats` 120회/분, metrics 10회/분(같은 프로젝트의 다른 스크레이퍼와 공유). 429와 X-RateLimit-Remaining을 보고 자동으로 주기를 늘린다. 권장 주기: health 5분(헬스 조회가 사용자 요청 수에 섞이는 것으로 보임), metrics 1~2분, 로그 집계는 한도와 조회 쿼터를 보고 정함, advisors 1시간.
- 로그 SQL은 ClickHouse 문법이고 테이블·필드명은 바뀔 수 있다. 쿼리를 앱 코드가 아닌 설정 파일로 분리해 업데이트 없이 고칠 수 있게 한다.
- advisors와 metrics는 실험적·베타 표기. 응답 스키마 변화에 대비해 모르는 lint name도 level 기준으로 그대로 표시한다.
- 로그에는 이메일·IP·JWT가 들어 있다. AI에 넘기기 전 마스킹하고, 집계값 위주로 보낸다.
- `<ref>.supabase.co` 호출은 Management API 한도에 들어가지 않지만 프로젝트 사용량(egress·요청 수)으로 잡힌다. 사용자 프로젝트에 합성 요청을 보내는 외부 점검은 최소화하고, 무료 플랜 일시정지 방지용 '깨우기' 요청은 사용자가 명시적으로 켤 때만 한다.

## 참고 문서
- https://supabase.com/docs/reference/api/introduction (인증, 요청 한도)
- https://supabase.com/docs/guides/platform/personal-access-tokens (Scoped PAT 권한)
- https://supabase.com/docs/reference/api/v1-get-services-health
- https://supabase.com/docs/reference/api/v1-get-project-logs (24시간 범위, analytics_logs_read)
- https://supabase.com/docs/reference/api/v1-get-security-advisors (lint 목록, advisors_read)
- https://supabase.com/docs/reference/api/v1-get-project-function-combined-stats
- https://supabase.com/docs/guides/telemetry/metrics (Prometheus 엔드포인트)
- https://supabase.com/docs/guides/telemetry/logs (로그 보존 기간)
- https://supabase.com/docs/guides/platform/going-into-prod (일시정지, Auth 레이트 리밋, SMTP 한도)
- https://status.supabase.com/api/v2/summary.json
