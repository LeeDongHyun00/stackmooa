# 1단계 설계 자료를 만들고 검사하는 스크립트

앱 코드가 아니다. `docs/stage1/`의 JSON과 시안이 서로 맞는지 확인하고, 데모 자료와 시안을 만든다. Node 22.18 이상이면 되고 설치할 패키지는 없다. 네트워크도 쓰지 않는다.

```powershell
cd scripts/stage1
```

| 명령 | 하는 일 |
|---|---|
| `node validate.ts` | 형식, 이름, 번역, 요청 한도, 추적표, 테이블, 데모의 정답을 검사한다. `--write`를 붙이면 추적표를 다시 만든다 |
| `node --test selftest.ts` | 일부러 틀린 자료를 넣어 검사가 잡아내는지, 규칙이 제대로 판단하는지 시험한다 |
| `node --test scenes.test.ts scenes-review.test.ts` | 옳은 답을 적은 장면을 돌린다. 규칙마다 하나, 추적표에서 장면으로 볼 수 있는 번호마다 하나 이상이다. 뒤의 파일은 검토하다 찾은 장면이다. 약 20초 |
| `node --test timing-*.test.ts` | 몇 분 안에 알리는지, 거짓 알림이 얼마나 오는지 무작위 요청으로 잰다. 파일 아홉 개가 함께 돌고 몇 분 걸린다 |
| `node --test random-*.test.ts` | 무작위로 만든 상황에서 분마다 약속을 어기는지 본다. 약속은 `lib/random-check.ts`에 있다. 2분쯤 걸린다 |
| `node random.ts <첫 씨앗> <개수> [late]` | 새 씨앗으로 무작위 상황을 돌려 어긴 곳을 보여 준다. `late`는 로그를 늦게 받는 상황이다. `node random.ts steady <첫 씨앗> <칸마다 개수>`는 실패가 이어지는 동안 "지금은 괜찮아요"가 섞이는 몫을 칸마다 잰다 |
| `node mutants.ts` | 엔진을 임시 폴더에 복사해 일부러 틀리게 고치고, 장면이 잡는지 본다. 5분 넘게 걸린다 |
| `node --test map.test.ts` | 흐름도의 곳과 길에 관한 약속(02-data-format.md 6장)을 하나씩 본다 |
| `node --test home-data.test.ts` | 첫 화면의 말과 그 뒤의 자료를 본다. 곳마다의 판단, 문제마다 하나인 숫자, 평온한 1시간, 일부만 읽었을 때 |
| `node make-demo.ts` | `demo/*.json`을 만든다 |
| `node make-fixtures.ts` | `fixtures/map/*.json`을 만든다 |
| `node build-logo.ts` | 로고 SVG(`design/logo/`)와 시안이 쓰는 `design/logo.js`, 앱이 쓰는 `src/design/logo-paths.ts`를 만든다 |
| `node build-design.ts` | `design/*.html`을 만든다. 색의 명암비가 모자라면 멈춘다 |
| `node review-gaps.ts` | [부족한 점](../../docs/stage1/10-backend-review.md)에 적은 장면 16개를 다시 돌려 보여 준다. 파일은 고치지 않는다. 약 10초 걸린다 |

`contracts/*.ts`와 JSON Schema는 Rust 타입(`src-tauri/src/contracts/`)에서 만든다. 저장소 맨 위에서 `npm run contracts`로 다시 만들고, `cargo test`가 파일과 타입이 같은지 비교한다.

- 타입을 고쳤으면: `npm run contracts` → `validate.ts`
- 규칙이나 문구를 고쳤으면: `make-demo.ts` → `make-fixtures.ts` → `build-design.ts` → `validate.ts --write`
- 규칙이나 엔진을 고쳤으면 여기에 더해: `scenes.test.ts`, `scenes-review.test.ts`, `map.test.ts`, `home-data.test.ts`, `timing-*.test.ts`, `random-*.test.ts`, `mutants.ts`
- 로고를 고쳤으면: `build-logo.ts` → `build-design.ts`
- 시안의 모양을 고쳤으면: `design/`의 CSS·JS를 고치고 `build-design.ts`

`lib/engine.ts`와 `lib/home.ts`는 설계가 실제로 돌아가는지 보려고 만든 기준 구현이다. 앱에서는 Rust로 다시 만들고, 같은 데모 파일과 장면으로 답이 같은지 비교한다. 장면을 만드는 도구는 `lib/scenes.ts`, 규칙마다의 장면은 `lib/rule-scenes.ts`에 있다.
