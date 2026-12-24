# 운영 공통: 감시 항목 조사

> 조사일 2026-12-21 · 조사 자료(제안)이며 최종 결정은 PRD를 따른다. "(미확인)"은 공식 문서로 확인하지 못한 내용이다.

## 범위
변경 이력(배포·마이그레이션·설정·재부팅·인프라), 백그라운드 작업(cron·pg_cron·Vercel Cron·큐), 백업, 비용·사용량·플랜 한도.
"무엇이 바뀌었고, 무엇이 조용히 멈췄고, 돈과 한도가 얼마나 남았나"를 타임라인과 구조도에 올린다. 실시간 에러율·지연·자원은 다른 영역이 맡는다.

## 1. 감시 항목

| 항목 | 잡아내는 실무 문제 | 수집 방법 | 필요 권한·제약 | 기본 판단 기준 | 흐름도 표현 | 난이도 | 제안 |
|---|---|---|---|---|---|---|---|
| Vercel 배포·실패·롤백 | 배포 직후 장애, 빌드 실패 방치 | `GET /v7/deployments?projectId=` (state, createdAt, 커밋). 서비스 중인 배포는 프로젝트 응답의 `targets.production`으로 확인 | Vercel 토큰(읽기 전용 범위 없음), Hobby 가능(실측) | state=ERROR, 배포 후 30분 에러 비교 | 타임라인 배포 깃발 | 하 | P0 |
| Supabase 백업 | 백업 없음·실패 방치 | `GET /v1/projects/{ref}/database/backups` | backups_read. Free는 자동 백업 없음 | 최근 COMPLETED 26시간 초과, FAILED, Free면 상시 경고 | DB 노드 방패 아이콘 | 하 | P0 |
| 자체 백업(pg_dump) 마지막 성공 | 0바이트·오래된 덤프 | SSH `find /backup -newermt '-26 hours'`, `stat -c '%Y %s'` | 백업 폴더 읽기 | 26시간 새 파일 없음, 크기 50% 감소 | 서버 노드 방패 아이콘 | 하 | P0 |
| Supabase 프로젝트 상태 | Free 비활동 일시정지 | `GET /v1/projects/{ref}` status | 읽기 토큰. 정지 조건은 "7일 동안 활동이 적으면"이고 정확한 수치는 없음(문서 확인) | ACTIVE_HEALTHY 아님 | DB 노드 회색 + 이유 | 하 | P0 |
| AWS 예산·비용 | 월말 요금 폭탄, 급증 서비스 | Budgets `DescribeBudgets` (Actual·ForecastedSpend). 서비스별은 Cost Explorer `GetCostAndUsage` | budgets:ViewBudget(호출 요금 (미확인)). CE는 요청당 $0.01 | 예상 100% 초과, 전일이 7일 평균의 2배 | 상단 지갑 배지 | 중 | P0(Budgets)/P1(CE) |
| 서버 재부팅 | 모르는 재부팅·패닉 | `uptime -s`, `last -x reboot`, `journalctl --list-boots` | 일반 사용자 | 부팅 시각 변경 | 타임라인 재부팅 표시 | 하 | P0 |
| nginx 설정 변경 | 수정 후 502·라우팅 오류 | `sha256sum /etc/nginx/**/*.conf`, `journalctl -u nginx` | 읽기. `nginx -T`는 sudo 한 줄 | 해시 변경 | 타임라인 톱니, nginx 노드 표시 | 하 | P0 |
| DB 마이그레이션 | 스키마 변경 후 실패·락 | `SELECT version,name FROM supabase_migrations.schema_migrations` | 스키마 SELECT GRANT 필요. 적용 시각은 폴링 차이로 추정 | 새 version | 타임라인 DB 표시 | 하 | P0 |
| pg_cron | 조용한 실패, 실행 겹침 | `cron.job_run_details` (status, start·end_time) | cron 스키마 SELECT GRANT. 테이블 무한 증가 주의 | failed, p95의 2배, running 2건 | DB 노드 시계 아이콘 | 중 | P0 |
| 시스템 cron·systemd timer | 실패·누락을 아무도 모름 | `systemctl list-timers --all`, `systemctl show -p Result`, `journalctl -t CRON` | 읽기. cron은 종료 코드 미기록 | Result≠success, 예정 시각 후 기록 없음 | 서버 노드 시계 | 중 | P1 |
| Vercel Cron | 누락·중복(best effort, 재시도 없음) | 런타임 로그 requestPath 필터. 실행 이력 API (미확인) | 로그 Hobby 1시간·Pro 1일. Hobby 하루 1회, 1시간 오차 | 창 안 로그 0건·2건, 401·3xx | Vercel 노드 시계 | 중 | P1 |
| BullMQ 큐 | 워커 다운, 실패 누적 | Redis `LLEN bull:Q:wait`, `ZCARD bull:Q:failed` | 읽기 전용 ACL. 키 구조 버전차 (미확인) | wait 10분 연속 증가 | 큐 노드에 쌓이는 점 | 중 | P1 |
| pgmq 큐 | 적체, 오래된 메시지 | `SELECT * FROM pgmq.metrics_all()` | pgmq 실행 권한 | oldest_msg_age 5분 초과 | DB 옆 큐 노드 | 하 | P1 |
| SQS·DLQ | 소비자 중단, DLQ 누적 | `GetQueueAttributes` (ApproximateNumberOfMessages) | sqs 읽기. 메시지 나이는 유료 CloudWatch | DLQ 0 초과 | AWS 큐 노드 | 중 | P2 |
| EBS 스냅샷 | 스냅샷 정책 중단 | `DescribeSnapshots --owner-ids self` | ec2:DescribeSnapshots | 최근 completed 26시간 초과 | EC2 노드 방패 | 하 | P1 |
| Supabase 사용량 | DB·egress·MAU 한도 초과 | SQL `pg_database_size()`, `GET /v2/organizations/{slug}/usage/meters/{meter}` | API는 Alpha. 플랜 한도 수치 (미확인) | 한도 80% 경고, 95% 위험 | DB 노드 게이지 | 중 | P0(DB 크기)/P1(API) |
| Vercel 사용량 | Hobby 초과 시 기능 30일 정지 | `GET /v1/billing/charges` (FOCUS, 일 단위) | 유료 팀 데이터. Hobby 실측에서는 404(토큰 범위 때문일 가능성은 남음) | 월말 예상치가 한도 초과 | Vercel 노드 게이지 | 중 | P1 |
| 패키지 업데이트 | 자동 업데이트 후 오작동 | `/var/log/apt/history.log`, `dnf history`, `/var/run/reboot-required` | 로그 읽기(adm 그룹) | 업데이트 기록, 재부팅 필요 7일 | 타임라인 상자 아이콘 | 하 | P1 |
| Vercel 환경 변수 변경 | 키 교체 후 장애 | `GET /v3/events?types=env-variable-update` | Vercel 토큰(읽기 전용 범위 없음). 보존 기간 (미확인). 값 미수집 | 변경 발생 | 타임라인 열쇠 아이콘 | 중 | P1 |
| AWS 인프라 변경 | 보안 그룹·IAM 변경 후 장애 | CloudTrail `LookupEvents` (리전별) | 무료, 90일. 호출 한도 (미확인) | ReadOnly=false 이벤트 | 타임라인 AWS 표시 | 중 | P1 |

