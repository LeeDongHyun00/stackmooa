# 입구·트래픽: 감시 항목 조사

> 조사일 2026-12-21 · 조사 자료(제안)이며 최종 결정은 PRD를 따른다. "(미확인)"은 공식 문서로 확인하지 못한 내용이다.

## 범위
요청이 서비스에 닿기까지(DNS → TLS → CDN·엣지 → 리버스 프록시·LB → 업스트림 연결)를 다룬다. 외부 접속 확인, nginx 로그·stub_status, Vercel·CloudFront·ALB 지표가 대상이다. 방화벽·공격 탐지는 '보안·접근', 앱 내부 오류는 '애플리케이션' 영역에 넘긴다.

## 1. 감시 항목

| 항목 | 잡아내는 실무 문제 | 수집 방법 | 필요 권한·제약 | 기본 판단 기준 | 흐름도 표현 | 난이도 | 제안 |
|---|---|---|---|---|---|---|---|
| 외부 접속 확인 | 다운, 잘못된 배포 | PC에서 HTTP GET, DNS·연결·TLS·TTFB 단계별 시간 | 없음. PC 한 곳, 앱 켜진 동안만 | 2회 연속 실패·비2xx, 응답 시간 평소 p95의 2배 | 사용자→첫 노드 연결선 빨강, ms 표시 | 하 | P0 |
| 본문 키워드 검사 | 200인데 빈·오류 페이지 | 응답 본문 문자열 포함 여부 | 없음 | 2회 연속 불일치 | 노드 주황 배지 | 하 | P0 |
| TLS 인증서 | 자동 갱신 중단, 체인 누락 | 핸드셰이크로 notAfter·발급자·SAN·체인 검증 | 없음 | 14일 전 경고, 3일 전 위험, 체인 실패 즉시 | 자물쇠 색·남은 일수 | 하 | P0 |
| DNS 해석 | 레코드 오설정, NS 장애 | 시스템·공개 리졸버(1.1.1.1 등)로 A/AAAA/CNAME 비교 | 없음 | 해석 실패, 기대 IP와 다름 | DNS 노드 빨강, 이전→현재 IP | 하 | P0 |
| 요청량(RPS) | 급증·급감, 장애로 0 | access.log 증분 읽기(SSH `tail -c +N`) 또는 stub_status requests 차분 | 로그 읽기(adm 그룹 또는 특정 명령 sudo) | 같은 요일·시간대 기준선의 3배 이상·1/3 이하 | 연결선 굵기·점 속도 | 중 | P0 |
| 상태 코드 분포 | 배포 후 오류, 404 폭증 | access.log $status 집계 | 위와 동일 | 5xx 1% 초과 5분 지속, 4xx 기준선 2배 | 빨간 점=5xx, 노란 점=4xx | 중 | P0 |
| 업스트림 502·504 | 앱 다운·타임아웃 | $upstream_status, error.log `connect() failed`·`upstream timed out` | error.log 읽기 | 분당 5건 또는 1% 초과 | nginx→앱 연결선만 빨강 | 중 | P0 |
| 지연 | 느린 API, 업로드 지연과 서버 지연 구분 | log_format에 $request_time $upstream_response_time $upstream_connect_time 추가 안내 후 파싱 | nginx 설정 1회 변경(사용자) | p95 기준선 2배 또는 1초 초과 5분 | 구간별 ms, 느린 구간 주황 | 중 | P0 |
| nginx 연결(stub_status) | worker_connections 고갈 | SSH로 `curl -s 127.0.0.1/nginx_status` | 로컬 전용 location 추가 안내 | accepts−handled 증가, Active가 한계의 80% | nginx 노드 게이지 | 중 | P0 |
| 상위 경로·IP·UA | 엔드포인트 집중, 단일 IP 폭주 | access.log 집계(쿼리 제거, ID 정규화) | 위와 동일. IP는 로컬만 | 단일 IP 20% 초과, 순위 급변 | 노드 클릭 시 상위 10 | 중 | P0 |
| 봇 비율 | 크롤러·AI 봇 부하·비용 | UA 패턴 분류, 빈 UA 비율 | 위와 동일 | 기준선 2배 또는 50% 초과 | 회색 점=봇 | 중 | P1 |
| 레이트 리밋(429) | 정상 사용자 차단, 남용 | access.log 429, error.log `limiting requests` | 위와 동일 | 429 기준선 3배 | 방패 아이콘·건수 | 하 | P1 |
| 요청·응답 크기 | 413, 대역폭 비용 | $request_length $body_bytes_sent, 413 집계 | 위와 동일 | 413 발생, 전송량 기준선 2배 | 연결선 색 농도 | 하 | P1 |
| 리다이렉트 체인 | 루프, www/apex 불일치 | 리다이렉트 추적(최대 10) | 없음 | 루프, 3단계 이상 | 연결선 꺾임 표시 | 하 | P1 |
| 도메인 만료 | 갱신 누락 | RDAP 조회 expiration 이벤트 | 없음. .kr 등 ccTLD RDAP 지원(미확인) | 30일 전 경고, 7일 전 위험 | DNS 노드 배지 | 중 | P1 |
| Vercel 요청·오류 | 엣지·함수 5xx, 캐시 MISS 급증 | 런타임 로그 실시간 스트림(Hobby에서 연결 확인, 2026-12-22 실측. 과거 로그 공개 API 없음). 5xx는 `responseStatusCode`로 본다. 문서의 스트림 필드에는 캐시 상태가 없어 MISS 비율 수집 방법은 (미확인) | 토큰에 읽기 전용 범위 없음(문서 확인). Hobby 로그 1시간 | 5xx 1% 초과, MISS 비율 급증 | Vercel 노드 빨간 점, HIT 비율 링 | 상 | P1 |
| AWS ALB 지표 | 타깃 비정상, LB 5xx, 연결 거부 | CloudWatch GetMetricData: RequestCount, TargetResponseTime, HTTPCode_ELB_5XX_Count, HTTPCode_Target_5XX_Count, UnHealthyHostCount, RejectedConnectionCount | IAM cloudwatch:GetMetricData. 호출 과금 | UnHealthyHostCount 최소값>0 2회, ELB 5XX>0 | ALB→타깃 선, 비정상 수 | 중 | P1 |
| CloudFront 지표 | 엣지·오리진 5xx | CloudWatch us-east-1: Requests, 4xxErrorRate, 5xxErrorRate | 위 IAM. 캐시 적중률·오리진 지연은 유료 | 5xxErrorRate 1% 초과 | CDN 노드 빨간 점 | 중 | P1 |
| 다지역 외부 확인 | PC 한 곳의 오판 | v0.3 Supabase Edge Functions·pg_net 보조 측정 | 사용자 Supabase 필요 | PC·클라우드 결과 불일치 | 측정 위치 표시 | 중 | P2 |

