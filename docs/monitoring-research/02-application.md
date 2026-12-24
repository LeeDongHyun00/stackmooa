# 애플리케이션: 감시 항목 조사

> 조사일 2026-12-21 · 조사 자료(제안)이며 최종 결정은 PRD를 따른다. "(미확인)"은 공식 문서로 확인하지 못한 내용이다.

## 범위
요청을 처리하는 코드가 실행되는 곳: VPS·EC2의 앱 프로세스(systemd, PM2, Docker)와 그 로그, 헬스 체크, 서버리스 함수(Vercel Functions, AWS Lambda), 앱이 호출하는 외부 API.
OS 자원은 '호스트·OS', DB 내부는 '데이터베이스', Supabase Edge Functions는 'Supabase 플랫폼' 영역이 맡는다. 계측 SDK 없이 얻는 것(기본)과 로그 형식을 조금 바꾸면 얻는 것(선택)을 구분해 표시한다.

## 1. 감시 항목

| 항목 | 잡아내는 실무 문제 | 수집 방법 | 필요 권한·제약 | 기본 판단 기준 | 흐름도 표현 | 난이도 | 제안 |
|---|---|---|---|---|---|---|---|
| 헬스 체크 응답 | 프로세스는 살아 있지만 응답 불가(행, 데드락, 포트 미리슨) | 앱 PC에서 HTTPS GET /health, 또는 SSH로 `curl -s -o /dev/null -w '%{http_code} %{time_total}' localhost:PORT/health` | 없음(공개 URL) 또는 SSH 읽기 | 연속 3회 실패 또는 응답시간 평소 p95의 3배 | 앱 서버 노드 테두리 초록/빨강, 응답시간 툴팁 | 하 | P0 |
| 서비스 실행 상태 | 앱이 죽어 있음, 배포 후 기동 실패 | `systemctl show APP -p ActiveState,SubState,NRestarts,ExecMainStartTimestamp`, `pm2 jlist`, `docker ps -a --format '{{json .}}'` | SSH 일반 계정. docker는 docker 그룹 필요(사실상 root 권한, 주의) → `sudo docker ps`만 허용 권장 | active 아님 = 위험 | 노드 회색(정지)·빨강(실패) | 하 | P0 |
| 재시작 횟수·크래시 루프 | 시작 직후 죽고 재시작 반복 | systemd NRestarts 변화량, PM2 `restart_time`·`unstable_restarts`, Docker `RestartCount`(`docker inspect`) | 위와 동일 | 10분 내 재시작 3회 이상 | 노드에 회전 아이콘+횟수 배지 | 하 | P0 |
| OOM 종료 | 메모리 초과로 커널·컨테이너가 프로세스 종료 | `journalctl -k --since -10min \| grep -i oom`, systemd `Result=oom-kill`, Docker `State.OOMKilled` | 커널 로그는 systemd-journal 또는 adm 그룹 필요 | 1회라도 발생 = 위험 | 노드 빨강+"메모리 부족으로 꺼짐" 라벨 | 중 | P0 |
| 프로세스 메모리 추세(누수 의심) | 메모리 누수로 점점 느려지다 OOM | `ps -o rss= -p PID`, systemd `MemoryCurrent`, `pm2 jlist`의 monit.memory, `docker stats --no-stream` | SSH 읽기 | 재시작 없이 6시간 이상 단조 증가 + 기울기 양수(선형회귀) | 노드 안 작은 스파크라인, 경고 시 노랑 | 중 | P0 |
| 앱 로그 에러·예외 급증 | 배포 후 버그, 의존성 장애 | `journalctl -u APP --since T -o json -p warning`, `~/.pm2/logs/*-error.log` tail, `docker logs --since T` + 패턴(ERROR, Exception, Traceback, panic, unhandled) | SSH 읽기, journald는 systemd-journal 그룹 | 분당 에러 수가 평소(같은 요일·시간대) 대비 3배 이상 | 앱 노드 빨간 점 깜빡임, 연결선 빨강 비율 | 중 | P0 |
| 에러 지문(신규 에러 종류) | 처음 보는 예외가 등장(새 배포 회귀) | 로그 메시지에서 숫자·UUID·경로 제거 후 해시로 묶어 개수 집계(로컬) | 없음(수집된 로그로 계산) | 지난 7일에 없던 지문 첫 등장 = 알림 | 노드 옆 "새 에러" 배지, 클릭 시 샘플 | 중 | P1 |
| 요청 지연·상태코드(앱 기준) | 느린 엔드포인트, 5xx 증가 | 기본: nginx 쪽 영역 데이터 재사용. 선택: 앱 로그에 JSON 액세스 로그(경로, status, duration_ms, request_id) 추가 안내 | 로그 형식 변경 필요(선택) | 5xx 비율 2% 이상 또는 p95 평소 2배 | 연결선 굵기=요청량, 색=에러율, 점 속도=지연 | 중 | P1 |
| 배포·버전 변경 시점 | "언제부터 나빠졌나"를 배포와 연결 | systemd ExecMainStartTimestamp, PM2 pm_uptime·versioning, Docker image ID 변화, Vercel `GET /v7/deployments`. 배포 시점은 프로젝트 응답의 `targets.production` ID가 바뀐 때로 본다(최신 production이 서비스 중이 아닐 수 있음, 2026-12-22 실측) | Vercel 토큰(읽기 전용 범위 없음) | 배포 직후 30분 에러율 상승 = 배포 원인 의심 | 타임라인 위 배포 마커, 노드에 버전 태그 | 하 | P0 |
| Vercel 함수 런타임 로그 | 함수 에러, 5xx, 타임아웃 | 실시간: `GET /v1/projects/{projectId}/deployments/{deploymentId}/runtime-logs`(NDJSON 스트림, 약 5분 후 종료, 시작 시 10초 소급). 과거: 공개 API 없음(`POST /v1/observability/events`는 공개 명세에 없어 쓰지 않는다) | Vercel 토큰(읽기 전용 범위 없음, 문서 확인). 보존: Hobby 1시간, Pro 1일, Enterprise 3일, Observability Plus 30일 | level=error·fatal 또는 status 5xx 분당 건수가 평소 3배 | Vercel 노드 빨간 점, 연결선 색 | 중 | P0 |
| Vercel 함수 타임아웃 | 최대 실행 시간 초과로 504, 연쇄 지연 | 런타임 로그 message의 "Task timed out"·504 패턴(필드 형식 미확인) | 위와 동일 | 1건 이상 = 주의, 5분 내 5건 = 위험 | Vercel→다음 노드 연결선 점선(끊김) | 중 | P0 |
| Vercel 함수 콜드 스타트·실행 시간·메모리 | 느린 첫 요청, 메모리 부족 | 대시보드 로그 상세에 duration·memory·start type 존재. 실시간 스트림에는 없음 → 수집 방법을 다시 찾아야 함 | 위와 동일 | 콜드 스타트 비율·duration p95 평소 2배 | Vercel 노드 눈송이 아이콘 | 상 | P1 |
| Lambda 에러·스로틀·실행시간·동시성 | 함수 실패, 동시성 한도 도달로 요청 거절(429) | CloudWatch `GetMetricData`: AWS/Lambda Errors, Throttles, Duration(p95), Invocations, ConcurrentExecutions, 계정 한도는 `GetAccountSettings` | IAM 읽기(cloudwatch:GetMetricData, lambda:List*/Get*). GetMetricData는 유료(소액, 요청 지표 수 기준) → 5분 간격·일괄 조회 | Errors/Invocations 2% 이상, Throttles 1건 이상, 동시성 한도 80% | Lambda 노드 색, 한도 게이지 | 중 | P0 |
| Lambda 타임아웃·콜드 스타트 | 타임아웃 연쇄, Init 지연 | CloudWatch Logs `FilterLogEvents`로 "Task timed out", REPORT 줄의 Init Duration 파싱 | logs:FilterLogEvents. 스캔 데이터 과금 주의(Logs Insights는 GB당 과금) | 타임아웃 1건 이상 = 주의 | 연결선 점선, 눈송이 아이콘 | 중 | P1 |
| 외부 API 호출 실패·지연 | 결제·메일·LLM API 장애가 내 서비스 장애로 번짐 | 기본: 앱 로그에서 ECONNRESET, ETIMEDOUT, 502/503/429, "upstream" 패턴. 선택: 호출 로그에 대상 호스트·status·duration 기록 안내. 보조: 외부 공식 status 페이지 RSS·JSON | 로그 형식 변경 시 정확도 상승 | 특정 호스트 실패율 10% 이상 | 앱→외부 노드 연결선 빨강, 외부 노드 자동 추가 | 중 | P1 |
| 재시도 폭주 | 실패 시 즉시 재시도 반복으로 부하 증폭 | 같은 request_id·경로·클라이언트가 짧은 간격 반복(nginx·앱 로그), "retry" 키워드 빈도 | 선택 로그 형식이 있으면 정확 | 1분 내 동일 키 5회 이상 반복이 평소 대비 급증 | 연결선 위 점이 되돌아오는 루프 애니메이션 | 상 | P1 |
| 중복 처리(멱등성) 의심 | 결제·주문 중복 생성 | 같은 Idempotency-Key 또는 같은 사용자+경로 POST가 수 초 내 2회 이상 2xx(로그). DB 영역과 연계해 같은 주문 키 중복 행 조회 | 앱 로그에 사용자·키 기록 필요(선택), 개인정보 마스킹 | 결제·주문 경로에서 10초 내 동일 키 2회 성공 = 위험 | 결제 노드 경고 삼각형 "중복 의심 N건" | 상 | P1 |
| 큐·백그라운드 작업 정체 | 워커 정지, 작업 적체 | 워커 서비스 상태(위와 동일), cron은 `journalctl -u cron`·`systemctl list-timers`의 마지막 실행 시각 | SSH 읽기 | 예정 시각 + 허용 지연 지나도 미실행 | 워커 노드 시계 아이콘 | 중 | P1 |
| 열린 연결·파일 수 | 연결 누수, too many open files | `ss -tanp state established`(자기 프로세스), `ls /proc/PID/fd \| wc -l` vs `cat /proc/PID/limits` | 다른 사용자 프로세스 fd는 sudo 필요 | fd 한도 80%, DB 연결 수 단조 증가 | 앱→DB 연결선 옆 숫자 | 중 | P1 |
| 앱 수준 트레이스(OpenTelemetry) | N+1, 느린 구간 정확 파악 | OTel SDK 설치 필요 | 앱 코드 수정 필요 | - | - | 상 | 제외 |