- 수집 방법: 구체적인 명령, API 엔드포인트, SQL, 로그 파일 경로
- 기본 판단 기준: 임계값 또는 평소 대비 기준
- 흐름도 표현: 구조도나 타임라인에 어떻게 보이는지
- 난이도: 하/중/상
- 제안: P0(첫 버전 필수) / P1(다음 버전) / P2(이후) / 제외(이 제품 방식으로는 어렵거나 가치 대비 비용이 큼)

## 2. 실무 문제 점검 후보

| 문제 | 감지 근거(데이터 패턴) | 초보자용 한 줄 설명 | AI 추천에 넘길 정보 |
|---|---|---|---|
| 배포 직후 장애 | 배포 뒤 30분 에러 증가 | "방금 올린 버전 이후 에러가 늘었어요" | 커밋, 전후 에러 수, 롤백 가능 여부 |
| 백업 조용한 실패 | 기록 없음, 크기 급감 | "제대로 된 마지막 백업이 3일 전이에요" | 백업 방식, 마지막 성공, 크기 추이 |
| 작업 실행 겹침 | running 2건, 실행 시간 > 주기 | "앞 작업이 끝나기 전에 또 시작됐어요" | 주기, 실행 시간 분포, 잠금 여부 |
| Cron 중복·누락 | 예정 창에 로그 2건·0건 | "예약 작업이 두 번 돌았거나 빠졌어요" | 스케줄, 플랫폼 특성, 멱등 여부 |
| 큐 적체 | 대기 수 증가, 처리량 0 | "처리 담당이 멈춰 일이 쌓여요" | 큐 길이 추이, 마지막 처리 시각 |
| 재시도 폭주 | failed·DLQ 급증, 같은 오류 | "같은 작업이 계속 실패하고 있어요" | 실패 수, 마스킹한 오류, 재시도 설정 |
| 무료 한도 소진 | 사용량 80%, 예상치 초과 | "이 속도면 20일쯤 서비스가 멈춰요" | 사용량 추이, 플랜 한도 |
| 비용 급증 | 전일이 7일 평균의 2배 | "어제 AWS 요금이 평소의 2배였어요" | 서비스별 차이, 같은 시기 변경 이벤트 |

