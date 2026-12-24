# 보안·접근: 감시 항목 조사

> 조사일 2026-12-21 · 조사 자료(제안)이며 최종 결정은 PRD를 따른다. "(미확인)"은 공식 문서로 확인하지 못한 내용이다.

## 범위
누가 어떤 경로로 서버·서비스에 들어오는지(SSH·웹·DB·클라우드 콘솔)와, 그 접근을 막는 장치(OS 방화벽, 클라우드 방화벽, fail2ban, TLS)가 의도대로 켜져 있는지를 본다.
트래픽 양·상태 코드 통계는 '입구·트래픽' 영역이 맡고, 여기서는 공격 패턴·인증·설정 변화만 다룬다.

## 1. 감시 항목

| 항목 | 잡아내는 실무 문제 | 수집 방법 | 필요 권한·제약 | 기본 판단 기준 | 흐름도 표현 | 난이도 | 제안 |
|---|---|---|---|---|---|---|---|
| SSH 인증 실패·성공 | 무차별 대입, 계정 탈취 후 로그인 | `/var/log/auth.log`(Debian계), `/var/log/secure`(RHEL계), 또는 `journalctl -u ssh --since` 증분 읽기. "Failed password", "Accepted publickey" 파싱 | auth.log는 adm 그룹 읽기(Ubuntu). journal은 systemd-journal·adm 그룹. 수집 계정을 adm에 넣으면 sudo 불필요 | 실패: 평소 시간대 대비 5배 이상. 성공: 처음 보는 IP·국가·시간대 로그인은 즉시 경고 | 서버 노드 옆 자물쇠 아이콘, 실패는 튕겨 나가는 빨간 점, 낯선 성공은 노란 테두리 | 하 | P0 |
| SSH 설정 위험값 | 비밀번호 로그인·root 로그인 허용 | `sshd -T` (유효 설정 출력) 중 passwordauthentication, permitrootlogin | `sshd -T`는 root 필요 → sudoers 1줄 허용. 대안: `/etc/ssh/sshd_config` 읽기(Include 누락 위험) | yes면 점검 항목 '주의' | 서버 노드 자물쇠가 열린 모양 | 하 | P0 |
| 외부에 열린 포트 vs 의도 | DB(5432)·Redis(6379)·관리 포트가 인터넷에 노출 | 내부: `ss -tlnH`(LISTEN 주소). 외부: 앱 PC에서 사용자 지정 포트만 TCP 연결 시도 | `ss -tln`은 일반 사용자 가능, 프로세스 이름(-p)은 root 필요 | 0.0.0.0/::에 바인딩되고 허용 목록에 없는 포트 = 위험. 신규 LISTEN 포트 = 알림 | 서버 노드 테두리에 열린 문 아이콘 개수, 위험 포트는 빨간 문 | 중 | P0 |
| OS 방화벽 상태·규칙 변경 | 방화벽 꺼짐, 배포 중 실수로 규칙 삭제·전체 허용 | `ufw status verbose`, `nft list ruleset`, `iptables-save` 결과의 해시를 이전과 비교 | 모두 root 필요 → sudoers로 이 명령만 허용(아래 5절) | inactive = 위험. 해시 변경 = 정보 알림 + diff 표시 | 서버 앞 방패 아이콘(꺼지면 회색·금 간 방패) | 중 | P0 |
| fail2ban 차단 현황 | 공격량, fail2ban 정지(보호 없음) | `fail2ban-client status`, `status sshd`. 또는 `/var/log/fail2ban.log`의 Ban/Unban | fail2ban-client는 소켓 권한상 root 필요(미확인) → sudoers 허용. 로그 파일은 adm 읽기 가능한 배포판 있음 | 서비스 정지 = 위험. 차단 수 평소 대비 급증 = 정보 | 방패에 막힌 점이 쌓이는 표시, 차단 수 배지 | 하 | P1 |
| 노출되면 안 되는 경로 | `.env`·`.git/config`·백업 파일이 200으로 내려가 비밀 유출 | 앱 PC에서 사용자 도메인에 GET: `/.env`, `/.git/HEAD`, `/.DS_Store`, `/backup.sql`, `/phpinfo.php` 등 소수 목록. 본문 시그니처 확인 | 사용자 본인 도메인만, 하루 1회·소수 요청. 자기 서버 대상이라 문제 없음 | 200이고 본문이 시그니처(`ref: refs/`, `KEY=`)와 맞으면 위험. SPA가 모든 경로에 200을 주는 경우 대비 본문 확인 필수 | 입구 노드에 빨간 느낌표 "비밀 파일이 보여요" | 하 | P0 |
| 웹 공격 패턴 | 스캐닝, 경로 탐색(`../`), SQL 인젝션, 로그인 무차별 대입 | nginx access.log 증분 읽기 후 규칙 매칭: `../`, `%2e%2e`, `union select`, `/wp-admin`, `/.env` 요청, 같은 IP의 `/login` POST 반복 | `/var/log/nginx/*.log`는 adm 그룹 읽기(Ubuntu 기본, 미확인: 배포판별 상이). 로그 내용은 조작 가능 데이터 | 단일 IP 분당 로그인 POST 20회 이상, 404 비율 높은 IP = 스캐너. 대부분 자동 스캐너이므로 '정보', 응답 200인 공격 요청만 '주의' | 입구 노드로 들어오는 빨간 점, 차단(4xx)은 튕김, 통과(200)는 안쪽까지 진행 | 중 | P0 |
| TLS 인증서·설정 품질 | 인증서 만료, 체인 누락, TLS1.0/1.1 허용 | 앱 PC에서 직접 TLS 핸드셰이크(rustls/native-tls)로 만료일·체인·SAN 확인, 프로토콜 버전별 접속 시도 | 권한 불필요. Vercel·Supabase 도메인도 확인 가능 | 만료 14일 이내 주의, 3일 이내 위험. TLS1.1 이하 허용 = 주의 | DNS→입구 연결선에 자물쇠, 만료 임박 시 노란 자물쇠 | 하 | P0 |
| sudo 사용·권한 상승 | 탈취 계정의 sudo 실행, sudo 실패 반복 | auth.log의 `sudo:` 라인(COMMAND=, "incorrect password") | adm 그룹 읽기 | 처음 보는 사용자·명령, 실패 3회 이상 = 주의 | 서버 노드에 왕관 아이콘 깜빡임 | 하 | P1 |
| 새 계정·authorized_keys 변화 | 공격자가 백도어 계정·키 추가 | `getent passwd`(UID≥1000) 해시 비교. 키: `sha256sum /home/*/.ssh/authorized_keys /root/.ssh/authorized_keys` | passwd는 일반 읽기. 타인·root의 authorized_keys는 root 필요 → sha256sum 특정 경로만 sudoers 허용 | 계정·키 해시 변경 = 즉시 경고(본인 작업이면 확인 버튼) | 서버 노드에 열쇠 아이콘 + "새 열쇠가 생겼어요" | 중 | P1 |
| AWS 보안그룹 열린 규칙 | 22·3306·5432가 0.0.0.0/0에 열림 | `ec2:DescribeSecurityGroups` (+ 인스턴스 연결은 DescribeInstances) | IAM 읽기 전용 정책. API 호출 무료 | 0.0.0.0/0 또는 ::/0 인바운드에 22·DB 포트 = 위험, 80·443은 정상 | 클라우드 경계 박스에 열린 문, 위험 규칙은 빨간 문 | 하 | P0 |
| AWS CloudTrail 보안 변경 | IAM 사용자·키 생성, 보안그룹 규칙 추가, 루트 계정 로그인 | `cloudtrail:LookupEvents` (EventName: AuthorizeSecurityGroupIngress, CreateAccessKey, CreateUser, AttachUserPolicy, ConsoleLogin, StopLogging) | 읽기 권한. 최근 90일·리전별·초당 2회·페이지당 50건. 이벤트 기록 기본 제공, 조회 무료(미확인: 요금 문서 재확인) | 루트 로그인·StopLogging·0.0.0.0/0 추가 = 위험. 나머지는 정보 타임라인 | 클라우드 박스 옆 타임라인 점, 위험 변경은 빨간 점 | 중 | P1 |
| Supabase 보안 Advisors(RLS 등) | RLS 미적용 테이블, 노출된 auth.users 등 | Management API `GET /v1/projects/{ref}/advisors/security` | 개인 액세스 토큰(scoped PAT 권장). 분당 120회. 엔드포인트가 실험적이라 변경 가능 | ERROR 등급 = 위험, WARN = 주의. 결과는 그대로 표시만(재판정 안 함) | DB 노드에 방패 + 경고 개수 배지 | 하 | P0 |
| Supabase 네트워크 제한·SSL 강제 | DB 직접 접속이 전 세계에 열림, 비암호화 접속 허용 | Management API: network-restrictions 조회, ssl-enforcement 조회(경로 미확인: 각각 `/v1/projects/{ref}/network-restrictions`, `/ssl-enforcement`로 추정) | PAT. 네트워크 제한은 Postgres·풀러에만 적용, PostgREST·Auth·Storage HTTP API에는 적용 안 됨. 플랜 제한(미확인) | 0.0.0.0/0 허용 + SSL 미강제 = 주의(앱 서버 IP가 고정이면 제한 권장) | DB 노드로 가는 연결선에 자물쇠 유무 | 하 | P1 |
| Supabase 네트워크 밴 | 잘못된 비밀번호 반복으로 차단된 IP(내 앱 서버가 막혀 장애) | `POST /v1/projects/{ref}/network-bans/retrieve` (Beta) | PAT 권한 database_network_bans_read | 내 서버·사무실 IP가 목록에 있으면 위험, 그 외 정보 | 앱 서버→DB 연결선이 끊긴 표시 | 하 | P1 |
| Supabase Auth 설정·로그인 이상 | 이메일 확인 꺼짐, 가입 남용, 로그인 실패 급증 | `GET /v1/projects/{ref}/config/auth`(경로 미확인), Auth 로그는 Logs Explorer(관측 영역과 공유) | PAT. 로그 보존은 플랜별(무료 짧음, 미확인) | 설정 변경 감지 = 정보. 로그인 실패 평소 대비 5배 = 주의 | Auth 노드에 사람 아이콘 + 실패 점 | 중 | P2 |
| Vercel Firewall 설정 | 방화벽 꺼짐, 공격 시 Attack Mode 미사용, 규칙 무단 변경 | `GET /v1/security/firewall/config/active?projectId=` | Vercel 토큰(읽기 전용 범위 없음, 문서 확인). WAF는 전 플랜, Hobby는 커스텀 룰 3개·IP 차단 10개 | firewallEnabled=false = 주의. version 변경 = 정보 | Vercel 노드 앞 방패, 꺼지면 회색 | 하 | P1 |
| Vercel 방화벽 차단 이벤트 | 실제 차단·챌린지된 공격량 | 대시보드 Firewall 트래픽. 이벤트 조회 공개 API(미확인) | 미확인 | — | Vercel 방패에서 튕기는 점 | 상 | 제외 |
| 외부 포트 전체 스캔 | 의도치 않은 포트 노출 전수 확인 | nmap 형태 전체 스캔 | 클라우드 약관·IDS 경보 유발 가능, 시간 오래 걸림 | — | — | 상 | 제외 |

