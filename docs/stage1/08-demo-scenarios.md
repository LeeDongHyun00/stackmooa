# 08. 데모 시나리오 데이터

가상의 서비스 "데모 가게"(Vercel → Supabase)의 자료 7개다. [demo/](demo)의 JSON은 [contracts/demo.ts](contracts/demo.ts) 형식이고, 안의 자료는 실제 수집기가 내보내는 `IngestItem`과 같은 타입이다. 실제 계정에서 가져온 값은 없다.

| 파일 | 보여 주는 것 | 길이 | 끝의 화면 |
|---|---|---|---|
| [normal.json](demo/normal.json) | 정상 흐름. 배포를 해도 조용하다 | 24초 | 괜찮아요 |
| [deploy-regression.json](demo/deploy-regression.json) | **PC-7** 배포 뒤 함수 에러 → 되돌린 뒤 정상화 | 36초 | 위험 → 괜찮아요 |
| [duplicate-requests.json](demo/duplicate-requests.json) | **PC-5** 시간 초과 → 다시 누름 → DB가 중복을 막음 | 34초 | 주의(의심) |
| [open-table.json](demo/open-table.json) | **PC-10** 행 보안이 꺼진 테이블 2개와 "의도한 건가요?" | 28초 | 위험 |
| [pause-risk.json](demo/pause-risk.json) | **PC-15** 요청이 거의 없는 무료 프로젝트 | 20초 | 괜찮아요 + 챙길 일 2개 |
| [traffic-surge.json](demo/traffic-surge.json) | 요청 급증. 에러는 늘지 않는다 | 32초 | 달라짐 → 주의 |
| [recording.json](demo/recording.json) | 녹화용 10초, 1280×800(DM-3) | 10초 | 위험 |

DM-2가 말한 시나리오가 모두 있다. "AI에게 물어보기" 미리보기는 마지막 문제의 근거로 화면이 만들므로 파일에 따로 넣지 않았다.

## 1. 파일의 짜임

```
steps[]: atMs(재생 시각), asOf(가상 시각), caption(자막)
         ingest[]   실제와 같은 형식의 자료
         expected   규칙 엔진이 내야 할 답: 문장, 흐름, 상태, 문제
```

- 재생 시각과 가상 시각은 따로 간다. 36초 동안 45분이 흐른다.
- 첫 단계에는 8일치 1시간 값이 들어 있다. "평소"(A-10)를 계산할 수 있어야 하기 때문이다.
- 문장은 번역 키로만 적혀 있어 한국어와 영어로 모두 재생된다.

## 2. 만드는 법과 검사

```powershell
cd scripts/stage1; node make-demo.ts
```

장면마다 "이런 규칙이 열려야 한다"를 사람이 적고, 자료는 씨앗이 고정된 난수로 만들고, 답은 규칙 엔진이 낸다. 사람이 적은 기대와 엔진의 답이 다르면 파일을 쓰지 않고 멈춘다. 답을 손으로 꾸며 넣지 않으므로, 규칙의 기준값을 바꾸면 데모도 함께 틀어져 바로 드러난다.

`node validate.ts`는 7개 파일의 형식, 등록된 이름, 번역 키, 단계 순서, 녹화 길이를 보고, 자료를 엔진에 다시 넣어 `expected`와 같은지 비교한다.

## 3. 실제와 섞이지 않게(DM-4)

- `IngestBatch.source.kind`가 `demo`인 자료는 메모리에만 둔다. SQLite에 쓰지 않는다.
- 알림 전송과 AI 요청 명령은 데모에서 `not_allowed_in_demo`를 돌려준다. 버튼을 숨기는 것만으로 막지 않는다.
- 화면 위에 늘 "데모 데이터"를 표시한다. 녹화용에도 뺄 수 없다.

## 4. 한계

- 요청 수, 에러 비율, 지연은 그럴듯하게 정한 값이다 [추정]. 실제로 잰 값은 쓰지 않았다. 요청이 적은 서비스의 값으로는 흐름을 보여 주기 어렵다.
- Vercel 로그 줄의 실물을 보지 못해, 데모는 줄이 아니라 줄에서 뽑아낸 분당 수를 담는다.
