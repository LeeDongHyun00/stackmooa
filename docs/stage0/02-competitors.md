# 경쟁 도구 조사 (0단계)

- 조사일: 2026-12-21
- 범위: 웹 공개 자료만 봤다. 계정을 만들거나 제품을 직접 써 보지 않았다.
- 표기: **[확인]** = 공식 페이지(제품 사이트·공식 문서·공식 블로그·공식 GitHub)에서 직접 확인했다. **[2차]** = 검색 결과 요약, 리뷰·비교 사이트, 커뮤니티 글처럼 공식이 아닌 자료에서 봤다. **[추정]** = 조사자의 일반 지식이나 추론이며 이번에 다시 확인하지 않았다.
- 가격과 한도는 자주 바뀐다. README에 숫자를 쓰기 전에 공식 가격 페이지를 다시 확인한다.
- 검토: 같은 날 Supabase 일시정지 안내, Detecting issues 가이드, Select 2026 블로그를 다시 읽었다. Health checks 행의 감지 기준은 블로그가 아니라 Detecting issues 가이드에 나온 것이라 출처를 바로잡았고, 지표 행에 Management API 경로를 더했다.

---

## 결론 요약

1. 같은 개념(Supabase+Vercel 흐름도를 움직여 보여 주는 로컬 데스크톱 앱)을 하는 도구는 찾지 못했다. 다만 **Supabase와 Vercel이 자기 대시보드에 비슷한 기능을 빠르게 넣고 있어서** 이 두 회사가 가장 큰 위협이다. Supabase는 Advisor로 에러율 이상을 감지하고(2026-10), Vercel은 무설정 이상 알림과 AI 조사 기능이 있다(유료).
2. RLS 점검은 Supabase Advisors와 여러 무료 스캐너(Supaguard, rls-checker 등)가 이미 한다. 무료 플랜 일시정지도 Supabase가 1주 전에 이메일로 알린다. 따라서 이 두 점검만으로는 차별점이 되지 않는다. 차별점은 **두 서비스를 한 흐름으로 묶고, 무료 플랜에서도 동작하며, 쉬운 말로 다음 행동을 알려 주는 것**이다.
3. 기존 Supabase·Vercel 연동 도구(Sentry, Better Stack, Axiom, Datadog)는 대부분 SDK 설치, 유료 로그 드레인, 에이전트, service_role 키가 필요하다. 그래서 무료 플랜 초보자에게는 진입 장벽이 높다.
4. 가장 가까운 SaaS는 **SlyDuck**(Supabase 상태+Vercel 배포+업타임을 한 화면에 보여 줌)이다. 메뉴 막대 앱(DeployBar 등)은 배포 상태만 보여 준다. 흐름 애니메이션은 Kiali와 Netflix Vizceral이 먼저 했다(전문가용).
5. README 비교표는 Grafana·Datadog·Uptime Kuma 대신 **Supabase·Vercel 기본 대시보드, Sentry, Uptime Kuma, Grafana(+Supabase 공식 대시보드)**로 바꾸는 편이 정직하다. SlyDuck은 가격·기능을 다시 확인한 뒤 넣을지 정한다(아래 제안 표).

---

## 그룹 1. Supabase·Vercel 전용 감시

