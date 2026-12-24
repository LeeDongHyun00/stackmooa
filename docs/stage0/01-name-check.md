# 이름 점검: "stackPilot"을 써도 되는가

- 조사일: 2026-12-21
- 범위: GitHub, npm, crates.io, PyPI, Homebrew, 도메인(RDAP), 같은 이름의 제품·회사·상표(웹 검색)
- 방법: 읽기 전용 조회만 했다. 계정을 만들거나 등록하거나 양식을 제출하지 않았다.
- 검토: 같은 날 npm(`stackpilot`, `stack-pilot`, `stacknuri`, `stackmoa`), crates.io, GitHub 계정, .com RDAP, PyPI 결과 일부를 다시 조회했고 이 문서와 같은 결과가 나왔다.

> **2026-12-22 갱신: 이름은 StackMooa로 결정됐다.** 이 이름의 점검 결과와 판단은 [6장 "결정된 이름: StackMooa"](#6-결정된-이름-stackmooa)에 있다. 1~5장은 옛 이름 "stackPilot"을 조사한 기록과 후보 목록이다. 결정의 근거라서 그대로 둔다.

## 결론 요약

1. **"StackPilot"을 그대로 쓰는 것은 권하지 않는다. 위험도는 높다.**
2. 같은 분야(개발자 도구, 배포·서버 관리, 모니터링, 온콜/SRE)에서 "StackPilot"이라는 이름을 쓰는 제품이 확인된 것만 4개 이상이다. 그중 **StackPilot App**(stackpilotapp.com)은 macOS·Windows용 개발자 데스크톱 앱이라서 우리 제품과 가장 많이 겹친다. 또 다른 "StackPilot"(stackpilot-8eq.pages.dev)은 Vercel·Supabase를 다루는 오픈소스 인프라 도구라고 소개한다.
3. 호주에 **"StackPilot" 상표가 Class 42(소프트웨어 관련 서비스)로 등록되어 있다**(번호 2602437). 미국·EU·한국 상표 DB는 직접 검색하지 못했다.
4. 이름 자원도 대부분 이미 쓰이고 있다. npm `stackpilot`과 `@stackpilot` 스코프, PyPI `stackpilot`, GitHub `stackpilot`·`stack-pilot` 계정, 도메인 .com/.dev/.app/.io/.ai가 모두 사용 중이거나 등록되어 있다. 비어 있는 것은 crates.io `stackpilot`·`stack-pilot`(crates.io는 `stack_pilot`을 `stack-pilot`과 같은 이름으로 본다), npm `stack-pilot`·`stack_pilot`, PyPI `stack-pilot`, Homebrew `stackpilot` 정도다.
5. 아래 "대안 이름 후보" 표에는 GitHub·npm·crates.io·.com·.dev가 모두 비어 있는 이름이 여러 개 있다(상표는 검색하지 못함).

## 1. 이름 자원 점검 결과

| 확인 대상 | 결과 | 근거(URL 또는 명령) | 확인 여부 |
|---|---|---|---|
| GitHub 계정 `stackpilot` | **사용 중.** 개인 계정, 2010-05-14 생성, 공개 저장소 0개 | `gh api users/stackpilot` | 확인함 |
| GitHub 계정 `stack-pilot` | **사용 중.** 개인 계정(`Stack-Pilot`), 2025-06-29 생성, 공개 저장소 0개 | `gh api users/stack-pilot` | 확인함 |
| GitHub 조직 `stackpilot-ai` | **사용 중.** 조직, 2026-04-23 생성, 공개 저장소 0개 | `gh api users/stackpilot-ai` | 확인함 |
| GitHub 조직 `stackpilotapp` | **사용 중.** 조직(`StackPilotApp`), 공개 저장소 0개 | `gh api users/stackpilotapp` | 확인함 |
| GitHub `stackpilotai`, `stackpilothq` | 없음(404) | `gh api users/<name>` | 확인함 |
| GitHub 저장소 "stackpilot" | 50개 이상. 대부분 별 0~2개인 개인 프로젝트다. 눈에 띄는 것은 아래 별도 표에 정리했다 | `gh search repos stackpilot --limit 50` | 확인함 |
| npm `stackpilot` | **사용 중.** v1.0.0, 2025-06-08 게시, "Next.js 템플릿 생성 CLI" | https://registry.npmjs.org/stackpilot (200) | 확인함 |
| npm `stack-pilot` | 비어 있음(404) | https://registry.npmjs.org/stack-pilot | 확인함 |
| npm `stack_pilot` | 비어 있음(404) | https://registry.npmjs.org/stack_pilot | 확인함 |
| npm `@stackpilot` 스코프 | **사용 중.** `@stackpilot/analytics` v0.1.0이 있다(홈페이지 stackpilot.live) | https://registry.npmjs.org/@stackpilot%2Fanalytics (200) | 확인함 |
| npm 유사 패키지 | `stackpilot-tui`(터미널 시스템 모니터), `create-stackpilot`, `@setupsworks/stackpilot*` 여러 개, `@edgenroots/stackpilot` 등이 있다 | `https://registry.npmjs.org/-/v1/search?text=stackpilot` | 확인함 |
| crates.io `stackpilot` | 비어 있음(404) | https://crates.io/api/v1/crates/stackpilot | 확인함 |
| crates.io `stack-pilot` | 비어 있음(404) | https://crates.io/api/v1/crates/stack-pilot | 확인함 |
| crates.io `stack_pilot` | 비어 있음(404). crates.io는 `-`와 `_`를 같은 이름으로 보므로 `stack-pilot`과 한 묶음이다 | https://crates.io/api/v1/crates/stack_pilot | 확인함 |
| PyPI `stackpilot` | **사용 중.** v0.1.0, "로컬 마이크로서비스 프로세스 오케스트레이터(헬스체크 포함)", 저장소 github.com/subashsekar/stackpilot | https://pypi.org/pypi/stackpilot/json (200) | 확인함 |
| PyPI `stack-pilot` | 비어 있음(404) | https://pypi.org/pypi/stack-pilot/json | 확인함 |
| Homebrew cask/formula `stackpilot` | 없음(둘 다 404) | https://formulae.brew.sh/api/cask/stackpilot.json , .../formula/stackpilot.json | 확인함 |
| 도메인 stackpilot.com | **등록됨.** 2014-10-05 등록, 2028-10-05 만료, 등록기관 Name SRS AB. HTTP로 접속하면 리투아니아 호스팅 업체의 "등록된 도메인" 안내 페이지가 나온다(HTTPS 연결은 실패) | https://rdap.verisign.com/com/v1/domain/stackpilot.com , `curl http://stackpilot.com` | 확인함 |
| 도메인 stack-pilot.com | **등록됨.** 2025-05-22 등록, GoDaddy. "StackPilot - AI Oncall Software Engineer" 제품 사이트가 운영 중이다 | https://rdap.verisign.com/com/v1/domain/stack-pilot.com , https://www.stack-pilot.com/ | 확인함 |
| 도메인 stackpilot.dev | **등록됨.** 2025-04-06 등록, 등록기관 Cloudflare. HTTP와 HTTPS 모두 응답이 없어 어떤 사이트인지 확인하지 못했다 | https://pubapi.registry.google/rdap/domain/stackpilot.dev | 등록: 확인함 / 내용: 확인 못 함 |
| 도메인 stackpilot.app | **등록됨.** 2026-09-17 등록, Porkbun. 보안 테스트 도구(Interactsh) 서버 안내 페이지가 나온다 | https://pubapi.registry.google/rdap/domain/stackpilot.app , https://stackpilot.app | 확인함 |
| 도메인 stackpilot.io | **등록됨.** 2026-02-02 등록, 2029-02-02 만료. "StackPilot — Monitoring for n8n, Make & Zapier automations" 사이트가 있다. rdap.org는 404를 돌려줬지만 .io 레지스트리 RDAP에서는 등록 기록이 나왔다 | https://rdap.identitydigital.services/rdap/domain/stackpilot.io , https://www.stackpilot.io/ | 확인함 |
| 도메인 stackpilot.ai | **등록됨.** 2023-07-31 등록, GoDaddy. "StackPilot AI - Strategic Technology Selection Platform" 사이트가 있다 | https://rdap.org/domain/stackpilot.ai , https://www.stackpilot.ai/ | 확인함 |
| 도메인 stackpilot.live | **등록됨.** 2026-05-06 등록. "Stackpilot — analytics & a directory for indie apps" 사이트가 있다 | https://rdap.org/domain/stackpilot.live | 확인함 |
| 도메인 stackpilotapp.com | **등록됨.** 2026-02-20 등록. StackPilot App 제품 사이트가 있다 | https://rdap.verisign.com/com/v1/domain/stackpilotapp.com | 확인함 |

## 2. 같은 분야의 기존 제품·상표

겹침 정도는 우리 제품(개발자용 데스크톱 모니터링 앱, Supabase·Vercel 흐름도, Tauri, Windows/macOS)을 기준으로 매겼다.

| 이름 | 무엇인지 | URL | 겹침 정도 |
|---|---|---|---|
| **StackPilot App** | macOS(정식)와 Windows(베타)용 **유료 데스크톱 앱**이다. VPS를 프로비저닝하고, PHP·JS 앱을 SSH로 배포하고, MCP로 AI 도구를 연결한다. 14일 무료 체험이 있고 v1.5.4다. GitHub 조직 `StackPilotApp`도 있다 | https://www.stackpilotapp.com/ | **매우 높음.** 개발자용 데스크톱 앱이고 운영체제와 사용자층이 같다 |
| **StackPilot (AI DevOps autopilot)** | 11개 이상의 클라우드(**Vercel, Supabase** 포함)를 `stackpilot.yaml` 하나로 관리하는 인프라 자동화 도구다. "100% Open Source"라고 소개한다. 페이지가 연결한 GitHub 저장소(goldberg-aria/sp1)는 조회되지 않았다(404). 페이지 표기는 © 2024이고, 연락처 이메일은 stackpilot.com 도메인을 쓴다. 다만 이 회사가 stackpilot.com의 실제 소유자인지는 확인하지 못했다 | https://stackpilot-8eq.pages.dev | **매우 높음.** 대상 서비스(Vercel·Supabase)와 오픈소스라는 점이 같다 |
| **StackPilot – AI Oncall Software Engineer** | 장애 알림을 받아 원인을 분석하고 수정 PR을 만드는 AI 온콜 도구다. Datadog·Sentry·PagerDuty 등과 연동하고, 무료·월 $99·엔터프라이즈 요금제가 있다. BetaList(2025-10-23 게재), G2 등에도 올라 있다 | https://www.stack-pilot.com/ , https://betalist.com/startups/stackpilot | **높음.** 장애·모니터링 분야다 |
| **StackPilot (stackpilot.io)** | n8n·Make·Zapier 자동화 **모니터링** 서비스다. 고장, 지연, 비용 급증 시 Slack으로 알린다 | https://www.stackpilot.io/ | **높음.** 모니터링과 알림이 핵심 기능이다 |
| **StackPilot AI (stackpilot.ai)** | 기업용 기술 선택(AI 인프라·클라우드 비교) 플랫폼이다 | https://www.stackpilot.ai/ | 중간. 클라우드 분야지만 기능은 다르다 |
| **Stackpilot (stackpilot.live)** | 인디 앱용 프라이버시 중심 분석 SDK와 디렉터리다. npm `@stackpilot/analytics`를 갖고 있다 | https://www.stackpilot.live/ | 중간. 개발자 대상이고 npm 스코프를 이미 쓰고 있다 |
| GitHub `cheburek4535/StackPilot` | **Tauri + Rust + SvelteKit 데스크톱 앱**으로 개발 프로젝트를 만들고 관리하고 실행한다. 별 7개, AGPL-3.0, 2026-11-29에 마지막 push | https://github.com/cheburek4535/StackPilot | 높음. 기술 스택과 분야가 같다(규모는 작다) |
| GitHub `PiyushY111/StackPilot` (npm `stackpilot-tui`) | 터미널용 CPU·메모리·포트 모니터와 프로세스 관리자다. MIT 라이선스 | https://github.com/PiyushY111/StackPilot | 중간. 모니터링이지만 용도가 다르다 |
| GitHub `evil1morty/stackpilot` | Scoop 기반 Windows 개발 서비스 관리 GUI(Tauri 2)다. 별 2개 | https://github.com/evil1morty/stackpilot | 중간 |
| GitHub `jurczykpawel/stackpilot` | VPS 셀프호스팅 배포 툴킷이다. MIT, 별 2개, 2026-12-15에 마지막 push | https://github.com/jurczykpawel/stackpilot | 중간 |
| GitHub `AdityaRoy999/StackPilot` | 설명이 없는 저장소다(별 11개, 홈페이지 stackpilot-nine.vercel.app). 내용은 확인하지 않았다 | https://github.com/AdityaRoy999/StackPilot | 확인 못 함 |
| PyPI `stackpilot` | 로컬 마이크로서비스 오케스트레이터(헬스체크 포함)다 | https://pypi.org/project/stackpilot/ | 중간 |
| **상표: 호주 "StackPilot"** | 번호 2602437, **등록 상태**, Class 42(소프트웨어 컨설팅·개발 서비스 등)다. 2025-11-11 출원, 2026-06-19 등재. 공개 기록에 소유자로 개인 이름이 나와 있다. 위의 어느 제품과 관련된 것인지는 확인하지 못했다 | https://search.ipaustralia.gov.au/trademarks/search/view/2602437/details | **높음.** 소프트웨어 서비스 분류다. 호주에서만 효력이 있지만 같은 이름의 권리가 존재한다는 신호다 |
| 상표: 미국 "STACKCOPILOT" (참고) | 출원번호 98243049, Class 9(교육·지원 소프트웨어), 2023-10 출원(웹 검색 결과 기준). 같은 이름은 아니다 | https://trademarks.justia.com/982/43/stackcopilot-98243049.html | 낮음~중간. 이름이 비슷한 정도다 |

## 3. 대안 이름 후보

방향은 이렇게 잡았다. 한국 초보 개발자가 읽고 발음하기 쉽고, "내 서비스를 살펴본다"는 뜻이 드러나고, 짧아야 한다. 결과는 아래 기호로 적었다. ✅는 비어 있음(404)이고, ❌는 사용 중이거나 등록되어 있음(200 또는 계정 있음)이다.

| 후보 | 뜻·느낌 | GitHub 계정/조직 | npm | crates.io | .com | .dev | 비고 |
|---|---|---|---|---|---|---|---|
| **Salpim** (살핌) | "살피다"에서 왔다. 내 서비스를 대신 살펴준다는 뜻이다 | ✅ | ✅ | ✅ | ❌ | ✅ | GitHub에 이름이 같은 개인 저장소가 25개 있다(별 0). "서울 살피미"(서울시 안부 확인 앱, 다른 분야)가 있다 |
| **Stacknuri** (스택누리) | 스택 + 누리(세상). 내 스택 전체를 한눈에 본다는 뜻이다 | ✅ | ✅ | ✅ | ✅ | ✅ | GitHub 저장소 검색 결과 0건, 웹 검색 결과 없음 |
| **Stackmoa** (스택모아) | 스택 + 모아. 흩어진 서비스를 모아서 본다는 뜻이다 | - | - | - | - | - | GitHub 저장소 검색 결과 0건, 웹 검색 결과 없음. 결정된 이름과 비슷해 이름 자원 결과는 적지 않는다(6.2) |
| **Flowbom** (플로봄) | 흐름(flow)을 본다. "봄"이라는 단어의 친근한 느낌이 있다 | ✅ | ✅ | ✅ | ✅ | ✅ | GitHub 저장소 검색 결과 0건, 웹 검색 결과 없음 |
| **Stackdori** (스택도리) | 친근한 캐릭터형 이름이다(토스처럼 가벼운 톤) | ✅ | ✅ | ✅ | ✅ | ✅ | GitHub 저장소 검색 결과 0건, 웹 검색 결과 없음 |
| **Ondostack** (온도스택) | 서비스의 "온도", 곧 건강 상태를 본다는 뜻이다 | ✅ | ✅ | ✅ | ✅ | ✅ | GitHub 저장소 1건(개인 github.io, 무관해 보임) |
| **Flowsalpim** (플로살핌) | 흐름 + 살핌 | ✅ | ✅ | ✅ | ✅ | ✅ | 길고 발음하기가 조금 어렵다 |
| Peekstack | 스택을 슬쩍 들여다본다는 뜻이다 | ✅ | ✅ | ✅ | ❌ | ✅ | GitHub에 같은 이름의 저장소가 4개 있다(별 2~3, Neovim 플러그인 등) |

참고로 처음 점검했으나 탈락한 후보와 이유는 다음과 같다(같은 방법으로 조회했다).

- stacklens: GitHub 계정, npm, .com, .dev 모두 사용 중
- pulsemap, flowpeek: GitHub 조직과 .com이 사용 중
- nunchi(눈치): GitHub 계정, .com, .dev 사용 중
- jikimi(지킴이), durumi(두루미), nunbit(눈빛), lumaflow: GitHub 계정과 .com 사용 중
- dalbit(달빛): GitHub 계정, crates.io, .com, .dev 사용 중
- stackglance, stackbeam, stackpeek, flowdeck: npm 또는 .com 사용 중
- stackbom: 자원은 모두 비어 있지만, "SBOM(소프트웨어 자재 명세서)"과 헷갈리기 쉬워 제외

조회 명령은 이렇다. `gh api users/<name>`, `https://registry.npmjs.org/<name>`, `https://crates.io/api/v1/crates/<name>`(User-Agent "name-check-script"), `https://rdap.verisign.com/com/v1/domain/<name>.com`, `https://pubapi.registry.google/rdap/domain/<name>.dev`. 모두 2026-12-21에 조회했다.

주의할 점이 있다. 위 표는 **이름 자원이 비어 있는지**만 보여준다. 대안 후보의 **상표 등록 여부는 어느 나라에서도 검색하지 못했다.** .com·.dev가 비어 있다는 결과도 조회 시점 기준이라서 언제든 바뀔 수 있다.

## 4. 확인하지 못한 것

- **미국 USPTO 상표 DB를 직접 검색하지 못했다.** 공개 검색 화면(tmsearch.uspto.gov)은 자바스크립트 기반이고, 내부 검색 API는 405를 돌려줬다. 웹 검색(Justia 색인 등)에서는 "STACKPILOT"과 똑같은 미국 출원을 찾지 못했다. 하지만 색인이 모든 기록을 담고 있지는 않으므로 "미국에 상표가 없다"고 결론 내릴 수 없다.
- **EUIPO(TMview)와 한국 KIPRIS를 검색하지 못했다.** 사이트에는 접속됐지만(HTTP 200) 검색은 양식 제출 방식이라 이번 조사 범위(양식 제출 금지)에서 하지 않았다. 결과는 알 수 없다.
  - 2026-12-22 덧붙임: TMview는 검색 결과 주소를 직접 여는 방식으로 조회할 수 있었다(6.4). 이 방식으로 "stackpilot"을 검색하자 결과는 2장의 호주 상표 2602437 1건뿐이었다. 따라서 TMview에 자료를 내는 관청(미국, EU, 한국, 일본 등)에는 "stackpilot"이 들어간 다른 상표가 없었다. KIPRIS는 이번에도 직접 검색하지 않았다.
- **Justia 상표 검색 페이지와 G2 제품 페이지에서는 403이 나왔다.** 내용은 웹 검색 요약으로만 봤다.
- **stackpilot.dev에 어떤 사이트가 있는지 확인하지 못했다.** 등록 사실만 확인했다.
- **stackpilot.com의 실제 소유자를 확인하지 못했다.** stackpilot-8eq.pages.dev가 이 도메인의 이메일을 쓰지만, 같은 주체인지는 알 수 없다.
- **같은 이름을 쓰는 여러 회사가 서로 같은 주체인지 확인하지 못했다.** 호주 상표 소유자, StackPilot App, AI 온콜 StackPilot이 서로 관계가 있는지 모른다.
- **각 제품이 실제로 얼마나 운영되고 있는지(사용자 수, 매출, 투자) 확인하지 못했다.** 사이트에 나온 고객 로고나 수치는 자체 주장이다.
- **macOS App Store와 Microsoft Store에서 같은 이름의 앱이 있는지 확인하지 못했다.**
- **대안 후보의 상표, 앱스토어, 웹상 동명 제품은 간단한 웹 검색만 했다.** 정식 조사는 하지 않았다.
- 이 문서는 법률 자문이 아니다. 상표 위험을 최종 판단하려면 변리사 상담이나 공식 DB 검색이 필요하다.

## 5. 사용자가 결정할 것

1·2번은 2026-12-22에 결정됐다. 이름은 후보 밖의 새 이름 **StackMooa**로 바꾸고, 같은 방식의 점검 결과는 [6장](#6-결정된-이름-stackmooa)에 있다. 3·4번에서 남은 일은 [6.6](#66-사용자가-할-일추천)에 정리했다.

1. **(결정됨: StackMooa로 바꾼다)** **이름을 바꿀지 결정한다.** 같은 분야, 같은 형태(개발자용 데스크톱 앱)의 "StackPilot App"이 있고 호주 상표도 등록되어 있으므로 바꾸는 쪽을 권한다. 그래도 유지한다면 npm(`stack-pilot`)과 crates.io만 확보할 수 있고, 도메인과 GitHub 계정은 다른 형태(예: `stackpilot-app`이나 하위 경로)를 써야 한다.
2. **(결정됨: 새 후보 StackMooa를 냈고 6장에서 점검했다)** **바꾼다면 위 후보 중에서 1~2개를 고른다.** 또는 새 후보를 내면 같은 방식으로 다시 점검한다.
3. **고른 이름의 상표를 사용자가 직접 확인한다.** KIPRIS(한국), USPTO(미국), EUIPO(TMview) 공식 검색 페이지에서 해야 하며, 이번 조사에서는 하지 못했다.
4. **이름 자원을 확보할지, 언제 할지 정한다.** GitHub 조직, npm 이름, crates.io 이름, 도메인 등록은 사용자가 직접 해야 한다. 이번 조사에서는 아무것도 등록하지 않았다.
5. **한국어 이름(예: 살핌)과 영문 이름(예: Stacknuri)을 함께 쓸지, 하나만 쓸지 정한다.**

## 6. 결정된 이름: StackMooa

- 결정: 2026-12-22에 사용자가 이름을 **StackMooa**로 정했다. 3장 후보에는 없던 이름이다. 3장의 Stackmoa(스택모아)와는 철자가 한 글자 다르다.
- 표기: 화면과 문장에서는 `StackMooa`, 식별자(패키지, 파일, 명령, Homebrew tap, 키 파일 이름)에서는 `stackmooa`를 쓴다.
- 조사일: 2026-12-22
- 대상: `stackmooa`, `stack-mooa`, 그리고 헷갈리기 쉬운 `stackmoa`, `stack-moa`. 한글 표기 "스택무아", "스택모아"도 웹과 상표에서 찾아봤다.
- 방법: 1장과 같은 방법으로 읽기 전용 조회만 했다. 모든 요청은 인증 정보 없이 User-Agent `name-availability-check/1.0`으로 보냈다. 상표와 Microsoft Store는 내장 브라우저로 검색 결과 주소를 직접 열어서 봤다. 로그인, 계정 생성, 이름 선점, 도메인 구입, 양식 제출은 하지 않았다.

### 6.1 판단

**StackMooa는 써도 된다고 판단한다. 다만 상표를 출원하려면 그 전에 변리사 확인을 받는 것이 좋다.**

- StackMooa, StackMoa, Stack Mooa, 스택무아, 스택모아처럼 같거나 거의 같은 이름의 제품, 저장소, 패키지, 앱, 상표를 하나도 찾지 못했다(6.2~6.4).
- 이름 자원은 네 철자로 GitHub, npm, crates.io, PyPI, Homebrew, 도메인 7개 TLD(.com, .net, .dev, .app, .io, .kr, .ai)를 조회했다. 이름을 바꿔야 할 충돌은 찾지 못했다(6.2).
- 남는 위험은 "MOOA"라는 단어만 쓰는 상표들이다(6.4). 소프트웨어와 가장 가까운 것은 일본 モビルス(Mobilus)의 "MooA" 상표다. 이 상표는 38·42류(통신, 소프트웨어 서비스)로 등록되어 있고, 콜센터 상담원을 돕는 생성 AI 서비스의 이름이다.
- 이 "MooA"는 심각한 충돌로 보지 않았다. 쓰임새(기업 콜센터 상담 지원)가 우리 제품(개발자용 서비스 모니터링 데스크톱 앱)과 다르고, 이름 전체(StackMooa와 MooA)도 다르다.
- 다만 "Stack"은 소프트웨어에서 흔히 쓰는 말이라서, 상표 심사에서는 "Mooa" 부분을 중심으로 비교할 수 있다. 일본에서 출원하거나 9·42류로 출원한다면 이 상표들과 비슷한지 먼저 전문가에게 확인받는다.

### 6.2 이름 자원 (확인함)

이름 자원별 조회 결과는 이 문서에 적지 않는다. 조회한 곳은 다음과 같다.

| 확인 대상 | 근거(URL 또는 명령) |
|---|---|
| GitHub 계정·조직 | `https://api.github.com/users/<name>` |
| GitHub 저장소 이름 검색 | `https://api.github.com/search/repositories?q=<name> in:name` |
| GitHub 계정·조직 검색 | `https://api.github.com/search/users?q=<name>` |
| npm | `https://registry.npmjs.org/<name>` |
| crates.io | `https://crates.io/api/v1/crates/<name>` (crates.io는 `-`와 `_`를 같은 이름으로 본다) |
| PyPI | `https://pypi.org/pypi/<name>/json` |
| Homebrew formula·cask | `https://formulae.brew.sh/api/formula/<name>.json`, `.../api/cask/<name>.json` |
| 도메인 7개 TLD | 각 레지스트리의 RDAP. .io는 `whois.nic.io` 43번 포트도 함께 봤다 |
| winget | `https://api.github.com/repos/microsoft/winget-pkgs/git/trees/master:manifests/s` (게시자 폴더 이름) |

- 같거나 비슷한 이름으로 우리 분야의 도구를 내는 저장소, 패키지, 게시자는 찾지 못했다. `stack-moa` 저장소 검색에는 "stack"과 "moa"가 따로 들어간 무관한 저장소만 나왔다.
- 도메인 서버는 IANA RDAP 목록(`https://data.iana.org/rdap/dns.json`)에서 찾았다.

### 6.3 같은 분야의 제품과 비슷한 이름 (확인함)

| 확인 대상 | 결과 | 근거 |
|---|---|---|
| 웹 검색 "StackMooa", "Stack Mooa", "stack-mooa" | 같은 이름의 제품이나 회사가 없다 | 웹 검색 |
| 웹 검색 "StackMoa", "Stack Moa"(개발자 도구, 모니터링) | 같은 이름의 제품이 없다. 비슷한 분야의 비슷한 이름으로는 Stack Moxie(마케팅·영업 자동화 모니터링)와 Stackify(APM)가 있다. 철자와 발음이 달라 헷갈릴 가능성은 낮다고 봤다 | 웹 검색 |
| 웹 검색 "스택무아", "스택모아" | 같은 이름의 제품이 없다. 외주 중개 사이트의 글만 나왔다 | 웹 검색 |
| Apple App Store(macOS, iOS) "stackmooa", "stack mooa", "stackmoa" | 같은 이름의 앱이 없다. "Stack"이 들어간 무관한 게임만 나왔다 | `https://itunes.apple.com/search?term=<검색어>&entity=macSoftware` (iOS는 `entity=software`) |
| Microsoft Store "stackmooa", "stackmoa" | 같은 이름의 앱이 없다. Trello, StarDesk, 곰믹스 같은 무관한 앱만 나왔다(화면으로 확인) | `https://apps.microsoft.com/search?query=<검색어>` |
| npm 검색 "mooa" | `mooa`(Angular 마이크로 프런트엔드 프레임워크, 2022-06 마지막 수정), `rc-mooa`(그 포크), `yandex-mooa`(이름 점유용 패키지). 모니터링 도구는 없다 | `https://registry.npmjs.org/-/v1/search?text=mooa` |
| crates.io 검색 "mooa" | `smooai-*`처럼 글자만 겹치는 이름뿐이다 | `https://crates.io/api/v1/crates?q=mooa` |
| GitHub 저장소 이름 "mooa" | 299개. 큰 것은 `phodal/mooa`(위 npm 프레임워크, 별 839개, 2020-05 마지막 push)와 MooaToon(언리얼 엔진 5용 툰 렌더링, 별 773개)이다. 개발자용 모니터링 도구는 없었다 | `https://api.github.com/search/repositories?q=mooa in:name` |

### 6.4 상표 (TMview로 확인함)

- 도구: EUIPO가 운영하는 TMview(`https://www.tmdn.org/tmview/`). 미국 USPTO, EU EUIPO, 한국 특허청, 일본 JPO, 중국 CNIPA, 호주 IP Australia, 영국 UKIPO, WIPO(마드리드 국제등록) 등 여러 관청의 자료를 한곳에서 검색한다.
- 방법: 상표명 "포함" 검색 결과 주소를 직접 열었다. 형식은 `https://www.tmdn.org/tmview/#/tmview/results?page=1&pageSize=30&criteria=C&basicSearch=<검색어>`다. 쿠키 배너에서는 필수 쿠키만 허용했다.
- 방법 검증: 같은 방식으로 "stackpilot"을 검색하자 2장의 호주 상표 2602437 1건이 그대로 나왔다. 그래서 이 방식으로 실제 등록 상표를 찾을 수 있다고 봤다.

| 검색어 | 결과 |
|---|---|
| `stackmooa` | 0건 |
| `stack mooa` | 0건 |
| `stackmoa` | 0건 |
| `stack moa` | 0건 |
| `스택무아` | 0건 |
| `스택모아` | 0건 |
| `mooa` | 354건(모든 분류). 이 중 9류(소프트웨어 등 기기) 또는 42류(소프트웨어 서비스 등)에 걸친 것은 66건이고, 66건은 모두 목록에서 봤다 |
| `무아` | 26,286건. 너무 넓어서 하나씩 보지 않았다 |

"mooa" 66건 가운데 "MOOA"라는 단어를 그대로 쓰는 상표는 다음과 같다.

| 상표 | 관청·번호 | 분류 | 상태 | 권리자 | 판단 |
|---|---|---|---|---|---|
| ＭＯＯＡ | 일본 JPO 2021047575 | 38, 42 | 등록 | モビルス株式会社(Mobilus) | **가장 가깝다.** 콜센터 상담원을 돕는 생성 AI 서비스 "MooA"의 상표다([서비스 소개](https://www.aspicjapan.org/asu/service/37125)). 같은 회사가 "MooA CommNavi", "MooA KnowledgeBase", "MooA Prompt10"도 38·42류로 등록했다. 소프트웨어 서비스라는 점은 같지만 쓰임새와 사용자가 다르다 |
| MOOA(글자 도안) | 미국 USPTO 99065638(등록번호 8002890, 2025-10-28 등록) | 9 | 등록 | Zhejiang Suwang E-commerce Co., Ltd | 상세 화면에 나온 지정상품은 "Scales"(저울)뿐이다. 9류지만 소프트웨어는 아니다 |
| MOOA(도안) | 미국 USPTO 99065647 | 9 | 등록 | 같은 회사 | 지정상품은 확인하지 않았다 |
| MOOA | 중국 CNIPA 54478306 | 9 | 등록 | 浙江速网电子商务有限公司(위 회사의 중국어 이름으로 보인다) | 지정상품은 확인하지 않았다. 같은 회사가 다른 분류에도 MOOA를 여럿 등록했다 |
| Mooa | 스페인 OEPM N0413780 | 9, 41 | 등록 | 개인 | 지정상품은 확인하지 않았다 |
| MOOA | 브라질 INPI 911512365 | 42 | 종료 | 회사 | 효력이 끝났다 |
| MOOA DESIGN | 한국 특허청 4020210102547 | 42 | 종료 | 회사 | 효력이 끝났다 |

- 나머지는 철자가 다른 단어다. MOOAR(여러 나라에 9·35·36·42류 등록), mooas(9·14·35류 등), memooa(9·16·35·40·42류), KumooAI(9류), RMOOA, MOOAMI, mooaii 등이 있다. StackMooa와 직접 부딪히는 이름으로는 보지 않았다.
- 개인 권리자의 이름은 이 문서에 적지 않았다.

### 6.5 확인하지 못한 것

- **한국 KIPRIS, 미국 USPTO, 일본 J-PlatPat, WIPO Global Brand Database를 직접 검색하지 않았다.** TMview에 들어 있는 각 관청의 자료로 대신했다. TMview 자료는 관청 원본보다 늦게 반영될 수 있고, TMview에 자료를 내지 않는 나라의 상표는 보지 못했다.
- **"MOOA" 상표 대부분의 지정상품을 확인하지 않았다.** 상세 화면은 USPTO 99065638만 봤다. 일본 MooA 상표는 상세 화면이 열리지 않아서, 분류(38·42류)와 상태를 목록에서만 확인했다.
- **"mooa" 검색 354건 중 9·42류가 아닌 288건과, "무아" 검색 결과는 하나씩 보지 않았다.**
- **등록하지 않고 먼저 쓰고 있는 이름(미등록 상표)은 검색으로 찾을 수 없다.** 웹 검색과 앱스토어 검색으로 보완했지만 빠짐없이 찾았다고 할 수는 없다.
- **도메인은 등록 여부만 봤다.** 레지스트리가 따로 묶어 둔 이름인지, 프리미엄 가격인지는 확인하지 않았다.
- 이 절도 법률 자문이 아니다.

### 6.6 사용자가 할 일(추천)

아래는 추천이고, 할지와 언제 할지는 사용자가 정한다.

1. **GitHub 조직을 쓸지 정한다.** 저장소 주소, Homebrew tap, 릴리스 다운로드 주소가 모두 계정 이름에 걸린다. 저장소는 우선 개인 계정의 `LeeDongHyun00/stackmooa`에 둔다(2026-12-24에 정함).
2. **도메인을 쓸지 정한다.** 웹사이트와 업데이트 서버 주소에 쓸 수 있다.
3. **npm과 crates.io 이름은 실제로 올릴 패키지가 생겼을 때 정해도 된다.** 지금 계획(데스크톱 앱)에는 둘 다 꼭 필요하지 않다.
4. **상표를 출원할 계획이 있으면 그 전에 변리사에게 확인받는다.** 특히 일본 JPO 2021047575(MooA, 38·42류)과 미국 USPTO 99065638(MOOA, 9류)이 StackMooa와 비슷하다고 볼 여지가 있는지 묻는다. 한국에 출원한다면 KIPRIS에서 한 번 더 직접 검색한다.