- 수집 방법: 명령·API·로그 경로(nginx 기본 `/var/log/nginx/`)
- 기본 판단 기준: 임계값 또는 평소 대비 기준
- 흐름도 표현: 구조도 노드·연결선에서의 표시
- 난이도: 하/중/상
- 제안: P0(첫 버전 필수) / P1(다음 버전) / P2(이후) / 제외

## 2. 실무 문제 점검 후보

| 문제 | 감지 근거(데이터 패턴) | 초보자용 한 줄 설명 | AI 추천에 넘길 정보 |
|---|---|---|---|
| 앱 서버 다운·재시작 반복 | 502가 몰렸다 사라짐 반복, `connect() failed (111)` | "nginx가 앱 서버에 연결하지 못해요" | 502 시각 분포, error.log 발췌, upstream 설정 |
| 업스트림 타임아웃 | 504 증가, 응답 시간이 proxy_read_timeout 근처에 몰림 | "앱이 너무 늦게 답해서 nginx가 포기했어요" | 느린 경로 상위 10, p95·p99, timeout 값 |
| 트래픽 급증 | RPS 기준선 3배, IP·UA 집중도 | "평소보다 3배 많아요. 대부분 한 곳에서 왔어요" | 시간대별 RPS, 상위 IP·UA·경로, 봇 비율 |
| 중복 요청(재시도·더블 서밋) | 같은 IP·경로 POST가 1~2초 내 반복, 504 직후 재등장 | "같은 요청이 여러 번 들어와 중복 처리될 수 있어요" | 중복 묶음 예시(IP 마스킹), 간격, 앞선 응답 코드 |
| 연결 한계 도달 | accepts≠handled, `worker_connections are not enough` | "nginx가 받을 수 있는 연결이 꽉 찼어요" | worker 설정, ulimit, Active 추이 |
| 인증서 갱신 실패 | 만료 임박인데 notAfter 변화 없음 | "인증서가 곧 만료돼요. 자동 갱신이 멈췄을 수 있어요" | 만료일, 발급자 |
| 레이트 리밋 오설정 | 429가 다수 IP에 분산, 또는 단일 IP 남용에 429 없음 | "속도 제한이 정상 사용자까지 막고 있어요" | limit_req 설정, 429 IP 분포 |
| 캐시 미적중 급증 | Vercel MISS 비율·오리진 요청 동반 상승 | "캐시가 안 돼서 서버가 매번 일해요" | 경로별 HIT/MISS, Cache-Control, 최근 배포 시각 |