범례
- 수집 방법: 구체적인 명령, API 엔드포인트, SQL, 로그 파일 경로
- 기본 판단 기준: 임계값 또는 평소 대비 기준
- 흐름도 표현: 구조도의 어느 노드·연결에 어떻게 보이는지
- 난이도: 하/중/상
- 제안: P0(첫 버전 필수) / P1(다음 버전) / P2(이후) / 제외(이 제품 방식으로는 어렵거나 가치 대비 비용이 큼)

## 2. 실무 문제 점검 후보

| 문제 | 감지 근거(데이터 패턴) | 초보자용 한 줄 설명 | AI 추천에 넘길 정보 |
|---|---|---|---|
| 크래시 루프 | 10분 내 재시작 3회+, 직전 로그 마지막 줄이 같은 예외 | "앱이 켜지자마자 계속 꺼지고 있어요" | 재시작 시각, 마지막 에러 50줄(마스킹), 최근 배포 시각 |
| 메모리 누수 | RSS 단조 증가, 재시작 후 초기화, OOM 이력 | "앱이 쓰는 메모리가 계속 늘어서 결국 꺼질 수 있어요" | 메모리 시계열 요약, 런타임 종류(Node/Python), 재시작 주기 |
| 중복 처리(멱등성 부재) | 결제·주문 POST가 짧은 간격 동일 키로 2회 성공 | "같은 주문이 두 번 처리됐을 수 있어요" | 경로, 시간 간격 분포, 재시도 여부, DB 중복 행 수(DB 영역) |
| 재시도 폭주 | 외부 API 실패 직후 동일 요청 반복 급증, 요청량 대비 성공 감소 | "실패하면 바로 다시 시도해서 서버가 더 바빠지고 있어요" | 대상 호스트, 실패 코드, 재시도 간격, 요청량 변화 |
| 타임아웃 연쇄 | 외부 API 또는 DB 지연 → 앱 응답 지연 → 상위(nginx 504, Vercel 타임아웃) 순서로 시간차 발생 | "한 곳이 느려지니 앞쪽까지 줄줄이 막히고 있어요" | 구간별 지연·에러 시각 정렬, 타임아웃 설정값(사용자 입력) |
| N+1 쿼리 의심 | 요청 1건 동안 같은 형태 쿼리 다수(DB 영역 pg_stat_statements calls 급증) + 특정 경로 지연 | "한 번에 가져올 데이터를 여러 번 나눠서 가져오고 있어요" | 경로별 지연, 상위 쿼리 calls·평균 시간(정규화된 SQL만) |
| 배포 후 회귀 | 배포 마커 직후 신규 에러 지문, 에러율 상승 | "방금 배포한 뒤부터 에러가 늘었어요" | 배포 전후 에러 지문 비교, 커밋 메시지(있으면) |
| 서버리스 동시성·한도 도달 | Lambda Throttles, Vercel 429·504 증가 | "동시에 처리할 수 있는 양을 넘어서 요청이 거절되고 있어요" | 동시성 수치·한도, 트래픽 추세, 플랜 |

