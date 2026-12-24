# 03. API 실측 결과표 (0단계)

- 작성일: 2026-12-21, 실측 갱신: 2026-12-22
- **현재 상태: 토큰 실측까지 끝났다. P0 17개 가운데 호출이 막혀 빼야 할 항목은 없다.** 확인하지 못한 것은 6장에 모았다.
- **실측 기준**
  - Vercel: **Hobby.** 프로젝트 응답의 `latestDeployments[].plan`이 `hobby`로 온다. 토큰은 Project 범위다.
  - Supabase: **Free.** Supabase의 "동작함"은 "Free에서 된다"는 뜻이다. 플랜을 API로 읽으려면 Organizations와 Organization settings 권한이 필요하고, 없으면 조직 조회가 403이다.
- 방법
  1. 공식 문서와 OpenAPI 명세를 읽었다(출처는 7장).
  2. `probe-external.ts`, `probe-supabase.ts`(GET 25번), `probe-vercel.ts`(GET 9번)를 실행했다. GET만 보냈고, 가린 샘플만 `samples/`에 남겼다. 샘플은 만든 사람의 PC에만 있고 공개 저장소에는 없다. 가리기 규칙과 대상 배포 선택을 고치느라 외부·Supabase는 2번, Vercel은 3번 실행했다. 로그 조회는 모두 16번이다.
  3. 사용법은 [scripts/stage0/README.md](../../scripts/stage0/README.md)에 있다.

## 판정 기준

| 판정 | 뜻 |
|---|---|
| **동작함** | 실제로 호출해서 응답을 확인했다. Vercel은 Hobby, Supabase는 Free 프로젝트 기준이다 |
| **무료 플랜에서 안 됨** | Supabase Free·Vercel Hobby에서 쓸 수 없다. 근거가 실측인지 문서인지 함께 적는다 |
| **문서와 다름** | 실제 응답이 문서와 다르거나, 최신 공식 문서가 PRD·기존 조사([monitoring-research](../monitoring-research/))의 가정과 다르다. 어느 쪽인지 근거에 적는다 |
| **확인 못 함** | 호출하지 못했거나, 호출은 됐지만 그 상황의 응답을 아직 보지 못했다. 이유를 함께 적는다 |

한 항목에 판정이 두 개 붙을 수 있다(예: "확인 못 함 · 문서와 다름").

---

## 1. 한눈에 보기: P0 감시 항목 17개

| 항목 | 내용 | 판정 | 실측 근거 (2026-12-22) | 확인하지 못한 것 |
|---|---|---|---|---|
| IN-1 | 외부 접속 확인 | **동작함** | 200. DNS, 연결, TLS, 첫 응답까지의 시각을 단계별로 쟀다 | 본문 키워드 확인 |
| IN-2 | TLS 인증서 | **동작함** | 만료일, 발급자, 체인, 호스트 일치, TLS 버전을 읽었다 | - |
| IN-3 | DNS 해석 | **동작함** | 조회는 됐다. 정상 사이트에서도 시스템 리졸버와 1.1.1.1의 IP가 다를 수 있다. IP 비교로 판정하면 오탐이 난다 | - |
| AP-4 | Vercel 함수 에러·타임아웃 | 스트림 연결은 **동작함**(Hobby) · 로그 내용은 확인 못 함 · 과거 로그와 지표는 무료 플랜에서 안 됨(문서) | 실시간 스트림이 Hobby와 Project 범위 토큰으로 200으로 열리고 20초 동안 유지됐다 | 줄 형식, 504 메시지, 약 5분 뒤 끊김 |
| DB-5 | DB 에러 분류 | **동작함 · 문서와 다름** | 새 로그 API에서 SQLSTATE별 집계가 됐다. 정상 로그에도 대부분 `00000`이 붙는다 | 23505 메시지에서 제약 이름 뽑기 |
| DB-6 | 저장 용량·증가 속도 | **동작함 · 문서와 다름** | `config/disk/util`과 `readonly`가 200. 디스크 전체와 사용량을 바이트로 준다. 지표에 `pg_database_size_bytes`도 있다. v2 사용량 미터는 403("not available yet") | 용량이 찼을 때의 동작 |
| DB-7 | DB CPU·메모리·IO | **동작함** | 지표 API가 Logs 읽기 권한만으로 200. 지표 289종 | - |
| SB-1 | 프로젝트 상태·헬스 | **동작함** | 프로젝트 상태와 서비스 7개의 상태를 돌려준다 | 정지된 프로젝트의 상태 값 |
| SB-2 | 무료 플랜 일시정지 예고 | 요청 수는 **동작함** · 플랜 API 응답은 확인 못 함 · 문서와 다름 | 요청 수 API 두 개가 200. 플랜 조회는 조직 권한이 없으면 403 | `plan` 값 |
| SB-3 | Advisors 점검 결과 | **동작함** · HEALTH는 확인 못 함 | 보안과 성능 결과가 왔다. 분류는 SECURITY와 PERFORMANCE를 봤고 **HEALTH는 아직 보지 못했다** | 문제가 있는 프로젝트에서 HEALTH가 오는지 |
| SB-4 | Data API 오류·지연·요청량 | **동작함 · 문서와 다름** | 상태 코드·응답 시간·경로 집계가 됐다. `usage.api-counts` 한도는 문서의 분당 30회가 아니라 **10회**다 | 4xx·5xx 기록의 모양 |
| SB-5 | Auth 로그인 실패·레이트 리밋 | 조회는 **동작함** · 실패 기록은 확인 못 함 | `auth_logs`의 `path`, `status`, `auth_event.action`을 집계했다 | 로그인 실패와 429가 남는 모양 |
| SB-6 | Edge Functions 에러·실행 시간 | **동작함** | 함수 목록, 통계, 로그가 모두 됐다. 명세에 없던 통계 필드 이름을 확인했다 | 타임아웃·부팅 오류 기록 |
| SB-7 | Supabase 상태 페이지 | **동작함 · 문서와 다름** | 200. `summary.json` 형식이 하루 사이에 달라졌다(컴포넌트 1개 → 189개, 예정 점검 추가) | 진행 중 사고가 있을 때의 응답 |
| SE-5 | 노출되면 안 되는 파일 | **동작함** | SPA는 없는 경로에도 200과 같은 화면을 준다. 임의 경로의 응답과 비교해 오탐을 걸러냈다 | - |
| OP-1 | 배포·버전 변경 | **동작함 · 문서와 다름** | `/v7/deployments`가 200. **production 배포여도 아직 서비스 전(STAGED)일 수 있다** | 빌드 실패 기록 |
| OP-4 | 백업 | API는 **동작함**(Free에서 빈 목록) · 자동 백업은 무료 플랜에서 안 됨(문서) | 200과 빈 목록(`backups: []`, `pitr_enabled: false`). 목록이 비어 있어도 `walg_enabled`는 `true`일 수 있다 | 백업이 있을 때의 형식 |

**플랜 제한 표시:** Supabase OpenAPI는 유료 전용 경로에 `x-allowed-plans`를 붙인다. 위에서 쓰는 Supabase 엔드포인트에는 하나도 붙어 있지 않다. 2026-12-22 실측에서도 권한이 있는 경로는 모두 200이었다(v2 사용량 미터 제외). 이 표시가 있는 경로는 백업 일정(Enterprise), vanity subdomain·read replica·SSO 설정(Pro 이상)뿐이다. Free 기준으로 쟀으므로, 200이 온 경로는 Free에서 된다.

---

## 2. 공통 제약 (설계에 영향이 큰 것)

### 2.1 Supabase 로그 조회 쿼터와 "주기적 폴링 비권장" (PRD에 없던 제약)