- 수집 방법: 구체적인 명령, API 엔드포인트, SQL, 로그 파일 경로
- 기본 판단 기준: 임계값 또는 평소 대비 기준
- 흐름도 표현: 구조도의 어느 노드·연결에 어떻게 보이는지
- 난이도: 하/중/상
- 제안: P0(첫 버전 필수) / P1(다음 버전) / P2(이후) / 제외(이 제품 방식으로는 어렵거나 가치 대비 비용이 큼)

## 2. 실무 문제 점검 후보

| 문제 | 감지 근거(데이터 패턴) | 초보자용 한 줄 설명 | AI 추천에 넘길 정보 |
|---|---|---|---|
| DB 포트 인터넷 노출 | `ss`에서 5432·3306·6379가 0.0.0.0 바인딩 + 보안그룹·ufw에서 허용 | "데이터베이스 문이 인터넷 전체에 열려 있어요" | 포트, 바인딩 주소, 방화벽·보안그룹 규칙 요약(IP는 마스킹) |
| SSH 비밀번호 로그인 허용 + 무차별 대입 중 | sshd -T passwordauthentication yes + 실패 로그 급증 | "누군가 비밀번호를 계속 맞혀 보는데, 비밀번호 로그인이 켜져 있어요" | sshd 설정값, 시간당 실패 수, 상위 IP 개수(원문 로그 제외) |
| 비밀 파일 노출 | `/.env`·`/.git/HEAD` 200 + 시그니처 일치 | "설정 파일이 누구나 볼 수 있게 열려 있어요" | 경로, 웹 서버 종류, 응답 코드(본문 내용은 넘기지 않음) |
| 방화벽 꺼짐·갑작스런 규칙 변경 | ufw inactive 또는 규칙 해시 변경 | "서버 방화벽이 꺼졌거나 규칙이 바뀌었어요" | 변경 전후 diff(주석 제거), 변경 시각, 같은 시각 sudo 기록 |
| 낯선 곳에서 로그인 성공 | 처음 보는 IP 대역에서 Accepted | "처음 보는 곳에서 서버에 들어왔어요" | 시각, 인증 방식, 계정명, 이후 sudo·키 변경 여부 |
| Supabase RLS 미적용 | Advisors security ERROR | "누구나 이 테이블을 읽고 쓸 수 있어요" | 린트 이름·테이블명·Advisor 설명 문구 |
| 인증서 만료 임박 | 만료일 ≤14일 | "보안 인증서가 곧 끝나서 사이트가 '위험'으로 보일 거예요" | 도메인, 만료일, 발급자, 서버 종류(nginx·Vercel) |
| AWS에서 위험한 권한 변경 | CloudTrail에 CreateAccessKey·0.0.0.0/0 Ingress·루트 로그인 | "클라우드 계정에서 중요한 권한이 바뀌었어요" | 이벤트 이름, 시각, 행위자 유형(루트/IAM), 대상 리소스 유형 |