## 3. 평소 대비 감지에 좋은 지표
- 분당 에러 로그 수(요일·시간대별 기준선, 예: "평소 새벽보다 에러가 5배 많아요")
- 신규 에러 지문 등장 횟수(기준선 0이라 해석이 쉬움)
- 서버리스 호출 수(Invocations·Vercel 요청 수): 트래픽 급증 문장의 근거
- 프로세스 메모리 기울기(시간당 증가량)
- 외부 API 호스트별 실패율

## 4. 앱이 꺼져 있던 동안 소급 수집할 수 있는 데이터
- journald 앱 로그: 서버 디스크 보존 설정에 따름(기본 용량 기반, 영구 저장 미설정 시 재부팅에 소실 가능)
- PM2 로그 파일·Docker 로그: logrotate·로그 드라이버 설정에 따름(json-file 기본은 회전 없음)
- systemd NRestarts·Docker RestartCount: 누적값이라 꺼진 동안의 재시작 횟수 차이를 알 수 있음(시각은 로그로)
- Vercel 런타임 로그: 소급할 수 없음(과거 로그 공개 API 없음). 대시보드 보존은 Hobby 1시간·Pro 1일·Enterprise 3일·Observability Plus 30일
- Vercel 배포 이력: REST API로 조회(보존 제한 사실상 없음, 미확인)
- Lambda CloudWatch 지표: 1분 해상도 15일, 5분 63일, 1시간 455일(CloudWatch 일반 보존 규칙)
- Lambda CloudWatch Logs: 로그 그룹 보존 설정에 따름(기본 무기한)