- 문서(manage-your-usage/logs-query)에 따르면 Log Query 사용량은 이미 집계하고 있지만, 허용량과 초과 시 제한은 **아직 강제하지 않는다**. 시작 시점은 정해지지 않았다.
- 허용량은 수집량의 100배이고, Free는 스캔량 기준 100GB다. 넘으면 다음 달에 분당 10회로 묶이고 Free 보존 기간이 1시간으로 줄어든다. 두 달 연속 넘으면 로그 접근이 막힌다.
- 같은 문서는 조회 엔드포인트를 일정에 따라 폴링하는 스크립트가 실행할 때마다 다시 스캔한다고 지적하고, 대신 Log Drains(유료)를 권한다.
- **영향:** PRD는 앱이 켜져 있는 동안 로그를 계속 가져오는 구조다(DB-5, SB-4~6, D-7). 강제 적용이 시작되면 Free 프로젝트에서 이 방식이 제한될 수 있다. 짧은 시간 범위, 필요한 `source`만, 집계 쿼리로 스캔량을 줄이는 설계가 필요하다.
- **실측(2026-12-22):** 로그 응답의 최상위 키는 `result` 하나이고 **스캔량 정보가 없다**(헤더에서도 요청 한도 말고는 확인하지 않았다). 앱이 자기 스캔량을 직접 잴 수 없으므로 대시보드 사용량 화면으로 확인해야 한다. 조회 하나에 1.3~9.0초가 걸렸다.

### 2.2 요청 한도 (문서와 실측 헤더)

| API | 문서 | 실측 헤더 (분당) | 비고 |
|---|---|---|---|
| Supabase Management API 기본 | 120회 | **120회** | 사용자 × 프로젝트(또는 조직) × 엔드포인트별로 센다. 초과하면 그 분이 끝날 때까지 429 |
| Supabase `usage.api-counts`, `usage.api-requests-count` | 30회 | **10회** | **문서와 다르다.** 두 엔드포인트는 따로 센다 |
| Supabase `functions.combined-stats` | 없음 | **120회** | |
| Supabase `analytics/metrics` | 10회 | **10회** | 같은 프로젝트를 긁는 다른 수집기와 나눠 쓴다 |
| Supabase 새 로그 엔드포인트 | **없음** | **10회** | SQL이 달라도 하나로 센다. 문서의 "쿼터를 넘기면 분당 10회"와 같은 값이라, 평소 한도인지 이미 묶인 상태인지는 구별하지 못했다 |
| Supabase v2 사용량 미터 | 확인 안 함 | 20회 | 403이라 쓸 수 없다 |
| Vercel 프로젝트 목록 | 없음 | 400회 | |
| Vercel 배포 목록 | 1000회 | 1000회 | |
| Vercel 프로젝트 도메인 | 200회 | 500회 | 문서보다 크다 |
| Vercel 런타임 로그 스트림 | 없음 | **100회** | 연결을 여는 횟수로 보인다 |
| Vercel 빌드 이벤트 / 과금 | 확인 안 함 | 200회 / 60회 | |

헤더 이름은 두 서비스 모두 `x-ratelimit-limit/remaining/reset`이다. **`reset`의 뜻이 다르다.** Supabase는 남은 초(예: 60)이고 Vercel은 유닉스 시각(초)이다.

로그 한도 10회는 설계에 직접 영향을 준다. 로그를 쓰는 항목(DB-5, SB-4, SB-5, SB-6)이 이 한도를 나눠 쓴다. 다시 켰을 때의 소급 수집(D-7)도 같은 한도를 쓴다.

### 2.3 토큰 권한

**Supabase.** 대시보드는 범위 지정 PAT(`sbp_fc…`로 시작)를 기본으로 만든다. 권한을 항목별로 Read only 또는 Read and write로 고르고, 토큰 권한은 내 계정 역할보다 넓어질 수 없다. 만료는 직접 고르며 기본값은 7일이다. 만료 없음 선택지가 있는지는 문서에서 찾지 못했다(실측 때 토큰 만드는 화면에서 확인). v0.1 P0에 필요한 권한은 모두 Read only이고, 쓰기 권한과 service_role·secret 키는 필요 없다.

| 대시보드 권한 (Read only) | 여는 엔드포인트 | 쓰는 항목 |
|---|---|---|
| Projects (account-wide) | `GET /v1/projects` | C-3, SB-1 |
| Organizations | `GET /v1/organizations` | C-3. **실측 토큰에 빠져 403** |
| Organization settings | `GET /v1/organizations/{slug}` | SB-2(플랜). **실측 토큰에 빠져 403** |
| Project settings | `GET /v1/projects/{ref}`, `/health` | SB-1 |
| Logs | `analytics/endpoints/logs`, `analytics/metrics` | DB-5, DB-7, SB-4~6 |
| Usage analytics | `usage.api-counts`, `usage.api-requests-count`, `functions.combined-stats` | SB-2, SB-4, SB-6 |
| Advisors | `advisors/security`, `advisors/performance` | SB-3 |
| Backups | `database/backups` | OP-4 |
| Edge Functions | `functions` | SB-6, OP-1 |
| Disk config | `config/disk/util` | DB-6 |
| Read-only mode | `readonly` | DB-6 |
| (선택) Database | `POST database/query/read-only`(베타) | DB-6 대안. 이번 실측에서는 쓰지 않는다(6장) |

권한 11개를 하나씩 골라야 한다. PRD C-1의 "토큰 두 개로 30초"에 부담이 되는 지점이다. 조직 권한 두 개는 특히 빠뜨리기 쉽다. 조직 목록의 403은 본문 `error.missing_permissions`에 빠진 권한 이름(`organizations_read`)을 알려 주지만, 조직 하나를 조회할 때의 403은 `Forbidden`뿐이다. C-7 권한 점검은 앞의 형식을 쓰고, 이름이 없으면 엔드포인트별 권한 표로 안내해야 한다.

**Vercel.** 토큰 범위는 Full Account, Team, Project 세 가지이고 **모두 읽기와 쓰기를 함께 준다. 읽기 전용 토큰은 없다.** 가장 좁은 것은 한 프로젝트의 자원만 다루는 Project 범위 토큰(`vcp_`로 시작)이다. 만료 기간을 정할 수 있다. 공식 OpenAPI에도 엔드포인트별 권한 범위 표시가 없다(보안 스킴은 bearer 토큰 하나뿐).

**Project 범위 토큰 실측(2026-12-22):** 프로젝트 목록·도메인·배포·빌드 이벤트·런타임 로그 스트림이 모두 된다. v0.1에는 이 범위로 충분하다. `/v2/user`는 404, `/v2/teams`는 403이라 계정과 팀 정보는 읽지 못한다. 플랜은 프로젝트 응답의 `latestDeployments[].plan`에서 읽을 수 있다. 프로젝트 하나를 조회할 때는 `teamId`가 없어도 200이고, 형식이 맞지 않는 `teamId`를 보내도 200이었다. 따라서 **사용자에게 팀 ID를 물을 필요가 없어 보인다**(목록과 로그 스트림에서 `teamId`를 뺀 호출은 하지 않았다).

프로젝트 응답에는 환경 변수 목록(`env`)과 배포 훅 주소(`link.deployHooks`) 필드가 들어 있다. 앱은 필요한 필드만 골라 쓰고 이 값은 저장하지 않아야 한다.

---

## 3. 항목별 상세

### IN-1 외부 접속 확인 — 동작함
- **실측(2026-12-22):** 200. DNS, 연결, TLS, 첫 응답까지의 누적 시각을 단계별로 잴 수 있었다.
- 방식: 공급자 API 없이 앱 PC에서 HTTP(S) GET을 보낸다. 매번 새 연결을 열고 소켓 이벤트로 단계별 시각을 잰다. 리다이렉트는 3번까지 따라간다. `SITE_KEYWORD`를 주면 "200인데 빈 화면"을 본문 키워드로 확인한다.
- 정적 SPA는 모든 경로에 200과 같은 화면을 돌려준다. 상태 코드만으로는 "200인데 빈 화면"을 알 수 없으므로 키워드 확인이 필요하다.
- 확인 대상 주소는 Vercel 도메인 목록(`GET /v9/projects/{id}/domains`)에서 고를 수 있다. `verified`가 참이고 `redirect`가 비어 있는 것이 실제 주소다. 도메인이 여럿이어도 실제 주소는 일부일 수 있다.
- 샘플: `external/in-1-http.json`

