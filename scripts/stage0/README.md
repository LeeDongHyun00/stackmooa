# 0단계 API 실측 스크립트

PRD 10장 0단계의 "API 실측"을 하는 스크립트다. 결과 해석은 [docs/stage0/03-api-findings.md](../../docs/stage0/03-api-findings.md)에 적는다.

## 지키는 것

- **읽기 전용 GET만** 보낸다. `POST /database/query/read-only`, Vercel `POST /v1/observability/events`처럼 POST인 조회는 부르지 않는다(필요하면 따로 확인을 받는다).
- **토큰 값은 화면에 출력하지 않고, 파일에 쓰지 않는다.** 스크립트는 저장소 맨 위의 `.env.local`(커밋 안 됨)이나 환경 변수에서 읽는다.
- Supabase `service_role`·secret 키는 쓰지 않는다. 그 키가 필요한 `<ref>.supabase.co/customer/v1/privileged/metrics`는 부르지 않는다.
- 가리지 않은 응답은 **디스크에 쓰지 않는다.** 메모리에서만 쓰고, 프로젝트 ref·이름·이메일·IP·토큰·팀 ID·도메인·Git 정보를 가린 샘플만 `docs/stage0/samples/`에 쓴다. 쓰고 나서 등록된 값이 남았는지 다시 검사한다.
- 로그는 원문 대신 **집계와 필드 이름**만 가져온다. 빌드 로그와 런타임 로그는 본문 없이 필드 형식만 저장한다.

## 준비 (사용자가 직접)

Node 22.18 이상이 필요하다(이 PC는 24.17). 설치할 패키지는 없다.

1. 설정 파일 만들기

   ```powershell
   Copy-Item scripts\stage0\.env.example .env.local
   ```

2. **Supabase 토큰**: 대시보드 > Account > Access Tokens에서 새 토큰을 만든다. 범위 지정(fine-grained) 토큰이어야 한다(`sbp_fc`로 시작). 만료는 짧게(기본 7일이면 충분). 권한은 모두 **Read only**:
   - Projects(계정 전체), Organizations, Organization settings
   - Project settings, Logs, Usage analytics, Advisors, Backups, Edge Functions, Disk config, Read-only mode

   Database 권한은 주지 않는다(이번 실측은 SQL을 실행하지 않는다).

3. **Vercel 토큰**: Account Settings > Tokens에서 만든다. Vercel 토큰에는 **읽기 전용 범위가 없다**(Full Account / Team / Project 모두 읽기·쓰기). 그래서:
   - 고를 수 있으면 **Project 범위**(가장 좁다)로 만들고 `.env.local`의 `VERCEL_PROJECT`에 프로젝트 이름을 적는다. 안 되면 Hobby 팀 범위로 만든다.
   - 만료는 가장 짧게(1일 등), 실측이 끝나면 지운다.
   - 이 스크립트는 GET만 보내지만, 토큰 자체는 쓰기도 가능하다는 점을 알고 만든다.

4. `.env.local`을 메모장 등으로 열어 값을 채운다. **토큰을 채팅에 붙여 넣지 않는다.**

## 실행

```powershell
node scripts/stage0/probe-external.ts
```

```powershell
node scripts/stage0/probe-supabase.ts
```

```powershell
node scripts/stage0/probe-vercel.ts
```

- 각 스크립트는 1.5초 간격으로 천천히 호출한다. Supabase는 25번, Vercel은 9번 부르고 1~2분 걸린다.
- Supabase 로그 조회는 24시간 범위로 8번 안팎이다. Supabase 문서는 로그 조회량(스캔량)에 앞으로 쿼터를 둔다고 밝혔다(아직 강제 전). 이 정도 횟수는 무료 허용량(월 100GB)에 비해 아주 작을 것으로 보지만, 반복 실행은 피한다.
- Vercel 런타임 로그를 받는 동안 `VERCEL_LOG_TRIGGER_URL`에 GET을 한 번 보낸다. 비어 있으면 `SITE_URL`에 보내고, 둘 다 없으면 보내지 않는다.
- 끝나면 화면에 `OK`/`FAIL`/`SKIP` 표와 "샘플 점검" 결과가 나온다. `[경고] 가리지 못한 값`이 나오면 **그 샘플을 남에게 보내지 말고** 알려 준다. 샘플은 커밋하지 않는다(`.gitignore`로 막혀 있다).

## 결과물

- `docs/stage0/samples/external/`, `supabase/`, `vercel/`: 가린 응답 샘플. 1단계 이후 데모 데이터와 테스트 자료로 다시 쓴다.
- 각 폴더의 `_summary.json`: 호출별 상태 코드, 걸린 시간, 요청 한도 헤더, 실패 이유.
- 샘플 파일은 배열을 20개까지만 남기고 나머지는 `<N개 생략>`으로 줄인다. 그래서 개수·필드 구성이 필요한 응답은 자르기 전 전체 응답에서 계산해 따로 남긴다(`external/sb-7-status-derived.json`, `supabase/db-7-metrics-families.json`, `vercel/op-1-deployments-summary.json`, `vercel/ap-4-runtime-logs-summary.json`).
- 샘플은 커밋하지 않고 내 PC에만 둔다. 테이블·함수·제약·브랜치 이름, 배포 훅, 환경 변수 목록은 자동으로 가리지만, 요청 수와 점검 개수 같은 운영 정보는 남는다. API 응답에 새 필드가 생기면 가리지 못할 수 있다.

## 자체 시험

진짜 계정 없이 내 PC에 띄운 가짜 API로 두 스크립트를 돌려, 끝까지 실행되는지와 가짜 토큰·개인정보가 출력과 샘플에 남지 않는지 확인한다. 외부로 요청을 보내지 않는다.

```powershell
node scripts/stage0/selftest.ts
```

`STAGE0_SUPABASE_API_BASE`, `STAGE0_VERCEL_API_BASE`, `STAGE0_SAMPLE_DIR`, `STAGE0_RUNTIME_LOG_MS`는 자체 시험 전용이다. API 주소 바꾸기는 내 PC 주소(127.0.0.1, localhost)만 받는다.