## 3. 평소 대비 감지에 좋은 지표
- 시간대별 SSH 인증 실패 수(요일·시간 기준선) — 예시 문장 "새벽 3시에 평소보다 20배".
- SSH 로그인 성공의 출발지 IP 대역(/24) 집합 — 처음 보는 대역이 나오면 신호.
- nginx 공격 패턴 매칭 요청 수와 그중 2xx로 응답된 비율.
- 열린 LISTEN 포트 집합과 방화벽 규칙 해시 — 값이 아니라 '변화' 자체가 신호.
- fail2ban 시간당 Ban 수.

## 4. 앱이 꺼져 있던 동안 소급 수집할 수 있는 데이터
- auth.log·secure: logrotate 기본 주 단위 4주 보관(배포판 설정 따름). 마지막 읽은 위치·inode 기억 후 회전본(.1, .gz)까지 읽기.
- journalctl: 디스크 용량 한도까지(`--since` 로 구간 지정). 영구 저장 미설정 시 재부팅 전까지만.
- nginx access.log: logrotate 기본 14일(Ubuntu 패키지 기본값, 미확인).
- fail2ban.log: logrotate 설정 따름. 현재 차단 목록은 언제든 조회.
- AWS CloudTrail 이벤트 기록: 최근 90일(LookupEvents).
- Supabase Advisors·설정: 현재 상태 스냅샷만(이력 없음). Auth 로그는 플랜별 보존(미확인).
- Vercel 방화벽 설정: 현재 버전 + 대시보드 감사 로그(API 조회 미확인).