### IN-2 TLS 인증서 — 동작함
- **실측(2026-12-22):** 만료일, 발급자, 체인, TLS 버전, 검증 결과, 호스트 일치를 모두 읽었다.
- 방식: TLS 핸드셰이크에서 인증서를 읽는다. 만료일, 남은 일수, 발급자, SAN의 호스트 일치, 체인, 검증 결과, TLS 버전을 본다.
- 참고: Vercel 도메인 API에서는 인증서 만료일 필드를 확인하지 못했다. 핸드셰이크로 직접 읽는 방식이 맞다.
- 샘플: `external/in-2-tls.json`

### IN-3 DNS 해석 — 동작함
- **실측(2026-12-22):** 정상 사이트에서도 시스템 결과와 1.1.1.1 결과가 다를 수 있다. 공개 리졸버의 CNAME은 Vercel DNS 주소를 가리킨다.
- **설계 영향:** IP를 비교해 판정하면 Vercel 사이트에서 오탐이 난다. CNAME이 기대한 곳을 가리키는지, Vercel 도메인 API의 `verified`, IN-1 결과를 함께 본다.
- 방식: OS 리졸버(`dns.lookup`)의 결과와 1.1.1.1·8.8.8.8의 A/AAAA/CNAME 결과를 비교한다. IP는 가리기 전에 비교하고, 샘플에는 가린 값만 남긴다.
- 샘플: `external/in-3-dns.json`

### AP-4 Vercel 함수 에러·타임아웃 — 스트림 연결은 동작함 · 로그 내용은 확인 못 함 · 과거 로그와 지표는 무료 플랜에서 안 됨(문서)
- **실측(2026-12-22, Hobby, Project 범위 토큰):** 서비스 중인 배포의 스트림이 200으로 열렸고 20초 동안 서버가 끊지 않았다. 연결 한도는 분당 100회다. 로그 줄의 모양은 아직 보지 못했다.
- 정적 화면만 요청하면 함수가 실행되지 않으므로 로그가 생기지 않는다(추론). 함수가 있는지를 API로 가리는 방법은 확인하지 못했다.
- **설계 영향:** 함수가 없는 Vercel 프로젝트도 있을 수 있다. 이때 로그 0줄을 "정상"으로도 "확인 불가"로도 보여 주면 안 되고 "해당 없음(함수 없음)"으로 구분해야 한다. 스트림은 최근 배포가 아니라 서비스 중인 배포에 붙어야 한다(OP-1).
- 실시간: `GET /v1/projects/{projectId}/deployments/{deploymentId}/runtime-logs` (NDJSON 스트림). 공개 명세에 있다.
  - 문서: 약 5분 뒤 또는 플랜별 줄 수 한도에 닿으면 서버가 끊는다. 한도에 닿으면 마지막 줄이 `source:"delimiter"`다. 처음 연결할 때 10초 전부터 읽는다.
  - 필드: `level`, `message`, `messageTruncated`, `requestMethod`, `requestPath`, `responseStatusCode`, `source`(request·serverless·edge-function 등), `timestampInMs`, `domain`. **실행 시간·메모리 필드는 없다.** 이 값들은 대시보드 로그 상세에만 있다.
- 과거 로그: 공개 명세와 REST 문서에 경로가 없다. runtime-logs 설명문이 `POST /v1/observability/events`를 언급할 뿐이다. POST이고 비공개라 이번 실측에서 부르지 않는다.
- 지표: `POST /v2/observability/query`는 명세에 설명이 없고, Query 기능은 문서상 Pro·Enterprise와 Observability Plus가 필요하다. Hobby에서는 쓸 수 없다.
- 빌드 로그: `GET /v3/deployments/{idOrUrl}/events`. 런타임 로그가 아니라 빌드 실패 확인용이다(OP-1과 함께 쓴다).
- 보존: 런타임 로그 Hobby 1시간(Pro 1일, Enterprise 3일). Observability 데이터 Hobby 12시간. 로그 드레인은 Pro·Enterprise 전용이다.
- 설계 영향
  - 앱이 켜져 있는 동안 스트림을 계속 이어 받아야 한다. 약 5분마다 다시 연결해야 하고, 다시 붙을 때 10초만 거슬러 읽으므로 10초 안에 다시 붙지 못하면 공백이 생긴다.
  - 스트림은 배포 하나에 하나다. 감시할 프로젝트 수만큼 연결을 유지해야 한다.
  - 실행 시간 필드가 없으므로 "타임아웃"은 504 같은 상태 코드와 메시지로 판단해야 한다. 메시지 형식은 실측으로 확인한다.
- 남은 확인: 로그 줄 형식과 504 메시지. 함수가 실행되는 주소를 `VERCEL_LOG_TRIGGER_URL`에 넣고 다시 실행하면 볼 수 있다. 스크립트는 이 값이 비어 있으면 `SITE_URL`에 GET을 한 번 보낸다. 본문은 저장하지 않는다.
- 샘플: `vercel/ap-4-runtime-logs-summary.json`, `op-1-build-events.json`(형식만)

### DB-5 DB 에러 분류 — 동작함 · 문서와 다름
- **실측(2026-12-22):** 필터 열 이름은 **`source`**가 맞다. 한 프로젝트에 여러 소스의 기록이 함께 들어 있다. SQLSTATE별로 집계하니 정상 로그는 대부분 `00000`이었다. `08P01`, `08006` 같은 연결 관련 코드도 심각도는 `LOG`일 수 있다.
- **설계 영향:** 정상 로그에도 `00000`이 붙으므로 "SQLSTATE가 있으면 에러"로 세면 안 된다. `parsed.error_severity`가 ERROR·FATAL·PANIC인 것만 센다. 이 심각도의 기록 모양은 아직 보지 못했다.
- 실제로 있던 키: `parsed.sql_state_code`, `error_severity`, `command_tag`, `user_name`, `database_name`, `application_name`, `connection_from`, `query`, `detail` 등. **`parsed.query`·`detail`·`connection_from`에는 값과 IP가 들어갈 수 있어** 필요한 열만 골라 가져와야 한다(PRD 7장).
- 엔드포인트: `GET /v1/projects/{ref}/analytics/endpoints/logs?sql=...&iso_timestamp_start=...&iso_timestamp_end=...` (같은 기능의 POST도 있다). 권한은 Logs Read only. 안정성 표시는 없다.
- 기존 조사와 다른 점
  - `GET /v1/projects/{ref}/analytics/endpoints/logs.all`은 2026-09-23부터 항상 410 Gone을 돌려준다. 기존 조사(04-supabase-platform.md)는 이미 새 경로를 적었지만, 한도는 logs.all 기준(분당 30회)이고 테이블은 소스별(`edge_logs` 등)로 가정했다.
  - SQL은 ClickHouse 방언이다. 소스별 테이블(`edge_logs` 등)이 없어지고 `logs` 테이블 하나에서 `source` 열로 거른다.
  - 중첩 필드는 `log_attributes['parsed.sql_state_code']`처럼 맵으로 읽고, 값은 모두 문자열이다.
  - 변경 기록(changelog 48235)은 필터 열을 `source_name`이라고 쓰고, 현재 가이드와 필드 참조 문서는 `source`라고 쓴다. 스크립트는 `source`로 먼저 묻고, 실패하면 `source_name`으로 다시 묻는다.
- 제약: 시간 범위는 최대 24시간이다(넘기면 검증 오류). 시작·끝을 주지 않으면 최근 1분만 조회한다. 보존은 Free 1일이다. 응답 코드에 402(사용량 초과)가 있다. 2.1의 쿼터가 적용된다.
- 응답 형식: 성공하면 `{ result: [...] }`만 왔다(`error` 키 없음). 명세에는 `error`도 있으므로 스크립트는 HTTP 200이어도 `error`가 있으면 실패로 센다.
- 필드: `log_attributes['parsed.sql_state_code']`, `['parsed.error_severity']`, `['parsed.user_name']`, `['parsed.database_name']`, `['parsed.command_tag']`, `event_message`, `severity_text`, `timestamp`. SQLSTATE `25xxx`·`53xxx`는 문서상 플랫폼 자원 이벤트다(`25006` 읽기 전용, `53100` 디스크 가득 참 등).
- 확인 못 함: 23505 메시지에서 제약 이름을 뽑을 수 있는지(PC-5). 23505 기록의 모양은 아직 보지 못했다. 테스트 프로젝트에서 중복 키 에러를 일부러 내야 한다.
- 샘플: `supabase/logs-0-sources.json`, `logs-1-attribute-keys.json`(소스별 키 전체), `db-5-sqlstate.json`