## 3. 평소 대비 감지에 좋은 지표
- AWS 서비스별 일일 비용: 7일 이동 평균 대비 배수
- 예약 작업 실행 시간: 최근 20회 p95 대비
- 큐 대기 수: 같은 요일·시간대 평균 대비
- 백업 파일 크기: 직전 5회 평균 대비 변화율
- 하루 변경 이벤트 수: 평소보다 많으면 위험도 가중

## 4. 앱이 꺼져 있던 동안 소급 수집할 수 있는 데이터
- CloudTrail 이벤트 기록: 90일, 무료
- Vercel 배포 목록: 배포 보존 정책 범위
- Vercel 런타임 로그: 소급할 수 없음(과거 로그 공개 API 없음)
- Vercel 팀 이벤트: 보존 기간 (미확인)
- Supabase 백업 목록: Pro 7일, Team 14일, Enterprise 최대 30일
- Supabase 사용량 미터: 조회 창 최대 60일
- pg_cron `job_run_details`: 정리 전까지 전부
- 부팅 기록: wtmp 회전 주기, 영구 journal일 때 `--list-boots`
- apt·dpkg 로그: logrotate 범위(보통 수개월)

## 5. 구현할 때 주의할 점
- Cost Explorer는 요청당 $0.01, 페이지마다 과금. 기본 꺼짐, 켜면 하루 1회 조회 후 SQLite 캐시. 기본은 Budgets로 보여 준다.
- 시간대 통일: Vercel 청구는 LA 자정, Supabase 사용량은 UTC, 서버 로그는 현지 시각. UTC로 저장한다.
- 권한 준비물(GRANT SQL, IAM 읽기 정책, sudoers 한 줄)을 앱이 복사 가능한 형태로 만들어 준다.
- 환경 변수·시크릿은 이름과 변경 시각만 다루고 값은 수집·저장·AI 전송하지 않는다.
- 출처 ID(배포 uid, EventId, 마이그레이션 version, runid)로 이벤트 중복을 제거한다.
- Supabase API 레이트 리밋(실측 기준 기본 분당 120, 로그·`usage.*`·지표는 각각 10)과 Alpha API 실패는 "확인 불가"로 표시해 경고와 구분한다.

## 참고 문서
- https://vercel.com/docs/cron-jobs/manage-cron-jobs
- https://vercel.com/docs/plans/hobby
- https://vercel.com/docs/rest-api/reference/endpoints/billing/list-focus-billing-charges
- https://vercel.com/docs/rest-api/user/list-user-events
- https://supabase.com/docs/reference/api/introduction
- https://supabase.com/docs/reference/api/v1-list-all-backups
- https://supabase.com/docs/reference/api/v2-get-organization-usage-meter
- https://supabase.com/docs/guides/platform/backups
- https://docs.aws.amazon.com/cost-management/latest/userguide/ce-api.html
- https://aws.amazon.com/aws-cost-management/aws-cost-explorer/pricing/
- https://docs.aws.amazon.com/aws-cost-management/latest/APIReference/API_budgets_DescribeBudgets.html
- https://docs.aws.amazon.com/awscloudtrail/latest/userguide/view-cloudtrail-events.html