## 3. 평소 대비 감지에 좋은 지표
- 요일·시간대별 RPS(2~4주 같은 시간대 중앙값)
- 5xx 비율(최소 요청 수 조건으로 새벽 오탐 방지)
- 경로별 upstream_response_time p95
- 상위 1개 IP 비중과 봇 비율
- 외부 확인 TTFB(DNS·연결 시간과 분리)

## 4. 앱이 꺼져 있던 동안 소급 수집할 수 있는 데이터
- nginx 로그: 서버에 남은 만큼. logrotate 설정에 따름(보통 일 단위 7~14개, `.gz`는 `zcat`)
- Vercel 런타임 로그: 소급할 수 없음(과거 로그 공개 API 없음). 대시보드 보존은 Hobby 1시간, Pro 1일, Enterprise 3일, Observability Plus 30일
- CloudWatch 지표(ALB·CloudFront): 1분 해상도 15일, 5분 63일, 1시간 455일(미확인)
- 외부 확인·TLS·DNS: 소급 불가

## 5. 구현할 때 주의할 점
- 로그 증분 읽기: inode·크기로 로테이션을 감지하고 오프셋을 저장한다.
- log_format 의존: 기본 combined에는 지연 시간이 없다. 형식을 자동 감지하고, 없으면 한 줄 추가 안내와 함께 지연 항목을 비활성 표시한다.
- 외부 확인 오판: PC 절전·인터넷 끊김을 장애로 보지 않게 공개 사이트를 함께 확인하고, 둘 다 실패면 "내 인터넷 문제"로 분류한다.
- 비용: CloudWatch GetMetricData는 지표 수 과금(단가 미확인)이라 1~5분 간격, 한 호출에 묶는다. CloudFront 추가 지표는 쓰지 않는다.
- Vercel: Drains는 Pro 이상·GB당 과금이라 기본 경로에서 뺀다. 과거 로그를 읽는 공개 API가 없으므로 앱이 켜져 있는 동안 실시간 스트림을 이어 받아 로컬에 쌓는다. 스트림은 약 5분마다 끊기므로 바로 다시 연결하고, 10초 안에 다시 연결하지 못한 구간은 공백으로 표시한다.
- 개인정보: 쿼리 문자열·IP에 토큰·개인정보가 섞인다. 저장 시 쿼리 제거, AI·알림 전송 전 IP 마스킹(/24)과 토큰 패턴 제거를 기본값으로 한다.

## 참고 문서
- https://nginx.org/en/docs/http/ngx_http_stub_status_module.html
- https://nginx.org/en/docs/http/ngx_http_log_module.html
- https://vercel.com/docs/observability
- https://vercel.com/docs/logs/runtime
- https://vercel.com/docs/drains
- https://docs.aws.amazon.com/elasticloadbalancing/latest/application/load-balancer-cloudwatch-metrics.html
- https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/viewing-cloudfront-metrics.html