## 5. 구현할 때 주의할 점
- Vercel 과거 로그를 읽는 공개 API가 없어 앱이 꺼져 있던 동안은 모두 공백이 된다. 스트림이 끊긴 뒤 10초 안에 다시 연결하지 못해도 공백이 생긴다. UI에 "이 구간은 확인 불가"를 명시하고, Drains는 Pro 이상·유료(GB당 $0.50)라 기본 경로로 쓰지 않는다.
- runtime-logs 스트림은 약 5분 후 서버가 끊고 플랜별 줄 수 한도가 있다. 재연결·중복 제거(rowId) 로직이 필요하다. 지표용 집계도 스트림으로 받은 로그를 로컬에서 계산한다.
- AWS CloudWatch `GetMetricData`, Logs Insights는 과금된다. 지표 묶음 조회, 5분 이상 간격, 앱이 포그라운드가 아닐 때 간격 확대로 요금을 억제하고 예상 월 비용을 설정 화면에 표시한다.
- docker 그룹 가입은 root와 같다. "읽기 전용"을 지키려면 sudoers에 `docker ps`, `docker inspect`, `docker logs` 같은 조회 명령만 허용하는 예시를 제공한다.
- 로그에는 토큰·이메일·카드번호가 섞인다. LLM에 보내기 전 로컬에서 마스킹하고, 원문 전송은 사용자 동의 후에만 한다. 로컬 SQLite에도 마스킹본을 저장한다.
- 로그 형식이 제각각이다(평문, JSON, pino, winston, Python logging). v0.1은 레벨·키워드 기반 탐지로 시작하고, 선택 사항인 JSON 액세스 로그 형식(request_id, path, status, duration_ms, idempotency_key)을 안내 문서로 제공해 정확도를 단계적으로 높인다.

## 참고 문서
- Vercel Runtime Logs(보존 기간·한도): https://vercel.com/docs/logs/runtime
- Vercel REST API Get logs for a deployment: https://vercel.com/docs/rest-api/logs/get-logs-for-a-deployment
- Vercel Drains(플랜·가격): https://vercel.com/docs/drains
- Vercel REST API Get deployment events(빌드 로그): https://vercel.com/docs/rest-api/deployments/get-deployment-events
- AWS Lambda 지표(미재확인, 일반 지식 기반): https://docs.aws.amazon.com/lambda/latest/dg/monitoring-metrics-types.html
- CloudWatch 지표 보존(미재확인): https://docs.aws.amazon.com/AmazonCloudWatch/latest/monitoring/cloudwatch_concepts.html