## 5. 구현할 때 주의할 점
- 최소 sudo: 전용 계정(예: `monitor`)을 adm 그룹에 넣고, 나머지만 sudoers에 인자까지 고정해 허용한다. 예: `monitor ALL=(root) NOPASSWD: /usr/sbin/ufw status verbose, /usr/sbin/nft list ruleset, /usr/sbin/sshd -T, /usr/bin/fail2ban-client status, /usr/bin/fail2ban-client status sshd`. 와일드카드(`*`)·셸·편집기·`less` 같은 셸 탈출 가능 명령은 넣지 않는다. 앱은 sudoers 문구를 생성만 하고 사용자가 `visudo -f /etc/sudoers.d/monitor`로 직접 넣게 한다.
- 로그는 공격자 입력이다: URL·User-Agent·사용자명을 UI에 넣을 때 이스케이프하고, LLM에 넘길 때는 원문 대신 집계값·분류 결과만 보낸다(프롬프트 인젝션 방지). 터미널 제어 문자도 제거한다.
- 오탐 줄이기: 인터넷에 열린 서버는 SSH 실패·스캐너 요청이 항상 있다. 절대값 대신 평소 대비 배수로 판단하고, 공격 시도 자체는 '정보', 성공(로그인 성공·200 응답·설정 변경)만 '위험'으로 올린다. 사용자의 고정 IP·사무실 IP는 허용 목록으로 제외한다.
- 개인정보·비밀: IP는 화면에 그대로 보여도 되지만 외부 알림(Discord·Slack)·AI 전송 시 마스킹 옵션을 둔다. authorized_keys는 내용이 아닌 해시만 저장한다.
- 외부 점검 예의: 비밀 경로·포트 점검은 사용자가 등록한 도메인·IP에만, 하루 1회·소수 요청으로 제한하고 User-Agent에 점검 도구임을 표시한다.
- 클라우드 최소 권한: AWS는 `ec2:DescribeSecurityGroups`, `ec2:DescribeInstances`, `cloudtrail:LookupEvents`만 담은 정책을 제공. Supabase는 scoped PAT(읽기 권한만), Vercel은 프로젝트 범위 토큰. 토큰은 Windows 자격 증명 관리자(Credential Manager)에 저장.

## 참고 문서
- https://supabase.com/docs/reference/api/introduction (토큰 종류, 분당 120회 제한, 엔드포인트 목록)
- https://supabase.com/docs/reference/api/v1-get-security-advisors
- https://supabase.com/docs/reference/api/v1-list-all-network-bans
- https://supabase.com/docs/guides/platform/network-restrictions
- https://docs.aws.amazon.com/awscloudtrail/latest/APIReference/API_LookupEvents.html (90일, 초당 2회, 50건)
- https://vercel.com/docs/vercel-firewall/vercel-waf (플랜별 한도)
- https://vercel.com/docs/rest-api/security/read-firewall-configuration