### DB-6 저장 용량·증가 속도 — 동작함 · 문서와 다름
- **실측(2026-12-22):** `config/disk/util` 200. 전체, 사용, 남은 용량을 바이트로 준다. 몇 분 뒤 다시 불러도 `timestamp`와 값이 같았으므로 캐시된 값이다. `readonly` 200, `enabled: false`. `override_active_until`은 값이 없을 때 `1970-01-01 00:00:00+00`이다. 날짜로 보여 주면 안 된다.
- **DB 크기도 POST 없이 읽을 수 있다.** 지표 API(DB-7)에 `pg_database_size_bytes`, `node_filesystem_avail_bytes`, `node_filesystem_size_bytes`가 있다. 디스크 95%와 DB 크기 500MB 두 기준을 v0.1 권한만으로 함께 볼 수 있다.
- v2 사용량 미터는 403이고 이유가 "This endpoint is not available yet."이다. v0.1에서 쓰지 않는다.
- 경로 후보(모두 DB 직접 연결 없이 쓴다)
  1. `GET /v1/projects/{ref}/config/disk/util`: `fs_size_bytes`, `fs_used_bytes`, `fs_avail_bytes`. 권한 Disk config Read only. 안정성 표시 없음. 문서상 디스크 지표는 하루 한 번 갱신되므로 증가 속도는 일 단위로만 볼 수 있다.
  2. `GET /v1/projects/{ref}/readonly`: 읽기 전용 모드 여부(`enabled`, `override_enabled`, `override_active_until`). 권한 Read-only mode Read only.
  3. `GET /v2/organizations/{slug}/usage/meters/database_size`: 조직 단위 과금 미터, 최대 60일. Alpha 표시.
  4. `POST /v1/projects/{ref}/database/query/read-only`: `pg_database_size()`를 SQL로 실행한다. 권한 Database Read only, Beta·experimental 표시. POST라서 이번 실측에서 부르지 않는다(6장, 사용자 결정).
  5. `analytics/metrics`의 디스크 관련 시계열: `pg_database_size_bytes`와 `node_filesystem_*`가 있다(실측).
- Free 플랜 동작(문서, database-size): 디스크는 2GB로 고정이고 자동으로 늘지 않는다. 디스크 사용률이 95%가 되면 DB가 읽기 전용이 되고(SQLSTATE 25006), 95% 아래로 내려가면 풀린다. 디스크가 가득 차면 Postgres가 멈춘다. **500MB는 DB 크기의 조직 단위 쿼터**로, 청구 기간의 일평균으로 판정하고 넘으면 402(fair use) 제한이 걸린다. 문서는 500MB 쿼터가 읽기 전용 모드를 일으키지 않는다고 밝힌다.
- 기존 가정과 다른 점: PRD는 DB-6을 "Supabase 지표"로 보고, 11장 위험에서 "Supabase DB 500MB"를 한도로 적었다. 실제로는 기준이 둘(디스크 95%, 조직 일평균 500MB)이고, 결과도 다르다(읽기 전용 / 402).
- 샘플: `supabase/db-6-disk-util.json`, `db-6-readonly.json`, `db-6-usage-meter-db-size.json`