| 도구 | 무엇인가 | 가격·라이선스 | 강점 | 약점 (대상 사용자 기준) | StackMooa와의 차이 | 출처 |
|---|---|---|---|---|---|---|
| **Supabase 대시보드: Advisors (Security·Performance)** | splinter(Postgres 린터) 기반 결정적 점검. RLS 꺼짐, 비효율 RLS 정책, 외래 키 인덱스 없음 등을 찾는다. Studio, MCP `get_advisors`, CLI `supabase db advisors`, Management API로 볼 수 있다 [확인] | Supabase 기본 기능. 무료 플랜 포함 여부는 문서에 명시되지 않음 [추정: 전 플랜 제공] | 공식이라 정확하다. API로 꺼낼 수 있다 | 대시보드에 들어가야 보인다. 새 결과를 외부 채널(Slack 등)로 알리는 기능은 찾지 못했다 [추정] | StackMooa의 PC-10은 이 Advisors 결과를 가져와 **알림·쉬운 문장·흐름도 위치**를 붙이는 것이다. 점검 자체는 Supabase 것이다. README에서 이 점을 밝혀야 한다 | [Advisors 문서](https://supabase.com/docs/guides/monitoring-and-debugging/advisors), [Detecting issues](https://supabase.com/docs/guides/observability/detecting) |
| **Supabase Advisor Health checks (2026-10-02 발표)** | Data API·Auth·Storage·Edge Functions의 에러율이 평소 범위를 넘으면 Advisors 페이지의 새 Health 탭에 표시한다 [확인: 블로그]. 대시보드나 Management API에서 필요할 때 실행한다(on demand) [확인: 블로그]. Health 탭이 쓰는 감지 기준 수치는 발표에 없다 [확인: 명시 없음] | 플랜 제공 범위는 발표에 없다 [확인: 명시 없음] | StackMooa H-1·PC-7과 겹치는 "평소 대비 에러 증가"를 공식이 직접 한다 | 실행해서 열어 봐야 보인다. 이메일·Slack 알림은 발표에 없다 [확인]. Health 전용 API 경로는 없다. 다만 공개 OpenAPI의 advisors 응답 스키마에 HEALTH 분류와 `log_data_api_error_rate_high`·`db_connection_limit_reached` 같은 lint 이름이 들어 있다 [확인: OpenAPI 2026-12-21]. 기존 security·performance 경로가 이 결과를 실제로 돌려주는지는 실측 전이다([03 SB-3](03-api-findings.md)) | **차별점을 위협한다**(아래 절). 판단 기준은 아래 Detecting issues 가이드의 점검 기본값을 참고할 수 있다 | [Select 2026 블로그](https://supabase.com/blog/select-2026-operate-with-confidence) |
| **Supabase Detecting issues 가이드** | 사람이나 AI 에이전트가 로그 SQL로 직접 돌리는 점검 모음이다. 예를 들어 API·Auth 서버 에러 점검은 직전에 끝난 UTC 1시간과 그 앞 1시간을 비교한다. 서버 에러 20건 이상, 1% 이상, 앞 구간의 2배 이상이면 보고하고, 두 구간 중 하나라도 응답이 100건 미만이면 "판단 불가"로 둔다. 결과는 finding·clear·unable to assess 세 가지다 [확인] | 문서(무료) | 기준 수치와 결과 상태가 구체적이다. 문서는 이 수치를 "서비스 보장이 아닌 시작용 알림 정책"이라고 밝힌다 [확인] | 직접 실행해야 한다. 알림을 보내 주지 않는다 [확인] | 경쟁 도구가 아니라 참고 자료다. StackMooa A-6·A-10·PC-7의 기본값 출발점으로 쓸 수 있다 | [Detecting issues](https://supabase.com/docs/guides/observability/detecting) |
| **Supabase Reports·Logs Explorer·Database Connections** | Reports로 지표 시각화, Logs Explorer(ClickHouse 기반)로 로그를 SQL 조회, 2026-10부터 연결 세션·idle in transaction·막힌 쿼리를 보고 종료할 수 있다 [확인] | 기본 기능. Database Connections는 "모든 프로젝트에 기본으로 켜짐" [확인]. 로그 보존은 Free 1일(PRD 6.7 표) | 원본 데이터에 가장 가깝다 | 숫자와 SQL 중심이라 초보자는 무엇이 위험한지 판단하기 어렵다 [추정] | StackMooa는 같은 데이터를 흐름도·문장으로 바꿔 보여 준다 | [Observability 문서](https://supabase.com/docs/guides/observability), [Select 2026](https://supabase.com/blog/select-2026-operate-with-confidence) |
| **Supabase 무료 플랜 일시정지 안내** | 7일 동안 활동이 적으면 일시정지한다. 문서는 "지난 1주 동안 하루 몇 번의 DB 요청이면 보통 충분하다"고 적는다. 정지 약 1주 전에 경고 이메일, 정지 뒤 확인 이메일을 보낸다. 정지 후 1년까지 복구할 수 있다 [확인]. 정지가 다가온다는 API·대시보드 신호는 문서에 없다(이메일뿐) [확인] | 무료 | 공식 경고가 이미 있다 | 이메일을 놓치기 쉽다 [추정] | PC-15는 공식 이메일과 겹친다. "앱 안에서, 해결 방법과 함께"라는 점만 다르다. 이메일보다 먼저 알리려면 공식 신호가 없으므로 최근 요청 수로 직접 추정해야 하고, 그만큼 오탐 위험이 있다. 데모·README의 대표 점검으로 내세우기에는 약하다 | [Project Pausing](https://supabase.com/docs/guides/platform/free-project-pausing) |
| **Supabase Metrics API + supabase-grafana** | 프로젝트마다 Prometheus 형식 지표 엔드포인트가 있다. 공식 Grafana 대시보드(200개 이상 패널)와 예시 알림 규칙을 준다 [확인] | supabase-grafana는 MIT라고 Supabase 블로그가 밝힘 [2차: 검색 요약]. Grafana Cloud 무료 등급 있음 | 매우 상세하다 | Prometheus·Grafana를 직접 구축해야 한다. 이 가이드가 쓰는 프로젝트 주소(`<ref>.supabase.co/customer/v1/privileged/metrics`)는 **secret(service_role) 키**가 필요하다 [확인] | StackMooa는 service_role 키를 받지 않는다(C-3). 대신 같은 지표를 Management API `GET /v1/projects/{ref}/analytics/metrics`로 읽을 수 있고, 이 경로는 범위 지정 PAT(Logs 읽기)를 받는다고 문서에 적혀 있다(베타) [확인]. 무료 플랜 실측은 [03-api-findings.md](03-api-findings.md)의 DB-7 참고 | [Grafana self-hosted 가이드](https://supabase.com/docs/guides/telemetry/metrics/grafana-self-hosted) |
| **Supabase MCP 서버** | AI 도구가 로그(`get_logs`, `query_logs`), Advisors(`get_advisors`)를 읽는다. `read_only=true`, `project_ref`로 범위를 좁힐 수 있다 [확인] | 무료, 오픈소스(GitHub) [확인] | Claude·Cursor에서 "내 프로젝트 괜찮아?"를 바로 물을 수 있다. Supabase는 "모니터링 프롬프트·일정"까지 제공한다 [확인] | 터미널·AI 도구에 익숙해야 한다. 상시 감시·알림은 없다 [추정] | StackMooa의 "AI에게 물어보기"와 겹친다. 차이는 상시 감시, 흐름도, 마스킹·미리보기다 | [Supabase MCP 문서](https://supabase.com/docs/guides/ai-tools/mcp), [GitHub](https://github.com/supabase/mcp) |
| **Vercel Observability (기본)** | 함수 에러율·타임아웃, 경로별 분석, 외부 API 호출, CDN 요청 등 [확인] | **모든 플랜에 추가 비용 없이 포함** [확인]. 볼 수 있는 기간: Hobby 12시간, Pro 1일, Enterprise 3일 [확인] | 공식이고 무료이며 경로별로 바로 볼 수 있다 | Hobby는 지표가 제한된다(P75 정렬, 경로별 세부는 Plus 필요). 대부분의 지표 쿼리는 Plus가 필요하다 [확인] | Supabase 쪽은 보이지 않는다. StackMooa는 두 서비스를 한 흐름으로 잇는다 | [Vercel Observability](https://vercel.com/docs/observability) |
| **Vercel Observability Plus·이상 알림·Vercel Agent 조사** | 설정 없이 함수 실행 시간·5xx 급증 같은 이상을 알리고(이메일·Slack·웹훅), Vercel Agent가 원인 후보와 다음 행동을 제안한다 [2차: 공식 문서 검색 요약] | Pro 이상에서만 [확인: Hobby는 Pro로 올려야 함]. 사용량 과금 100만 이벤트당 $1.20 [2차]. 조사는 주기당 10회 포함, 추가 $0.30+토큰 [2차] | "무설정 이상 감지 + AI 원인 분석"이 StackMooa H-1·L-1과 같은 방향이다 | Hobby(무료)에서는 쓸 수 없다 [확인]. Supabase는 보지 않는다 | **차별점을 위협한다**(유료 사용자 한정). 무료 사용자에게는 StackMooa가 이 기능의 대안이 된다 | [Observability Plus](https://vercel.com/docs/observability/observability-plus), [Agent Investigation](https://vercel.com/docs/agent/investigation), [Anomaly alerts GA](https://vercel.com/changelog/anomaly-alerts-ga) |
| **Vercel MCP 서버** | `https://mcp.vercel.com` 원격 MCP(OAuth). 배포 목록·상태, 런타임 로그 조회 [2차: 공식 문서 검색 요약] | 무료 [추정] | AI 도구에서 배포·로그 확인 | 상시 감시·알림은 없다 [추정] | Supabase MCP와 같다 | [Vercel MCP tools](https://vercel.com/docs/agent-resources/vercel-mcp/tools) |
| **Sentry** | 에러·성능 추적 SaaS. Vercel 마켓플레이스 네이티브 연동(결제·계정을 Vercel에서 관리) [2차]. Supabase 로그 드레인 대상이기도 하다 [2차] | 무료 Developer 플랜(1명) [확인: 공식 가격 페이지 제목]. 상세 한도는 [2차]. 오픈소스 셀프호스팅 가능 [추정: FSL 라이선스] | 코드 수준 에러·스택 트레이스가 가장 강하다 | 앱에 SDK를 넣어야 한다. 흐름·DB 설정 위험은 보지 않는다 [추정] | StackMooa는 코드 수정 없이 토큰만으로 연결한다(8장 "SDK 계측 안 함"). 둘은 함께 쓸 수 있다 | [Sentry 가격](https://sentry.io/pricing/), [Vercel 마켓플레이스](https://vercel.com/marketplace/sentry), [Sentry Supabase drain](https://docs.sentry.io/product/drains/integration/supabase/) |
| **Better Stack (Logs·Uptime)** | 로그·업타임·상태 페이지 SaaS. Vercel 로그 드레인 연동, Supabase 로그 드레인 연동 [확인: 공식 문서] | 비공개 SaaS. 무료 등급 있음(모니터 수는 자료마다 5~10개로 다름) [2차]. **Supabase 연동은 Pro 이상 필요** [확인] | 업타임·알림·상태 페이지가 잘 만들어져 있다 | 로그 연동은 양쪽 모두 유료 플랜이 필요하다. Supabase 드레인은 별도 과금 [2차] | StackMooa는 무료 플랜에서 API 조회로 동작한다 | [Better Stack Supabase](https://betterstack.com/docs/logs/supabase/), [Supabase Log Drains](https://supabase.com/docs/guides/observability/log-drains) |
| **Axiom** | 로그 분석 SaaS. Supabase·Vercel 로그 드레인 대상 [2차] | 이번 조사에서 가격을 확인하지 못했다 | 대용량 로그 검색 | 드레인 전제라 무료 플랜 사용자에게는 맞지 않는다 [추정] | 위와 같다 | [Supabase Log Drains](https://supabase.com/docs/guides/observability/log-drains) |
| **Datadog Supabase 연동** | Datadog Agent가 Supabase 지표 엔드포인트와 Postgres를 수집한다 [확인] | Datadog 무료: 호스트 5개, 지표 1일 보존 [확인]. Agent 7.62.0 이상 필요 [확인] | 전문가용 통합 관측 | Agent를 돌릴 서버와 service_role 키가 필요하다 [확인] | 대상 사용자와 겹치지 않는다 | [Datadog Supabase](https://docs.datadoghq.com/integrations/supabase/), [Datadog 가격](https://www.datadoghq.com/pricing/) |
| **Checkly** | 합성 모니터링(API·브라우저 검사). Vercel 네이티브 연동 [2차] | 무료 Hobby 플랜 있음 [2차] | 배포 후 자동 검사 | 테스트 코드를 써야 한다 [추정] | StackMooa는 코드 없이 수동 관측만 한다 | [Checkly 가격](https://www.checklyhq.com/pricing/), [Vercel 연동](https://vercel.com/integrations/checkly) |
| **Highlight.io / Baselime / Logflare** | Highlight는 LaunchDarkly에 인수되어 2026-02-28에 서비스를 종료하고 LaunchDarkly로 옮긴다고 공지했다 [확인: Highlight 블로그 검색 결과]. Baselime은 Cloudflare에 인수됐다(2024-04) [확인] | - | - | 사실상 독립 선택지가 아니다 | 비교표에 넣지 않는다. Logflare는 Supabase 로그 기반이 된 서비스로 [추정] 따로 비교할 필요가 없다 | [Highlight 공지](https://www.highlight.io/blog/launchdarkly-migration), [Cloudflare 발표](https://blog.cloudflare.com/cloudflare-acquires-baselime-expands-observability-capabilities/) |
| **SlyDuck** | Supabase 프로젝트 상태(Healthy·Unhealthy·Pausing·Paused), 업타임, Lighthouse 성능, Vercel 배포를 한 화면에 모으고 이메일로 알린다. "Supabase 문제가 느려짐의 원인인지" 연결해 보여 준다고 주장한다 [확인: 제품 페이지] | 가격 페이지를 확인하지 못했다(404). SaaS로 보인다 [추정]. 오픈소스 여부 명시 없음 | 대상 사용자(Supabase로 만든 1인 서비스)가 StackMooa와 같다. 24시간 감시 | RLS·일시정지 사전 경고 언급 없음 [확인: 페이지에 없음]. 데이터가 외부 서버로 간다 [추정] | **가장 가까운 SaaS**. StackMooa는 로컬·오픈소스·흐름도·실무 점검으로 다르다. 반대로 24시간 감시는 SlyDuck이 앞선다 | [SlyDuck Supabase](https://slyduck.com/integrations/supabase) |
| **Supaguard** | Supabase 보안 스캐너. RLS 오설정, 노출된 키, PII·PCI 데이터를 찾고 PDF 리포트를 만든다 [2차: Product Hunt] | 무료 스캔 일부, 유료 결제 추가 [2차] | 보안 점검이 StackMooa보다 깊다 | 일회성 스캔 중심. RLS 변화 감지·Slack 알림은 "계획"이라고 했다 [2차] | StackMooa의 PC-10보다 범위가 넓은 전문 도구. StackMooa는 감시+흐름도의 일부로만 다룬다 | [Product Hunt](https://www.producthunt.com/posts/supaguard) |
| **RLS 점검 오픈소스 (hand-dot/supabase-rls-checker 등)** | 웹사이트가 쓰는 Supabase의 RLS를 확인하는 Chrome 확장, CLI·GitHub Action 형태의 점검기 등 여러 개 [2차] | 대부분 MIT·Apache-2.0 [2차] | 무료, CI에 넣을 수 있다 | 일회성. 흐름·알림 없음 | "RLS 꺼짐 발견"은 이미 흔한 기능이다 | [rls-checker](https://github.com/hand-dot/supabase-rls-checker) |
| **일시정지 방지 도구 (supabase-pause-prevention, Staygreen 등)** | 주기적으로 DB를 호출해 정지를 막거나, 정지되면 알린다 [2차] | 대부분 무료 | 단순하다 | 한 가지 문제만 다룬다 | PC-15와 겹친다 | [supabase-pause-prevention](https://github.com/travisvn/supabase-pause-prevention) |
| **Herdr 모드: Supabase + Vercel Insights** | 터미널 작업 공간 Herdr(Apache-2.0)의 확장. Supabase DB와 Vercel 배포를 패널·Grafana 풍 차트로 보여 준다 [확인: 모드 페이지] | Herdr는 Apache-2.0, 모드 라이선스는 페이지에 없음 | 두 서비스를 한곳에 모은다는 발상이 같다 | 터미널 사용자용. 알림 언급 없음 [확인] | 대상 사용자가 다르다(숙련자). 아이디어 수준의 겹침 | [Herdr mod](https://herdr.dev/mods/antonyjaen/herdr-supabase-vercel-insights/) |

---

## 그룹 2. 흐름도·서비스 맵형 관측

| 도구 | 무엇인가 | 가격·라이선스 | 강점 | 약점 (대상 사용자 기준) | StackMooa와의 차이 | 출처 |
|---|---|---|---|---|---|---|
| **Kiali** | Istio 서비스 메시 콘솔. 트래픽 애니메이션: 성공 요청은 원, 에러는 빨간 마름모, 요청이 많을수록 촘촘하다 [확인: Kiali 문서] | 오픈소스(Apache-2.0) [추정] | StackMooa H-2b와 **같은 시각 언어**를 이미 쓴다 | Kubernetes+Istio가 있어야 한다 | 관리형 서비스(Vercel·Supabase)에는 쓸 수 없다. StackMooa는 토큰만으로 그린다 | [Kiali features](https://pre-v1-41.kiali.io/documentation/v1.35/features) |
| **Netflix Vizceral** | 노드·연결선과 트래픽 양을 주면 WebGL로 흐름을 애니메이션하는 컴포넌트 [확인: GitHub] | Apache-2.0 [확인]. 오래 유지보수되지 않은 것으로 보인다 [추정] | 대규모 트래픽 흐름을 "한눈에" 보여 주는 원조 | 라이브러리일 뿐 데이터 수집이 없다 | 경쟁자가 아니라 참고 자료. React Flow 대신 쓸 후보는 아니지만 애니메이션 표현을 배울 수 있다 | [Netflix/vizceral](https://github.com/Netflix/vizceral) |
| **Datadog Service Map** | APM 추적으로 서비스 의존성을 그린다. 가격표에는 "Service dependency visualizations"가 APM 기능으로 나온다 [확인] | APM 호스트당 월 $31부터(연간) [확인] | 자동 구성, 강력한 분석 | 유료, 코드 계측·에이전트 필요, 데이터가 외부로 나간다 | StackMooa는 계측 없이 플랫폼 API만으로 그린다 | [Datadog 가격](https://www.datadoghq.com/pricing/) |
| **Grafana (Tempo 서비스 그래프, Node Graph)** | 추적 데이터로 서비스 그래프를 그린다 [추정] | OSS(AGPL-3.0) [추정]. Grafana Cloud 무료: 로그·추적 각 50GB/월, 14일 보존 [2차: 공식 페이지 검색 요약] | 무엇이든 그릴 수 있다 | 구축·계측이 필요하다 | 비교표의 기존 설명이 맞다 | [Grafana 무료 등급](https://grafana.com/products/cloud/free-tier/) |
| **Coroot** | eBPF로 코드 수정 없이 서비스 맵·로그·프로파일·SLO·알림을 만든다 [2차] | Apache-2.0, Community Edition 무료 [2차] | "계측 없이 자동 서비스 맵"이라는 점이 StackMooa와 철학이 같다 | 자기 서버·Kubernetes에 설치해야 한다. 서버리스(Vercel)는 볼 수 없다 [추정] | 대상 환경이 다르다(직접 운영 서버). v0.2(SSH) 이후에는 비교 대상이 된다 | [Coroot editions](https://coroot.com/editions), [GitHub](https://github.com/coroot/coroot) |
| **Multiplayer** | OpenTelemetry로 시스템 구조·데이터 흐름을 자동 문서화하는 협업 플랫폼 [2차] | 무료 등급 있음, 유료 가격은 자료마다 다르다 [2차] | "살아 있는 아키텍처 다이어그램" | OTel 계측이 필요하다 [2차]. 팀 협업 중심 | 문서화 도구에 가깝고 실시간 상태 감시는 아니다 [추정] | [SiliconANGLE 기사](https://siliconangle.com/?p=661646) |
| **New Relic·Dynatrace Smartscape·Honeycomb·SigNoz·Odigos·Pixie·Hubble** | 모두 추적·eBPF 기반 서비스 맵 또는 의존성 그래프를 제공하는 전문가용 관측 도구 [추정] | 이번 조사에서 가격·라이선스를 다시 확인하지 않았다 | 대규모 환경에서 강하다 | 계측·클러스터·에이전트가 필요하다. 초보자 대상이 아니다 [추정] | 비교표에는 Datadog 하나로 대표시키면 충분하다 | (미확인) |
| **Cloudcraft·Holori 등 클라우드 다이어그램 도구** | AWS 등 클라우드 계정을 읽어 구조도를 그린다 [추정] | 유료 중심 [추정] | 자동 구조도 | 정적인 구조도. 요청 흐름·에러를 보여 주지 않는다 [추정] | v0.2 AWS 연결 때 참고. v0.1 경쟁자는 아니다 | [Cloudcraft 가격](https://cloudcraft.co/pricing) |

---

## 그룹 3. 데스크톱·셀프호스팅 경량 모니터

| 도구 | 무엇인가 | 가격·라이선스 | 강점 | 약점 (대상 사용자 기준) | StackMooa와의 차이 | 출처 |
|---|---|---|---|---|---|---|
| **Uptime Kuma** | 셀프호스팅 업타임 모니터. 2.0 정식판 2025-10-20 [2차: 여러 기사], 이후 2.1·2.2 [2차] | MIT [2차] | 설치가 쉽고 알림 채널이 많다 | 서버(또는 Docker)를 따로 띄워야 한다. 업타임·응답만 본다 | 비교표의 기존 설명이 맞다. 단 "설치할 서버가 필요하다"를 더하는 게 정확하다 | [GitHub](https://github.com/louislam/uptime-kuma), [linuxiac 2.0 기사](https://linuxiac.com/uptime-kuma-2-0-arrives-with-mariadb-support-modern-ui-refresh/) |
| **Beszel** | 허브+에이전트 구조의 경량 서버 모니터(CPU·메모리·디스크·Docker) [2차] | MIT [확인: GitHub 요약] | 가볍고 예쁘다 | 서버 지표만 본다. 에이전트 설치 필요 | v0.2 서버 영역과 겹친다. v0.1과는 겹치지 않는다 | [henrygd/beszel](https://github.com/henrygd/beszel) |
| **Netdata** | 초 단위 서버 지표, 자동 대시보드·이상 감지 | Agent GPL-3.0+, UI는 별도 라이선스(NCUL1) [2차]. Community 무료 5노드 [확인: 가격 페이지 요약] | 설치 즉시 수천 개 지표 | 에이전트 설치. 초보자에게 지표가 너무 많다 | 위와 같다 | [Netdata 가격](https://netdata.cloud/pricing) |
| **Gatus·Kener·Upptime·OpenStatus** | 헬스체크·상태 페이지 도구. OpenStatus는 AGPL-3.0, 호스팅 무료 1개 모니터(10분 간격), 유료 $30/월부터 [2차: OpenStatus 자체 비교 페이지] | 대부분 오픈소스 [추정: Gatus Apache-2.0, Upptime MIT] | 상태 페이지·외부 확인 | 외부 확인만 한다 | StackMooa의 외부 확인(IN-1)은 이 도구들의 일부 기능에 해당한다 | [OpenStatus 가격](https://openstatus.dev/pricing) |
| **Vercel 메뉴 막대 앱 (DeployBar, vercel-deployment-menu-bar, vercel-menubar, Deployed Yet?, Pulse, Deplog, Menuflare 등)** | macOS 메뉴 막대에서 Vercel 배포 상태를 보여 준다. DeployBar는 Vercel·Railway·Netlify·Render·Cloudflare Pages를 보고 토큰을 Keychain에 저장한다 [2차] | 일부 MIT·무료, 일부 유료($4.99~$6.99) [2차] | 가볍고 "토큰만 넣으면 끝" | 배포 성공·실패만 본다. Supabase·에러·DB는 없다. 대부분 macOS 전용 | StackMooa의 트레이 상주(D-1)와 "토큰만으로 연결"은 이미 익숙한 패턴이다. 이 앱들보다 깊은 감시가 차별점 | [DeployBar](https://www.producthunt.com/products/deploybar), [andrewk17 앱](https://vercel-deployment-menu-bar.vercel.app), [jordienr/vercel-menubar](https://github.com/jordienr/vercel-menubar) |
| **Better Stack Uptime** | 업타임·상태 페이지·온콜 SaaS | 비공개 SaaS, 무료 등급 있음(모니터 수 자료마다 다름) [2차] | 완성도 높은 알림·온콜 | 업타임 중심, 데이터 외부 저장 | 그룹 1 참조 | [Better Stack](https://betterstack.com/) |
| **Stats (macOS)·Glances·Tauri 시스템 모니터들** | 자기 PC 또는 서버 하나의 자원 모니터 [추정] | 오픈소스 [추정] | 가볍다 | 서비스·클라우드를 보지 않는다 | 겹치지 않는다. Tauri 기반 "Supabase·Vercel 감시 앱"은 찾지 못했다 | (검색 결과에 해당 없음) |

**AI 운영 도구(초보자 대상)**: 별도 제품보다 플랫폼에 들어가는 흐름이 강하다. Vercel Agent 조사(유료), Supabase MCP의 모니터링 프롬프트·일정, Vercel MCP가 그 예다 [확인/2차, 위 표 참조]. 사용자가 Claude Code·Cursor에 MCP 두 개를 붙이면 "AI에게 물어보기"의 상당 부분을 직접 할 수 있다. StackMooa의 차이는 **상시 감시 + 흐름도 + 보내기 전 가리기·미리보기**다.

---

## 차별점을 위협하는 도구

| 위협 정도 | 도구 | 이유 | 대응 |
|---|---|---|---|
| **높음** | **Supabase 자체 기능** (Advisor Health checks, Advisors, Database Connections, MCP 모니터링 프롬프트) | 2026-10에 "평소보다 높은 에러율" 감지를 공식으로 넣었다. StackMooa의 P0 점검 중 RLS(PC-10)는 Advisors 결과를 그대로 쓰고, 일시정지(PC-15)는 공식 이메일이 있다. 앞으로 알림 채널까지 붙이면 Supabase 쪽 가치가 크게 줄어든다 | ① 공식 결과를 "가져와서 더 쉽게, 알림으로, 흐름 위에" 보여 준다는 점을 숨기지 않는다. ② **두 서비스를 잇는 판단**(배포 직후 Supabase 에러 증가, Vercel 함수 POST 반복+23505)에 집중한다. 한쪽 대시보드만으로는 할 수 없는 일이다 |
| **높음 (유료 사용자 한정)** | **Vercel Observability Plus + 이상 알림 + Vercel Agent 조사** | 무설정 이상 감지, Slack 알림, AI 원인 분석까지 한다. Pro로 올린 사용자에게는 Vercel 쪽 StackMooa 기능이 대부분 중복이다 | 대상 사용자를 "Vercel Hobby + Supabase Free"로 분명히 한다. README에 "Vercel Pro+Observability Plus를 쓴다면 Vercel 쪽은 그걸로 충분하다"고 정직하게 적는다 |
| **중간** | **SlyDuck** | Supabase 상태+Vercel 배포+업타임을 한 화면에 모으고 같은 대상(1인 개발자)을 노린다. 24시간 감시와 이메일 알림이 된다 | 로컬·오픈소스·흐름도·실무 점검으로 차별화. 24시간 감시가 없는 약점은 v0.3 전까지 남는다. 가격·기능을 출시 전에 다시 확인한다 |
| **낮음~중간** | **MCP 두 개 + AI 코딩 도구** | 개발자가 이미 Claude Code·Cursor를 쓰면 "내 Supabase 괜찮아?"를 바로 물을 수 있다 | 상시 감시·알림·초보자용 화면은 MCP로 대체되지 않는다. StackMooa의 MCP 서버(L-5)를 오히려 이 흐름에 올라타는 기능으로 본다 |

같은 개념(토큰 두 개로 Supabase+Vercel 흐름도를 움직이는 로컬 데스크톱 앱)을 그대로 하는 도구는 이번 조사에서 찾지 못했다. 다만 검색 범위가 제한적이라 "없다"고 단정하지는 않는다.

---

## PRD 10장 비교표 수정 제안

### 기존 표의 문제

1. **가장 먼저 비교될 대상이 빠졌다.** 사용자는 "Supabase·Vercel 대시보드에 이미 있는데 왜 따로 깔아야 하지?"를 먼저 묻는다. Grafana·Datadog은 대상 사용자가 거의 고려하지 않는 도구라 비교표가 허수아비처럼 보일 수 있다.
2. Datadog 설명 "유료이고"는 부정확하다. 무료 플랜(호스트 5개, 1일 보존)이 있다 [확인]. "흐름도(서비스 맵)는 유료 APM 기능"이 정확하다.
3. Uptime Kuma 설명에 "설치할 서버가 따로 필요하다"가 빠졌다. StackMooa와 실제로 갈리는 점이다.
4. StackMooa 행의 "무료·로컬 실행"은 맞지만 **약점(앱이 켜져 있을 때만 감시)**을 숨기면 PRD의 "정직하게" 원칙에 어긋난다.
5. RLS·일시정지 점검을 StackMooa 고유 기능처럼 쓰면 안 된다. 이 둘은 Supabase가 이미 하고 있다.

### 제안 표 (README용, 5~6개)

| 도구 | 잘하는 것 | 아쉬운 점 (Vercel Hobby + Supabase Free 1인 개발자 기준) |
|---|---|---|
| Supabase 대시보드 (Advisors·Reports·Logs) | 공식 보안·성능 점검(RLS 등), 에러율 이상 감지, 로그 SQL 조회. 무료 | Supabase 안쪽만 보인다. 대시보드에 들어가야 보이고 Vercel과 이어 보지 못한다 |
| Vercel Observability | 모든 플랜 무료 포함. 경로별 에러율·함수 분석. Pro+Observability Plus에서는 이상 알림과 AI 조사까지 | Hobby는 12시간만 보이고 지표가 제한된다. 이상 알림은 유료. Supabase는 보이지 않는다 |
| Sentry | 코드 수준 에러 추적·스택 트레이스. 무료 개발자 플랜 | 앱에 SDK를 넣어야 한다. DB 설정 위험·플랫폼 상태는 다루지 않는다 (함께 쓰기 좋다) |
| Uptime Kuma | 간편한 업타임 확인과 많은 알림 채널, MIT | 설치할 서버가 따로 필요하다. 업타임만 보고 로그·DB·설정 위험은 다루지 않는다 |
| Grafana (+ Supabase 공식 대시보드) | 무엇이든 그릴 수 있다. Supabase 지표용 공식 대시보드가 있다 | 구축과 운영 자체가 일이다. Supabase 공식 셀프 호스팅 구성은 secret 키를 쓰고, 무엇을 봐야 할지는 직접 정해야 한다 |
| **StackMooa** | 토큰 두 개로 30초 안에 움직이는 Vercel→Supabase 흐름도. 두 서비스를 이어 보는 점검(배포 후 회귀, 중복 요청 의심), Supabase의 공식 RLS 점검 결과, 백업 없음, 일시정지 가능성(추정)을 쉬운 말로 알리고, 해결은 AI와 공식 문서로 이어 줌. 무료·오픈소스·로컬 저장 | **앱이 켜져 있을 때만 감시한다**(24시간 감시는 v0.3 예정). 대규모 조직용 장기 보관·팀 권한은 하지 않는다. 코드 수준 에러 추적은 Sentry가 낫다 |

- Datadog은 표에서 빼고 본문 한 줄("대규모 조직용 통합 관측은 Datadog·New Relic이 낫다")로 옮기기를 권한다. 남기려면 "무료 플랜이 있지만 서비스 맵은 유료 APM, 데이터는 외부 저장"으로 고친다.
- SlyDuck은 출시 전에 가격·기능을 다시 확인한 뒤 넣을지 정한다. 넣는다면 "24시간 감시·업타임이 된다 / SaaS이고 흐름도·실무 점검은 없다"로 쓴다. 확인하지 못한 경쟁 SaaS를 README에 단정적으로 적지 않는다.
- PRD 2장의 "Datadog 등 SaaS: 유료이고" 문장도 "무료 등급이 있지만 핵심 기능은 유료이고 데이터가 외부로 나간다"로 고친다.

---

## 배울 점

1. **Supabase 문서의 점검 기본값을 출발점으로 쓴다.** Detecting issues 가이드의 API·Auth 서버 에러 점검은 직전에 끝난 UTC 1시간과 그 앞 1시간을 비교한다. 서버 에러 20건 이상 AND 1% 이상 AND 앞 구간의 2배 이상이면 보고하고, 두 구간 중 하나라도 응답이 100건 미만이면 "판단 불가"로 둔다. 결과는 "발견 / 이상 없음 / 판단 불가" 세 가지로 나눈다 [확인]. 문서는 이 수치를 서비스 보장이 아닌 시작용 알림 정책이라고 밝히고, Advisor Health 탭이 같은 기준을 쓰는지는 공개되지 않았다. A-6·A-10과 PC-7 설계의 기본값으로 쓰되 5단계 검증에서 조정한다.
2. **Advisors의 INFO는 알림하지 않는다.** Supabase 문서는 WARN·ERROR만 보고하고 INFO는 맥락으로 남기라고 권한다 [확인]. 알림 피로를 줄이는 기본값으로 쓴다.
3. **흐름도에 "사용자 → Supabase 직접" 경로를 꼭 넣는다.** supabase-js를 쓰는 앱은 브라우저가 Vercel을 거치지 않고 Supabase(Data API·Auth·Realtime)를 직접 부른다. 한 GitHub PR 리뷰도 이것을 지적했다 [2차]. "사용자 → Vercel → Supabase" 한 줄만 그리면 초보자에게 잘못된 그림을 가르친다.
4. **Kiali의 시각 언어를 참고한다.** 성공=원, 에러=빨간 마름모, 요청이 많을수록 촘촘하게 [확인]. 색만으로 구분하지 않는다는 D-6 요구와도 맞는다(모양으로도 구분).
5. **"공식 결과를 가져온다"를 장점으로 말한다.** RLS·Advisors 결과를 직접 만들지 않고 공식 결과를 가져오면 오탐 위험이 줄고 신뢰가 생긴다. README에 "Supabase Advisors 결과를 그대로 가져와 설명한다"고 적는다.
6. **메뉴 막대 앱들이 보여 준 기대치**: 토큰은 운영체제 보안 저장소(Keychain)에, 여러 팀·토큰 전환, 배포 상태 아이콘 변화. StackMooa 트레이 아이콘도 상태 색+모양으로 바뀌게 하면 좋다.
7. **Vercel Agent처럼 관련 알림을 하나의 사건으로 묶는다.** 여러 알림을 AI가 하나의 사건으로 묶는 방식 [2차]은 A-4(같은 알림 묶기)를 서비스 간 사건 묶기로 넓히는 힌트다.
8. **MCP는 경쟁이 아니라 통로다.** Supabase·Vercel 모두 공식 MCP가 있으므로, StackMooa MCP 서버(L-5)는 "두 MCP를 이은 요약 상태"를 주는 쪽으로 차별화한다.

---

## 확인하지 못한 것

- **SlyDuck의 가격·무료 등급·알림 채널**: 가격 페이지가 404였다. 오픈소스 여부도 확인하지 못했다.
- **Servelink**: 검색 결과에 "Supabase 프로젝트·한도 감시+즉시 알림" 도구로 나왔지만, 도메인이 만료되어 판매 중이었다. 서비스가 종료된 것으로 보이지만 확인하지 못했다.
- **Supabase Advisor Health checks의 플랜별 제공 범위, 알림 채널, 감지 기준 수치**: 발표에 명시되지 않았다. API로 받는 방법은 OpenAPI에 단서(HEALTH 분류 lint 이름)만 있고, 실제 응답은 토큰 실측으로 확인한다.
- **Vercel Observability Plus 정확한 가격**: 자료마다 기본료 유무가 다르다(최근 자료는 기본료 없음, 100만 이벤트당 $1.20). 공식 가격 페이지를 직접 보지 못했다.
- **Supabase 지표를 무료 플랜에서 PAT로 실제로 받을 수 있는지**: 문서상 Management API 경로(`/v1/projects/{ref}/analytics/metrics`)는 PAT(Logs 읽기)를 받는다(베타). secret 키가 필요한 것은 프로젝트 주소의 privileged 경로뿐이다. 무료 플랜에서 되는지는 토큰을 받은 뒤 실측한다([03-api-findings.md](03-api-findings.md) DB-7).
- **Supabase 로그 드레인 플랜**: 최근 블로그는 Pro부터, 일부 문서는 Team 이상이라고 한다.
- **Axiom, New Relic, Dynatrace, Honeycomb, SigNoz, Odigos, Pixie, Hubble, Holori의 현재 가격·라이선스**: 이번에 다시 확인하지 않았다(표에 [추정] 표기).
- **Better Stack·Sentry·Checkly 무료 등급의 정확한 한도**: 2차 자료끼리 숫자가 다르다.
- **Reddit(r/Supabase, r/nextjs)·Hacker News에서의 실제 사용자 반응**: 이번 조사에서는 해당 게시물을 직접 열어 보지 않았다. 같은 개념의 개인 프로젝트가 있을 가능성은 남아 있다.
- **Vercel 메뉴 막대 앱들의 라이선스·유지보수 상태**: 목록 페이지 기준이며 저장소를 직접 확인하지 않았다.
