# 09. 추적표: 수집 → 저장 → 규칙 → 화면

P0 감시 항목 17개와 점검 5개가 설계 안에서 어떻게 이어지는지 보여 준다. 이 표는 이름이 이어져 있는지만 본다. 항목 안의 약속을 낱개로 지키는지는 [registry/promises.json](registry/promises.json)이 규칙과 장면에 잇고, 아직 못 하는 약속은 거기에 "비어 있음"으로 적는다. 표는 사람이 쓰지 않는다. `registry/`, `collectors/`, `rules/`에서 만들어 내고(`node scripts/stage1/validate.ts --write`), 검사할 때마다 지금 자료와 같은지 비교한다. 한 칸이라도 비면 검사가 실패한다.

- **수집**: 어떤 API나 외부 확인으로 값을 얻는가. 주기와 요청 한도는 [01-architecture.md](01-architecture.md) 3장과 4장
- **저장**: [contracts/schema.sql](contracts/schema.sql)의 테이블. 결과(문제)는 모두 `finding`, "확인 불가"는 모두 `coverage`에 남는다
- **규칙**: 규칙 파일의 ID. 읽는 법은 [03-rules.md](03-rules.md)
- **화면**: 결과가 보이는 곳. [07-design.md](07-design.md)

규칙이 여러 신호를 쓰면 관련된 항목 모두에 적는다. 예를 들어 `pc-7.deploy-regression`은 배포(OP-1)와 에러(AP-4, SB-4, SB-6)에 모두 나온다.

## 감시 항목 17개

<!-- items:start -->
| 항목 | 수집(`collectors/`) | 저장(`schema.sql`) | 규칙(`rules/`) | 화면 |
|---|---|---|---|---|
| **IN-1** 사이트 접속 | `probe.site`<br>`probe.control`<br>`vercel.domains` | `metric_point`<br>`fact` | `in-1.site-down`<br>`in-1.health-failing`<br>`in-1.wrong-content`<br>`in-1.slow` | 홈의 흐름도, 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **IN-2** 보안 인증서 | `probe.site` | `metric_point`<br>`fact` | `in-2.cert-expiring`<br>`in-2.cert-problem` | 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **IN-3** 도메인 연결 | `probe.dns`<br>`vercel.domains` | `fact` | `in-3.dns-problem` | 홈의 흐름도, 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **AP-4** 서버 함수 에러 | `vercel.deployment_detail`<br>`vercel.runtime_logs` | `metric_point`<br>`fact`<br>`event`<br>`topology_seen`<br>`topology_read`<br>`node`<br>`edge` | `pc-5.duplicate-requests`<br>`pc-7.deploy-regression`<br>`a-10.errors-up`<br>`a-10.failing-now`<br>`ap-4.timeouts` | 홈의 흐름도, 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **DB-5** DB 에러 | `supabase.logs.db_errors` | `metric_point` | `pc-5.duplicate-requests`<br>`db-5.connections-refused`<br>`db-5.query-timeouts`<br>`db-5.deadlocks`<br>`db-6.read-only` | 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **DB-6** 저장 공간 | `supabase.organization`<br>`supabase.metrics`<br>`supabase.disk`<br>`supabase.readonly` | `metric_point`<br>`fact` | `db-6.read-only`<br>`db-6.disk-filling`<br>`db-6.free-quota` | 홈의 흐름도, 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **DB-7** DB 서버 자원 | `supabase.metrics` | `metric_point` | `db-7.cpu`<br>`db-7.memory`<br>`db-7.io`<br>`db-7.connections` | 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **SB-1** Supabase 상태 | `supabase.projects`<br>`supabase.project`<br>`supabase.health` | `metric_point`<br>`fact`<br>`event`<br>`topology_seen`<br>`topology_read`<br>`node`<br>`edge` | `sb-1.project-stopped`<br>`sb-1.project-unhealthy`<br>`sb-1.service-down` | 홈의 흐름도, 노드를 누르면 열리는 카드, 홈의 문제 카드, 타임라인, 권한 점검 |
| **SB-2** 무료 플랜 정지 예고 | `supabase.organization`<br>`supabase.usage_daily`<br>`supabase.metrics` | `metric_point`<br>`fact`<br>`topology_seen`<br>`topology_read`<br>`node`<br>`edge` | `pc-14.no-backup`<br>`pc-14.backup-late`<br>`pc-15.pause-risk`<br>`db-6.free-quota` | 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **SB-3** 보안 점검 결과 | `supabase.advisors` | `object_set`<br>`inventory_object` | `pc-10.open-data`<br>`sb-3.review`<br>`sb-3.health` | 홈의 흐름도, 의도를 묻는 카드, 홈의 문제 카드, 권한 점검 |
| **SB-4** Data API 요청 | `supabase.logs.edge`<br>`supabase.logs.repeats`<br>`supabase.usage_recent` | `metric_point`<br>`topology_seen`<br>`topology_read`<br>`node`<br>`edge` | `pc-5.duplicate-requests`<br>`pc-7.deploy-regression`<br>`sb-5.rate-limited`<br>`a-10.errors-up`<br>`a-10.failing-now`<br>`sb-4.slow`<br>`sb-4.traffic-up`<br>`sb-4.traffic-down` | 홈의 흐름도, 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **SB-5** 로그인 요청 | `supabase.logs.edge`<br>`supabase.logs.auth` | `metric_point`<br>`topology_seen`<br>`topology_read`<br>`node`<br>`edge` | `sb-5.login-failures`<br>`sb-5.rate-limited`<br>`sb-5.refresh-storm`<br>`a-10.errors-up`<br>`a-10.failing-now`<br>`sb-4.traffic-up` | 홈의 흐름도, 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **SB-6** Edge Functions | `supabase.logs.functions`<br>`supabase.functions`<br>`supabase.function_stats` | `metric_point`<br>`fact`<br>`event`<br>`topology_seen`<br>`topology_read`<br>`node`<br>`edge` | `pc-7.deploy-regression`<br>`sb-6.boot-errors`<br>`a-10.errors-up`<br>`a-10.failing-now`<br>`sb-4.slow`<br>`sb-4.traffic-up` | 홈의 흐름도, 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
| **SB-7** Supabase 장애 소식 | `status.supabase`<br>`status.supabase_components` | `event` | `sb-7.provider-incident` | 홈의 문제 카드, 타임라인, 권한 점검 |
| **SE-5** 밖에서 보이는 파일 | `probe.exposed_files` | `object_set`<br>`inventory_object` | `se-5.exposed-file` | 홈의 흐름도, 홈의 문제 카드, 권한 점검 |
| **OP-1** 배포 기록 | `supabase.functions`<br>`vercel.projects`<br>`vercel.project`<br>`vercel.deployments` | `fact`<br>`event`<br>`topology_seen`<br>`topology_read`<br>`node`<br>`edge` | `pc-7.deploy-regression`<br>`op-1.deploy-failed` | 타임라인, 홈의 문제 카드, 권한 점검 |
| **OP-4** 백업 | `supabase.organization`<br>`supabase.backups` | `metric_point`<br>`fact` | `pc-14.backup-late`<br>`pc-14.backup-failed` | 노드를 누르면 열리는 카드, 홈의 문제 카드, 권한 점검 |
<!-- items:end -->