### DB-7 DB CPU·메모리·IO — 동작함
- **실측(2026-12-22):** PAT의 Logs 읽기 권한으로 200. 지표 289종. 한도는 분당 10회다.
- 쓸 지표: CPU `node_cpu_seconds_total`·`node_load1`, 메모리 `node_memory_MemAvailable_bytes`·`node_memory_MemTotal_bytes`, IO `node_disk_io_time_seconds_total`, 연결 `pg_stat_database_num_backends`·`max_connections_connection_count`, 풀러 `pgbouncer_pools_client_waiting_connections`.
- CPU와 IO는 누적 카운터라 두 번 읽어 차이를 내야 한다. 처음 연결한 직후에는 1분쯤 값을 보여 줄 수 없다.
- 덤으로 `pg_stat_database_deadlocks_total`, `pg_database_wraparound_age_datfrozenxid_seconds`, `pgrst_db_pool_waiting`, `node_vmstat_oom_kill`도 있다. v0.2의 DB-3·DB-8·DB-9 일부를 DB 직접 연결 없이 볼 수 있다.
- **바뀔 예정 [문서]:** [2026-12-17 공지](https://supabase.com/changelog/55497-metrics-api-auth-postgrest-deprecation)에 따르면 2027년 초부터 2027-03-01 사이에 `pgrst_db_pool_waiting`이 없어진다. `pgbouncer_*`는 아직 정해지지 않았다고 적혀 있다.
- 엔드포인트: `GET /v1/projects/{ref}/analytics/metrics` (Prometheus 텍스트, `instance_id`를 빼면 primary). 권한 **Logs Read only**. service_role·secret 키가 필요 없다.
- 한도: 사용자·프로젝트당 분당 10회이고 다른 수집기와 나눠 쓴다. 문서는 1분에 한 번 긁으라고 권한다.
- 안정성: 문서는 "현재 베타"라고 밝힌다(OpenAPI에는 표시 없음). 문서 예시의 `/analytics/endpoints/metrics`는 OpenAPI에서 deprecated다.
- 응답: 약 200개 시계열(CPU, IO, WAL, 연결, 쿼리 통계). 400은 프로젝트가 active·healthy 상태가 아니라는 뜻이다.
- 쓰지 않는 경로: `https://<ref>.supabase.co/customer/v1/privileged/metrics`는 secret 키나 service_role 키만 받고 액세스 토큰은 받지 않는다(문서 원문). 금지 키가 필요하므로 쓰지 않는다.
- Free: Grafana Cloud 가이드가 "Free와 Pro에서 동작"이라고 적은 것이 간접 근거다.
- 샘플: `supabase/db-7-metrics-families.json`(지표 이름·종류 전체, 값 제외), `db-7-metrics.json`(본문 앞부분)

### SB-1 프로젝트 상태·서비스별 헬스 — 동작함
- **실측(2026-12-22):** 프로젝트와 서비스 7개의 상태가 `ACTIVE_HEALTHY` 같은 값으로 온다. 헬스 조회는 약 0.8초 걸렸다. `realtime.info.region`은 프로젝트 리전과 다를 수 있다. SB-7의 리전 대조에는 프로젝트의 `region`을 쓴다.
- **헬스 조회가 사용자 트래픽으로 섞이는 것으로 보인다**(추론). 자세한 내용은 SB-4에 있다.
- `GET /v1/projects/{ref}`: `status`(ACTIVE_HEALTHY, ACTIVE_UNHEALTHY, COMING_UP, INACTIVE, PAUSING, RESTORING, UPGRADING 등), `region`, `database.version` 등. 권한 Project settings Read only.
- `GET /v1/projects/{ref}/health?services=auth,db,db_postgres_user,pooler,realtime,rest,storage`: `services`가 필수다. 서비스별 `healthy`, `status`, `error`. 같은 권한.
- 탐색: `GET /v1/projects`(Projects account-wide), `GET /v1/organizations`(Organizations).
- 둘 다 정식이고 플랜 제한 표시가 없다. 요청 한도는 기본 분당 120회다.
- 샘플: `supabase/c-3-projects.json`, `sb-1-project.json`, `sb-1-health.json`. `database.version`은 네 마디 숫자라 IP로 잘못 가려졌다(`<IPV4>`)

### SB-2 무료 플랜 일시정지 예고 — 요청 수는 동작함 · 플랜 API 응답은 확인 못 함 · 문서와 다름
- **실측(2026-12-22):** `usage.api-requests-count`는 `{count}` 숫자 하나만 준다. 기간이 응답에 없어 판정에 쓰기 어렵다. `usage.api-counts?interval=7day`는 하루 단위로 서비스별 요청 수를 준다. 판정에는 이것을 쓴다.
- **기록이 없는 날은 행이 빠진다.** 7일을 조회해도 날짜 수보다 적은 행이 올 수 있다. 빠진 날은 0으로 채워야 한다. 시각에는 시간대 표시가 없다(호출 시각과 맞춰 보면 UTC다).
- 조직 권한이 없는 토큰으로는 플랜 조회가 403이다. Organization settings 읽기 권한이 없으면 SB-2와 PC-15·PC-14의 Free 판정을 할 수 없다.
- 플랜: `GET /v1/organizations/{slug}`의 `plan`(free/pro/team/enterprise 등). 권한 Organization settings Read only.
- 최근 요청 수: `GET .../analytics/endpoints/usage.api-requests-count`(집계 기간이 문서에 없다), `usage.api-counts?interval=7day`(기간별 Auth·Realtime·REST·Storage 요청 수). 권한 Usage analytics Read only, 분당 30회.
- 정지 조건(문서, 2026-12-21 다시 확인): Free 프로젝트는 7일 동안 활동이 적으면 정지될 수 있다. 정확한 수치는 없고, "지난 1주 동안 하루 몇 번의 DB 요청이면 보통 충분하다"는 정도만 적혀 있다. 정지 약 1주 전에 경고 이메일을, 정지 뒤 확인 이메일을 보낸다. 정지 후 1년 안에 복구할 수 있다.
- **정지가 다가온다는 API·대시보드 신호는 문서에 없다.** 공식 신호는 이메일뿐이다.
- 정지 상태: `GET /v1/projects/{ref}`의 `status`가 INACTIVE 또는 PAUSING인지 본다. INACTIVE가 정지 상태라는 해석은 추정이다.
- 기존 가정과 다른 점: PRD는 "플랜 + 최근 요청 수"로 예고한다. 공식 기준이 없으므로 StackMooa의 판정은 추정이 되고 "의심" 등급이 맞다. 또 앱이 Data API 대신 DB에 직접 연결하면(Prisma 같은 ORM이 풀러로 접속하는 경우) DB 활동이 `usage.api-counts`에 잡히지 않을 수 있다. 이 경우 오탐이 난다(추론, 실측으로 확인 필요).
- 샘플: `supabase/sb-2-requests-count.json`, `sb-4-api-counts-7day.json`, `sb-2-organization.json`(403)

### SB-3 Advisors 점검 결과 — 동작함 · HEALTH는 확인 못 함
- **실측(2026-12-22): HEALTH 분류의 결과는 아직 보지 못했다.** security 결과는 SECURITY, performance 결과는 PERFORMANCE로 왔다. 이 경로로는 HEALTH가 오지 않는 것인지, 보고할 문제가 있을 때만 오는 것인지는 구별하지 못했다. `advisor_check_unavailable`도 아직 보지 못했다. **v0.1은 HEALTH가 오지 않는다고 보고 설계하고, 오면 받아 쓰는 쪽이 안전하다.**
- 등급은 ERROR, WARN, INFO다. 같은 종류의 경고가 대상마다 하나씩 온다(예: `authenticated_security_definer_function_executable`은 함수마다 하나씩). 건별로 알리면 화면이 넘치므로 **`name`으로 묶어 "같은 문제 N곳"처럼** 보여 줘야 한다.
- PC-10은 ERROR만 보므로 WARN만 있는 프로젝트에서는 아무것도 뜨지 않는다. 로그인하지 않은 사용자가 실행할 수 있는 함수(`anon_security_definer_function_executable`, WARN) 같은 결과는 SB-3 목록에서만 보인다.
- `GET /v1/projects/{ref}/advisors/security?lint_type=sql`, `GET /v1/projects/{ref}/advisors/performance`. 권한 Advisors Read only(OAuth 범위는 database:read). **experimental**("바뀌거나 없어질 수 있음") 표시가 있다.
- 응답: `lints[]`의 `name`, `title`, `level`(ERROR/WARN/INFO), `categories`, `description`, `detail`, `remediation`, `metadata`(schema, name, entity 등), `cache_key`.
- Supabase 문서(Detecting issues)는 WARN·ERROR만 보고하고 INFO는 기본으로 알리지 말라고 권한다.
- Health 점검(OpenAPI, 2026-12-21 확인)
  - 2026-10-02 발표에 따르면 Advisors의 Health 탭은 Data API·Auth·Storage·Edge Functions 에러율을 보여 주고, 대시보드나 Management API에서 실행한다.
  - 공개 OpenAPI v1의 advisors 경로는 security·performance 두 개뿐이다. `lint_type` 매개변수는 security에만 있고 값은 `sql` 하나다.
  - 그러나 두 경로가 함께 쓰는 lint 스키마의 `categories`는 PERFORMANCE·SECURITY·**HEALTH** 세 가지다. `name` 목록 45개 안에 다음 Health 계열 이름이 있다.
    - 에러율: `log_data_api_error_rate_high`, `log_auth_error_rate_high`, `log_storage_error_rate_high`, `log_edge_function_error_rate_high`
    - DB 연결: `db_connection_limit_reached`, `db_connection_failing`, `db_not_reachable`, `instance_db_down`
    - 인스턴스: `instance_alert_firing`, `instance_telemetry_lost`
    - Realtime: `realtime_concurrent_users_near_limit`, `realtime_authorization_timeouts`, `realtime_postgres_changes_spike`
    - 기타: `project_not_active`, `advisor_check_unavailable`
  - PRD가 SB-3에 기대한 "에러율 급증, 연결 한도 도달"과 이름이 맞는다. `advisor_check_unavailable`은 StackMooa의 "확인 불가"와 대응시킬 수 있다.
  - 이 결과가 기존 두 경로 중 어디로, 어떤 플랜에서, 실행을 따로 걸어야 오는지(on demand)는 명세에 없다.
- lint 필드: 위 목록에 더해 `facing`, `observed_at`이 있다(OpenAPI).
- 샘플: `supabase/sb-3-advisors-security-counts.json`·`sb-8-advisors-performance-counts.json`(종류별 개수), `sb-3-advisors-security.json`, `sb-8-advisors-performance.json`(테이블·함수 이름은 가림)

### SB-4 Data API 오류·지연·요청량 — 동작함 · 문서와 다름
- **실측(2026-12-22):** 상태 코드별 건수와 `response.origin_time`의 95백분위를 집계했다. 상태 코드에는 101(웹소켓 연결)도 나올 수 있다. 4xx·5xx 기록의 모양은 아직 보지 못했다. `response.origin_time`은 문서대로 밀리초로 보면 자연스러운 값이다.
- `usage.api-counts` 한도는 헤더 기준 분당 10회다(문서는 30회). 기록이 없는 구간은 행이 빠지고, 5분쯤 뒤 다시 불러도 같은 값이 왔다. 실시간 애니메이션(H-2b)의 근거로 쓰기에는 늦을 수 있다.
- **감시 호출이 사용자 요청으로 섞인다(추론, 근거 강함).** `edge_logs`에 `/rest-admin/v1`, `/admin/v1`, `/customer/v1`처럼 사용자 앱이 쓰지 않는 경로가 있었다. 첫 실행 뒤 다시 조회하니 `/rest-admin/v1`, `/customer/v1`, `/auth/v1`이 1건씩 늘었다. `usage.api-counts`에도 헬스를 조회한 시각에 auth 1건과 rest 1건이 잡혔다.
- **설계 영향:** 그대로 두면 앱이 만든 요청이 요청량(SB-4)과 "평소" 기준(A-10)을 흐린다. 아무도 쓰지 않는 프로젝트도 활동이 있어 보여 **일시정지 예고(PC-15)를 놓칠 수 있다.** 로그 집계에서 관리용 경로를 빼고, 헬스 조회 주기를 길게 잡는다. 헬스 조회 횟수만큼 요청 수를 빼는 보정도 검토한다.
- 로그: 새 로그 엔드포인트(DB-5와 같음)에서 `source='edge_logs'`(API 게이트웨이)로 거른다. PostgREST 자체 로그는 `postgrest_logs`다.
- 필드: `log_attributes['response.status_code']`, `['response.origin_time']`(업스트림 응답 시간, ms), `['request.method']`, `['request.path']`, `['request.host']`. 문서는 `toInt32OrZero`가 값이 없을 때 0을 돌려준다고 경고한다. 0을 측정값으로 읽으면 안 된다.
- 요청량: `GET .../analytics/endpoints/usage.api-counts?interval=` (15min·30min·1hr·3hr·1day·3day·7day). 결과는 `total_auth_requests`, `total_realtime_requests`, `total_rest_requests`, `total_storage_requests`. 분당 30회. PRD 9장이 "알파"라고 적은 것과 달리 v1 사용량 엔드포인트에는 안정성 표시가 없다(Alpha는 v2 사용량 미터에 붙어 있다).
- 샘플: `supabase/sb-4-edge-status.json`, `sb-4-edge-paths.json`, `sb-4-api-counts-1hr.json`, `sb-4-api-counts-7day.json`

### SB-5 Auth 로그인 실패·레이트 리밋 — 조회는 동작함 · 실패 기록은 확인 못 함
- **실측(2026-12-22):** `path`, `status`와 함께 `auth_event.action`(예: `token_revoked`)이 온다. 로그인 실패와 429의 모양은 아직 보지 못했다.
- 문서에 없던 키로 `login_method`, `grant_type`, `metering`, `user_id`가 있다. 감사 로그(`auth_audit_logs`)는 앞머리가 `auth_event`가 아니라 **`auth_audit_event`**다.
- 로그: `source='auth_logs'`(감사 로그는 `auth_audit_logs`).
- 필드: `log_attributes['status']`(HTTP), `['path']`, `['method']`, `['level']`, `['msg']`, `['duration']`(**나노초**), `['auth_event.action']`, `['auth_event.actor_id']`, `['remote_addr']`. 마지막 두 개는 개인정보라 저장할 때 가려야 한다(PRD 7장).
- 로그인 실패를 가리키는 `auth_event.action`·`msg` 값은 문서에 없다. `/token` 경로의 400·429는 경로와 상태 코드로 셀 수 있다.
- 남은 확인: 테스트 프로젝트에서 일부러 틀린 비밀번호로 몇 번 로그인해 두면 실패 기록의 형태를 확인할 수 있다.
- 샘플: `supabase/sb-5-auth.json`

### SB-6 Edge Functions 에러·실행 시간 — 동작함
- **실측(2026-12-22):** 같은 24시간의 로그 집계와 통계 API의 합계가 일치했다.
- **`functions.combined-stats`의 `result` 필드(명세에 없던 것):** `timestamp`, `request_count`, `success_count`, `redirect_count`, `client_err_count`, `server_err_count`, `avg/min/max_execution_time`, `avg/max_cpu_time_used`, `avg_memory_used`·`avg_heap_memory_used`·`avg_external_memory_used`, `log_count`, `log_error_count`·`log_warn_count`·`log_info_count`. 1day 조회에서 시간 단위 시각의 행이 왔다.
- 한도가 분당 120회이고 로그 쿼터를 쓴다는 표시가 없으므로 **평소 감시는 이 API로 하고, 로그 조회는 문제가 보일 때만** 하는 편이 좋다. 다만 함수마다 한 번씩 불러야 한다.
- `function_logs`에 `event_type`, `reason`, `boot_time`, `cpu_time_used`가 있어 종료 이유를 볼 수 있을 것으로 보인다. 타임아웃과 부팅 오류 기록의 모양은 아직 보지 못했다.
- 목록: `GET /v1/projects/{ref}/functions`. 권한 Edge Functions Read only. `id`, `slug`, `name`, `status`, `version`, `created_at`, `updated_at`(정수), `verify_jwt` 등.
- 통계: `GET .../analytics/endpoints/functions.combined-stats?interval=&function_id=`. 둘 다 필수이고 interval은 15min·1hr·3hr·1day다. 권한 Usage analytics Read only. **`result` 항목의 형식이 명세에 정의돼 있지 않다.** 한도 표에 행이 없다.
- 로그: `source='function_edge_logs'`(호출: `response.status_code`, `execution_time_ms`, `function_id`, `version`), `source='function_logs'`(console 출력: `level`, `event_type`, `execution_id`).
- 샘플: `supabase/sb-6-functions.json`, `sb-6-combined-stats.json`, `sb-6-function-edge.json`

### SB-7 Supabase 상태 페이지 — 동작함 · 문서와 다름
- **2026-12-22에 다시 재니 `summary.json` 형식이 달라졌다.** 컴포넌트가 189개 모두 들어 있고 `scheduled_maintenances`(예정 점검 3건)가 생겼다. `incidents` 키는 여전히 없었다. 진행 중 사고가 없어서 빠진 것인지는 알 수 없다. 하루 만에 달라졌으므로 키가 있을 수도 없을 수도 있다고 보고 읽어야 한다. 나머지 결과(`components.json` 189개, 묶음 필드 없음, 사고 25건, 404 두 곳)는 같았다.
- 예정 점검에는 리전 이름과 시각이 본문에 글로 적혀 있다. 내 리전의 점검을 미리 알려 주는 데 쓸 수 있다.
- 실측(2026-12-21, 인증 없음, `probe-external.ts`)
  - `summary.json` 200: `page`, `status`(`indicator`, `description`), `components`. **컴포넌트가 Auth 하나뿐이고 `incidents`·`scheduled_maintenances` 키가 없다.**
  - `components.json` 200: 컴포넌트 189개. 이름은 23종으로, 서비스 이름 5종(Auth, Billing & Payments, Dashboard, Logging & Observability, Realtime)과 리전 이름 18종이 있다. 리전 이름 항목은 184개로 같은 리전 이름이 여러 번 반복된다. **`group_id`·`group` 같은 묶음 필드가 없어서, 반복되는 리전 이름이 각각 어느 서비스의 것인지 알 수 없다.** 측정 시점에는 모두 operational이었다.
  - `incidents.json` 200: 사고 25건(2026-11-02~2026-12-17, 모두 resolved, 영향 minor 18·major 2·none 5). **영향받은 컴포넌트 필드(`components`)가 없다.** 리전 이름이 사고 제목에 들어간 것이 11건, 업데이트 본문에 들어간 것이 13건이었다. 리전 판단은 글자 맞추기로만 할 수 있다.
  - `status.json` 200. Statuspage 표준 경로인 `incidents/unresolved.json`과 `scheduled-maintenances/upcoming.json`은 404다.
  - 응답 헤더는 `Server: Vercel`이고 ID는 ULID 형식이다. 페이지 HTML에 incident.io가 14번 나온다. incident.io가 제공하는 Statuspage 호환 API로 보이지만, HTML 언급에 기댄 추정이다.
  - 요청 한도 헤더는 없었다. 공식 API 문서도 찾지 못했다.
- 비교(A-11용): Vercel 상태 페이지(`www.vercel-status.com/api/v2/summary.json`)는 일반 Statuspage 형식이다. 컴포넌트 67개 중 8개가 그룹이고, `group_id`·`incidents`·`scheduled_maintenances`가 있다.
- 기존 조사와 다른 점: 기존 조사는 "Statuspage 형식으로 보임"이라고 적었다. 경로와 필드 이름은 호환되지만 요약 형식이 날마다 다를 수 있고, 서비스·리전 대응 정보가 없다.
- 설계 영향(A-11 "내 문제인지 공급자 장애인지"): 진행 중 사고는 `incidents.json`에서 `resolved_at`이 없는 것으로 찾는다(unresolved 경로가 없음). 내 프로젝트 리전(SB-1의 `region`)이 사고 제목·본문에 들어 있는지로 관련성을 추정한다. 서비스 대응 정보가 없으므로 화면 문구는 "공급자 쪽 장애 가능성"처럼 추정임을 드러내야 한다.
- 샘플: `external/sb-7-supabase-status-summary.json`, `sb-7-supabase-status-components.json`, `sb-7-supabase-status-incidents.json`, 개수 집계 `sb-7-status-derived.json`, Vercel `a-11-vercel-status-summary.json`. 샘플 파일은 배열을 20개까지만 남기므로, 개수는 `sb-7-status-derived.json`을 본다.

### SE-5 노출되면 안 되는 파일 — 동작함
- **실측(2026-12-22):** SPA는 없는 경로에도 200과 대체 화면을 준다. 임의 경로와 본문이 같은지, 내용 서명이 맞는지로 걸러냈다. **상태 코드만 보면 모든 경로가 오탐이 된다.** 기준선 비교와 내용 서명이 꼭 필요하다.
- 방식: 공급자 API 없이 본인 도메인에 GET을 보낸다. 경로는 `/.env`, `/.env.local`, `/.env.production`, `/.git/HEAD`, `/.git/config`, `/.DS_Store`, `/backup.sql` 7개다. 모든 경로에 200을 주는 SPA를 가려내려고 임의 경로 응답을 기준선으로 함께 받는다. 본문은 저장하지 않고 상태 코드, 길이, 내용 서명 일치 여부만 남긴다.
- 샘플: `external/se-5-exposure.json`

### OP-1 배포·버전 변경 — 동작함 · 문서와 다름
- **실측(2026-12-22):** `/v7/deployments` 200. preview와 production 배포가 한 목록에 섞여 온다.
- **`production`·`READY`가 "서비스 중"을 뜻하지 않는다.** 아직 승격하지 않은 production 배포는 `readySubstate`가 `STAGED`이고, 서비스 중인 배포는 `PROMOTED`다. 도메인 자동 연결(`autoAssignCustomDomains`)을 끄고 수동으로 승격하는 프로젝트에서는 서비스 중인 배포가 최근 목록에 없을 수도 있다.
- **설계 영향:** 서비스 중인 배포는 프로젝트 응답의 `targets.production`에서 읽고, 그 ID가 바뀐 때를 배포 시점으로 삼는다. 목록의 최신 production을 쓰면 PC-7(배포 후 회귀)이 아직 나가지도 않은 배포를 원인으로 지목하고, AP-4 스트림도 엉뚱한 배포에 붙는다.
- Vercel 배포: **`GET /v7/deployments?projectId=&limit=`**. 기존 조사(02-application.md, 07-operations.md)의 `/v6/deployments`는 명세에 없다. 필드는 `uid`, `state`, `readyState`, `target`, `createdAt`, `ready`, `creator`, `meta`(git 정보), `errorCode`, `errorMessage`, `inspectorUrl` 등이다. 한도는 사용자당 분당 500회(조회)다.
- Vercel 프로젝트 목록: 명세 기준 **`GET /v10/projects`**(문서 예시는 아직 `/v9`).
- Vercel 빌드 로그: `GET /v3/deployments/{idOrUrl}/events`. 빌드 실패 원인 확인용이다.
- Supabase: 함수 목록의 `version`, `updated_at`으로 함수 배포를 알아낸다(SB-6과 같은 호출).
- 샘플: `vercel/op-1-deployments-summary.json`, `op-1-live-deployment.json`, `op-1-deployments.json`, `c-5-projects.json`, `h-2a-domains.json`, `12-plan.json`

### OP-4 백업 — API는 동작함(Free에서 빈 목록) · 자동 백업은 무료 플랜에서 안 됨(문서)
- **실측(2026-12-22):** 오류가 아니라 **200과 빈 목록**이 온다: `backups: []`, `pitr_enabled: false`, `physical_backup_data: {}`. Free의 응답이다.
- **목록이 비어 있어도 `walg_enabled`는 `true`일 수 있다.** 그래서 "백업이 켜져 있다"는 근거로 쓰면 안 된다. 백업 유무는 `backups`가 비었는지로 본다.
- 엔드포인트: `GET /v1/projects/{ref}/database/backups`. 권한 Backups Read only. 안정성 표시가 없다(PRD 12장이 "실험적"으로 분류한 근거를 찾지 못했다).
- 응답: `region`, `walg_enabled`, `pitr_enabled`, `backups[]`(`status`, `inserted_at`, `is_physical_backup`), `physical_backup_data`.
- Free: 문서는 "Pro, Team, Enterprise 프로젝트를 매일 자동으로 백업한다"고만 적는다. Free는 자동 백업 대상이 아니다. 이때 API가 무엇을 주는지는 문서에 없다.
- PC-14의 "Free 플랜이라 자동 백업 없음"은 플랜 값(SB-2)만으로 판정할 수 있어 이 API 응답과 관계없이 성립한다.
- 샘플: `supabase/op-4-backups.json`

---

## 4. PRD 12장 "실제 계정으로 확인할 사실"

| 12장 질문 | 판정 | 답 | 남은 것 |
|---|---|---|---|
| 실험적·베타 API(Advisors, 지표, 백업 목록, 로그)가 무료 플랜에서 어떤 응답을 주는지 | **동작함**(Free) | 넷 다 200이다. Advisors는 결과 목록, 지표는 289종, 백업은 빈 목록, 로그는 집계 결과를 준다 | - |
| 요청 한도가 문서와 같은지 | **문서와 다름** | 기본 120회와 지표 10회는 같다. 사용량 API는 문서 30회, 실제 10회다. 새 로그 API는 문서에 없고 실제 10회다(2.2) | 로그 10회가 평소 한도인지 |
| 모니터링 전용 역할에 `pg_monitor`를 줄 수 있는지 | **확인 못 함** | 문서에 없다. DB 직접 연결이 필요한 v0.2 범위라 실측하지 않았다 | v0.2 설계 때 테스트 프로젝트로 확인한다. 지표 API로 대신할 수 있는 것이 많다(DB-7) |
| Vercel 토큰을 읽기 전용으로 만들 수 있는지 | **문서와 다름**(PRD 가정과 다름) | 만들 수 없다. 세 범위 모두 읽기와 쓰기를 준다(문서). Project 범위로도 v0.1에 필요한 조회가 된다(실측) | 쓰기가 되는지는 시험하지 않았다(GET만 보냄) |
| 과거 런타임 로그 조회 API를 Hobby에서 쓸 수 있는지 | **무료 플랜에서 안 됨**(문서) | 공개 API가 없다. 실시간 스트림은 Hobby에서 열린다(실측) | 로그 줄 형식(AP-4) |
| Supabase 로그 테이블·필드 이름 | **문서와 다름**(PRD·기존 조사 가정) | `logs` 테이블 하나, 필터 열은 `source`. 소스별 키 전체는 `logs-1-attribute-keys.json`에 있다 | `postgrest_logs`의 키는 보지 못했다 |
| Supabase Free의 일시정지 조건과 DB 용량을 넘었을 때의 동작 | **확인 못 함**(문서로만 확인) · 문서와 다름(PRD의 500MB 가정) | 정지: 7일 동안 활동이 적으면 정지될 수 있고 정확한 수치는 없다. 용량: 디스크 95%에서 읽기 전용, 500MB는 조직 일평균 쿼터이고 넘으면 402 | 실측하려면 프로젝트를 멈추거나 용량을 채워야 해서 하지 않았다 |
| Vercel Hobby의 사용량 API | **무료 플랜에서 안 됨**(실측) | `GET /v1/billing/charges`가 404 `Plan not found.`를 돌려준다 | Project 범위 토큰이라서 막혔을 가능성은 배제하지 못했다. OP-9는 P1이라 v0.1을 막지 않는다 |

---

## 5. PRD·기존 조사와 다른 점 (요약)

PRD를 어떻게 고칠지는 [README.md](README.md)의 "PRD 변경 제안"에 모았고, 2026-12-22에 PRD에 반영했다. 여기에는 사실만 적는다.

1. Supabase `logs.all`이 제거됐다(410). 새 로그 API는 ClickHouse SQL, 단일 `logs` 테이블, `log_attributes` 맵을 쓴다. PRD 9장의 "로그 30회" 한도는 제거된 엔드포인트 기준이고, 새 엔드포인트의 한도는 문서에 없다(실측 헤더는 분당 10회).
2. Supabase 로그 조회에 스캔량 쿼터가 생겼고(아직 강제 전), 문서가 주기적 폴링을 권하지 않는다. PRD 9장에 없는 제약이다.
3. Supabase 지표는 secret 키 없이 PAT(Logs 읽기)로 읽을 수 있다(베타). 문서 예시 경로 `/analytics/endpoints/metrics`는 deprecated이고 `/analytics/metrics`가 현재 경로다.
4. PRD 9장의 "사용량 API는 알파"는 v2 사용량 미터에만 해당한다. v1 `usage.*`에는 표시가 없다. "백업 목록은 실험적"이라는 근거는 찾지 못했다. "Advisors는 실험적"은 맞다.
5. Free의 읽기 전용 전환 기준은 디스크 2GB의 95%다. 500MB는 조직 단위 일평균 쿼터이고 결과는 402 제한이다.
6. Free는 자동 백업 대상이 아니다(문서 확인). PRD PC-14와 기존 조사(07-operations)도 이미 그렇게 보고 있어 충돌은 없다. 백업 API는 빈 목록을 준다(Free 실측).
7. Free 일시정지에는 공식 기준 수치와 사전 신호 API가 없고, 공식 경고 이메일이 약 1주 전에 온다.
8. Vercel 토큰에는 읽기 전용 범위가 없다. PRD C-5·7장의 "기본은 읽기 전용" 원칙을 Vercel에는 그대로 적용할 수 없다.
9. Vercel 과거 런타임 로그의 공개 API가 없다. 실시간 스트림에는 실행 시간·메모리 필드가 없다.
10. Vercel 배포 목록은 `/v7/deployments`, 프로젝트 목록은 `/v10/projects`다.
11. Supabase 상태 페이지는 Statuspage 호환이지만 요약 형식이 하루 사이에 달라졌고, 서비스·리전 대응 정보와 사고의 영향 컴포넌트 정보가 없다.
12. DB 직접 연결 없이 읽기 전용 SQL을 실행하는 경로(`POST /database/query/read-only`, 베타)가 생겼다. v0.2의 DB 직접 연결이나 pg_monitor 의존 일부를 대신할 수 있다.
13. Supabase가 2026-10에 Advisors에 에러율 Health 점검을 넣었다. 공개 OpenAPI에 Health 전용 경로는 없지만, advisors 응답 스키마에 HEALTH 분류와 에러율·DB 연결 한도 lint 이름이 들어 있다. HEALTH 결과가 실제로 오는 것은 아직 보지 못했다.

14. `usage.*` API의 한도는 문서의 30회가 아니라 10회다(실측 헤더).
15. Vercel의 최신 production 배포가 서비스 중인 배포가 아닐 수 있다. `targets.production`을 봐야 한다(실측).
16. 감시 호출이 Supabase 로그와 요청 수에 사용자 요청처럼 섞이는 것으로 보인다(실측에 근거한 추론).

기존 조사의 미확인 항목 중 문서로 풀린 것: Edge Functions interval 허용값(SB-6), Free 읽기 전용 전환 조건(DB-6), Free 일시정지 조건의 문구(SB-2), Supabase 상태 페이지 형식(SB-7, 실측).

---

## 6. 확인하지 못한 것과 이유

| 남은 것 | 이유 | 확인하는 방법 |
|---|---|---|
| 조직 조회 API가 `plan`을 어떤 값으로 주는지 | Organizations, Organization settings 권한이 없는 토큰으로는 403이다 | 토큰에 두 권한을 Read only로 더하고 `probe-supabase.ts`를 다시 실행한다. SB-2 구현 때 해도 된다 |
| HEALTH 결과가 advisors로 오는지 | 우리가 부른 응답에서는 아직 보지 못했다 | 문서로는 점검을 POST로 돌려야만 온다. 부르기로 정했을 때만 5단계에 본다 |
| 23505 제약 이름, 로그인 실패, 함수 타임아웃의 기록 모양 | 아직 보지 못했다 | 테스트 프로젝트에서 일부러 만든 뒤 로그를 조회한다 |
| Vercel 런타임 로그 줄 형식, 504 메시지, 끊기는 방식 | 아직 보지 못했다. 20초만 읽었다 | `VERCEL_LOG_TRIGGER_URL`에 함수 주소를 넣고 다시 잰다 |
| 로그 조회의 스캔량 | 응답에 정보가 없다 | 대시보드 사용량 화면 |
| 정지된 프로젝트의 `status`, 용량 초과 동작 | 정상 프로젝트에 영향을 준다 | 버려도 되는 테스트 프로젝트 |
| 토큰 만드는 화면에 "만료 없음"이 있는지 | API로 알 수 없다 | 사용자가 화면에서 확인 |

### 사용자가 정할 것
- `POST /v1/projects/{ref}/database/query/read-only`를 실측할지. **급하지 않게 됐다.** DB 크기를 지표 API로 읽을 수 있기 때문이다(DB-6).
- Vercel `POST /v1/observability/events`(비공개 과거 로그 API)는 공개 명세에 없어 부르지 않는다.

### 샘플 점검 (2026-12-22)
- 스크립트의 자체 점검과 별도 검사(설정 값 대조, 남은 문자열 전체 훑어보기)로 토큰, 프로젝트 ref, 이메일, IP, 내 도메인, 팀 ID, 테이블·함수·브랜치 이름이 남지 않았음을 확인했다.
- 요청 수, 지표 종류, 리전, 생성 시각, 점검 종류별 개수처럼 식별하기 어려운 운영 정보는 샘플에 남아 있다. 그래서 샘플은 공개하지 않기로 했고(2026-12-23), 문서에서도 이런 값을 뺐다.

---

## 7. 출처

문서는 모두 2026-12-21에 읽었다. 실측은 2026-12-22에 했다.

- Supabase OpenAPI: https://api.supabase.com/api/v1-json , https://api.supabase.com/api/v2-json
- Supabase Management API 소개·요청 한도: https://supabase.com/docs/reference/api/introduction
- Supabase PAT: https://supabase.com/docs/guides/platform/personal-access-tokens
- Supabase 지표: https://supabase.com/docs/guides/observability/metrics
- Supabase 로그: https://supabase.com/docs/guides/observability/logs , https://supabase.com/docs/guides/observability/advanced-log-filtering , https://supabase.com/docs/guides/observability/log-field-reference
- Supabase logs.all 제거 변경 기록: https://supabase.com/changelog/48235-migration-of-supabase-management-api-logs-all-analytics-endpoint-to-logs-endpoint
- Supabase 로그 조회 쿼터: https://supabase.com/docs/guides/platform/manage-your-usage/logs-query
- Supabase DB 크기·디스크: https://supabase.com/docs/guides/platform/database-size
- Supabase 백업: https://supabase.com/docs/guides/platform/backups
- Supabase 일시정지: https://supabase.com/docs/guides/platform/free-project-pausing , https://supabase.com/docs/guides/deployment/going-into-prod
- Supabase 문제 감지 가이드: https://supabase.com/docs/guides/observability/detecting
- Supabase Select 2026 발표(Health 점검): https://supabase.com/blog/select-2026-operate-with-confidence
- Supabase 역할: https://supabase.com/docs/guides/database/postgres/roles
- Vercel OpenAPI: https://openapi.vercel.sh/
- Vercel 토큰: https://vercel.com/docs/accounts/access-tokens (원문은 `.md` 버전으로 읽었다)
- Vercel 요청 한도: https://vercel.com/docs/limits
- Vercel 런타임 로그: https://vercel.com/docs/logs/runtime , https://vercel.com/docs/rest-api/logs/get-logs-for-a-deployment
- Vercel Observability·Query: https://vercel.com/docs/observability , https://vercel.com/docs/observability/observability-plus , https://vercel.com/docs/query
- Vercel 드레인·Hobby·과금: https://vercel.com/docs/drains , https://vercel.com/docs/plans/hobby , https://vercel.com/docs/rest-api/billing/list-focus-billing-charges
- 상태 페이지(실측): https://status.supabase.com/api/v2/summary.json , `/components.json`, `/incidents.json`, https://www.vercel-status.com/api/v2/summary.json