## 점검 5개

<!-- checks:start -->
| 항목 | 수집(`collectors/`) | 저장(`schema.sql`) | 규칙(`rules/`) | 화면 |
|---|---|---|---|---|
| **PC-5** 중복 요청 의심 | `supabase.logs.db_errors`<br>`supabase.logs.repeats`<br>`vercel.runtime_logs` | `metric_point`<br>`event`<br>`finding` | `pc-5.duplicate-requests` | 홈의 흐름도, 홈의 문제 카드, 타임라인 |
| **PC-7** 배포 뒤 에러 | `supabase.logs.edge`<br>`supabase.usage_recent`<br>`supabase.functions`<br>`supabase.function_stats`<br>`vercel.project`<br>`vercel.runtime_logs` | `metric_point`<br>`fact`<br>`event`<br>`finding` | `pc-7.deploy-regression` | 홈의 흐름도, 홈의 문제 카드, 타임라인 |
| **PC-10** 데이터 공개 여부 | `supabase.advisors` | `object_set`<br>`inventory_object`<br>`finding` | `pc-10.open-data` | 홈의 흐름도, 의도를 묻는 카드, 홈의 문제 카드 |
| **PC-14** 백업 점검 | `supabase.organization`<br>`supabase.backups` | `metric_point`<br>`fact`<br>`finding` | `pc-14.no-backup`<br>`pc-14.backup-late`<br>`pc-14.backup-failed` | 홈의 문제 카드, 노드를 누르면 열리는 카드 |
| **PC-15** 일시정지 예고 | `supabase.organization`<br>`supabase.usage_daily`<br>`supabase.metrics` | `metric_point`<br>`fact`<br>`finding` | `pc-15.pause-risk` | 홈의 문제 카드, 노드를 누르면 열리는 카드 |
<!-- checks:end -->

## 항목에 딸리지 않은 것

| 기능 | 수집 | 규칙 | 화면 |
|---|---|---|---|
| A-6 데이터가 안 들어옴 | 모든 수집의 `coverage` 결과 | `a-6.reconnect`, `a-6.no-data`, `a-6.permission-lost`, `a-6.token-expiring` | 흐름도, 문제 카드, 권한 점검 |
| A-11 내 쪽 문제와 서비스 장애 구분 | `probe.control`, `status.vercel`, `status.supabase` | `in-1.site-down`의 `online` 조건, `a-11.vercel-incident`, `sb-7.provider-incident` | 문제 카드 |
| A-10 평소 대비 판단 | 30분 요약값(`metric_point`, `usual`) | `usual`을 쓰는 규칙(`traffic.json`, `in-1.slow`, `sb-5.refresh-storm`) | 문제 카드의 비교값, "평소를 배우는 중" |
| D-4, D-7 꺼져 있던 시간 | `monitor_run`, 소급 수집 | 없음(이벤트 `monitor.gap`). 켠 뒤 규칙을 지난 기록에 다시 돌린다 | 홈의 감시 상태, 타임라인 |
