# 호스트·OS: 감시 항목 조사

> 조사일 2026-12-21 · 조사 자료(제안)이며 최종 결정은 PRD를 따른다. "(미확인)"은 공식 문서로 확인하지 못한 내용이다.

## 범위
사용자가 직접 운영하는 VPS·EC2 리눅스 서버 자체의 자원과 OS 상태(CPU·메모리·디스크·네트워크·커널·systemd·시간·업데이트·컨테이너 자원)를 다룬다. 수집은 에이전트 없이 SSH 읽기 전용 명령과 AWS 읽기 전용 API로 한다. 앱 프로세스의 에러는 '애플리케이션', 방화벽·로그인 기록은 '보안·접근' 영역으로 넘긴다.

## 1. 감시 항목

| 항목 | 잡아내는 실무 문제 | 수집 방법 | 필요 권한·제약 | 기본 판단 기준 | 흐름도 표현 | 난이도 | 제안 |
|---|---|---|---|---|---|---|---|
| 서버 도달성·가동 시간 | 서버 다운, 몰래 재부팅 | SSH 접속 성공 여부, /proc/uptime | 일반 사용자 | 접속 실패 2회 연속=위험, uptime 감소=재부팅 | 서버 노드 회색+끊긴 연결선 | 하 | P0 |
| 디스크 사용량·inode | 로그·업로드로 디스크 풀 → 쓰기 실패, DB 중단 | df -P, df -i (tmpfs 등 제외) | 일반 사용자 | 85% 경고, 95% 위험, 현재 증가 속도로 24시간 내 가득 참 예측 | 서버 노드 안 디스크 게이지 | 하 | P0 |
| 메모리·스왑 | 메모리 부족, 스왑 폭주로 응답 지연 | /proc/meminfo (MemAvailable, SwapFree) | 일반 사용자 | MemAvailable 10% 미만 경고, 스왑 사용 증가 지속 | 메모리 게이지, 포화 시 노드 주황 | 하 | P0 |
| OOM killer 발생 | 앱·DB 프로세스가 강제 종료됨 | /proc/vmstat의 oom_kill 카운터 증가, 상세는 journalctl -k --grep "Out of memory" | 카운터는 일반 사용자, 상세 로그는 systemd-journal 또는 adm 그룹 | 카운터 1 이상 증가=위험 | 노드에 번개 배지+종료된 프로세스 이름 | 하 | P0 |
| CPU 사용률·steal·iowait | 과부하, 이웃 VM 때문에 느려짐(steal), 디스크 병목(iowait) | /proc/stat 두 번 읽어 차이 계산 | 일반 사용자 | 사용률 5분 평균 85%, steal 10%, iowait 20% 이상 경고 | 노드 색, 툴팁에 원인 분해 | 하 | P0 |
| 로드·PSI 압박 | 코어 수 대비 대기열 증가, 실제 지연 체감 | /proc/loadavg, /proc/pressure/cpu·memory·io (커널 4.20+) | 일반 사용자, PSI 없는 커널은 생략 | load1/코어 수 1.5 초과, PSI some avg60 20% 초과 | 노드 테두리 맥동 | 하 | P0 |
| systemd 실패 유닛 | nginx·앱 서비스가 죽은 채 방치 | systemctl list-units --state=failed --plain --no-legend | 일반 사용자 | 1개 이상=위험 | 해당 서비스 노드 빨강 | 하 | P0 |
| 시간 동기화 | 시간 어긋남 → JWT·TLS·cron 오류 | timedatectl show -p NTPSynchronized, chronyc tracking | 일반 사용자 | 동기화 안 됨 또는 오프셋 1초 초과 | 노드 시계 아이콘 | 하 | P1 |
| 네트워크 처리량·오류 | 트래픽 급증·포화, NIC 오류·드롭 | /proc/net/dev 차이 계산 | 일반 사용자 | 평소 대비 3배, errs·drop 증가 | 연결선 굵기·애니메이션 속도 | 하 | P0 |
| TCP 연결 상태 | 연결 폭주, TIME_WAIT·CLOSE_WAIT 누적(연결 누수) | ss -s, ss -Htan 상태별 개수 | 일반 사용자(프로세스 이름 -p는 root) | ESTAB 평소 대비 3배, CLOSE_WAIT 계속 증가 | 서버로 들어오는 연결선 점 개수 | 하 | P0 |
| TCP 재전송·리슨 큐 넘침 | 패킷 손실, accept 큐 포화로 연결 거부 | /proc/net/snmp RetransSegs, /proc/net/netstat ListenOverflows·ListenDrops | 일반 사용자 | 재전송률 2% 초과, Overflows 증가=경고 | 연결선 점선·깜빡임 | 중 | P1 |
| conntrack 테이블 | 테이블 가득 → 새 연결 조용히 드롭 | /proc/sys/net/netfilter/nf_conntrack_count·_max | 모듈 로드 시만 존재 | 80% 경고 | 서버 입구 게이지 | 하 | P1 |
| 파일 디스크립터 | Too many open files로 요청 실패 | /proc/sys/fs/file-nr (시스템 전체) | 일반 사용자, 프로세스별 /proc/PID/fd는 소유자·root | 최대값의 80% | 툴팁 수치 | 하 | P1 |
| 프로세스·스레드 수 | 포크 폭주, 좀비 누적 | /proc/loadavg 4번째 필드, ps -eo stat 집계 | 일반 사용자 | 평소 대비 2배, 좀비 증가 | 툴팁 수치 | 하 | P1 |
| 디스크 I/O 지연 | 느린 디스크로 DB·로그 쓰기 지연 | /proc/diskstats 차이(await·util 계산) | 일반 사용자 | util 90% 지속, await 평소 대비 3배 | 디스크 게이지 옆 지연 표시 | 중 | P1 |
| 커널 경고·오류 | 디스크 I/O 오류, 파일시스템 읽기 전용 전환, NIC 리셋 | journalctl -k -p warning --since, /proc/mounts의 ro 전환 | systemd-journal 또는 adm 그룹(dmesg는 dmesg_restrict 시 root) | err 이상 신규 발생=위험, ro 전환=위험 | 노드 경고 배지+원문 한 줄 | 중 | P1 |
| 컨테이너 자원 | 특정 컨테이너 메모리 한도 근접, 재시작 반복 | docker stats --no-stream --format json, 또는 /sys/fs/cgroup의 memory.current·cpu.stat | docker 그룹은 사실상 root 권한이라 비권장, cgroup 파일 읽기 우선 | 한도 대비 90%, 재시작 횟수 증가 | 서버 노드 안 컨테이너 하위 노드 | 중 | P1 |
| 대기 중 보안 업데이트·재부팅 필요 | 패치 누락, 커널 업데이트 후 재부팅 안 함 | Ubuntu: /usr/lib/update-notifier/apt-check, /var/run/reboot-required. AL2023·RHEL계: dnf updateinfo list --security, dnf needs-restarting -r | 일반 사용자(캐시 갱신은 root라 하지 않음) | 보안 업데이트 1개 이상 7일 방치=경고 | 노드에 방패 배지 | 중 | P1 |
| EC2 상태 검사·CPU 크레딧 | 하드웨어·호스트 장애, t계열 크레딧 고갈로 급격한 성능 저하 | CloudWatch GetMetricStatistics: StatusCheckFailed_System·_Instance, CPUCreditBalance | IAM 읽기 전용(cloudwatch:GetMetricStatistics, ec2:DescribeInstanceStatus) | 상태 검사 1=위험, 크레딧 잔량 평소 대비 급감 | EC2 노드 배지 | 중 | P1 |
| 하드웨어 SMART·온도 | 물리 디스크 고장 예측 | smartctl | root 필요, VPS·EC2에서는 대부분 의미 없음 | - | - | 상 | 제외 |

범례
- 수집 방법: 구체적인 명령, API 엔드포인트, SQL, 로그 파일 경로
- 기본 판단 기준: 임계값 또는 평소 대비 기준
- 흐름도 표현: 구조도의 어느 노드·연결에 어떻게 보이는지
- 난이도: 하/중/상
- 제안: P0(첫 버전 필수) / P1(다음 버전) / P2(이후) / 제외(이 제품 방식으로는 어렵거나 가치 대비 비용이 큼)

## 2. 실무 문제 점검 후보

| 문제 | 감지 근거(데이터 패턴) | 초보자용 한 줄 설명 | AI 추천에 넘길 정보 |
|---|---|---|---|
| 디스크 가득 참 임박 | 사용량 증가 기울기, 큰 증가가 /var/log 등에 몰림 | "이 속도면 내일 오후에 디스크가 꽉 차요" | 마운트별 사용량·증가 속도, du 상위 디렉터리(허용 시), logrotate 설정 존재 여부 |
| 메모리 누수·OOM 반복 | MemAvailable 꾸준한 감소 뒤 oom_kill 증가, 같은 유닛 재시작 | "메모리가 조금씩 새다가 프로그램이 강제로 꺼졌어요" | 메모리 추이, OOM 대상 프로세스명, 스왑 크기, 유닛 재시작 횟수 |
| 이웃 VM·크레딧 고갈로 느려짐 | 내 사용량은 그대로인데 steal 증가, 또는 CPUCreditBalance 0 근접 | "서버를 같이 쓰는 이웃 때문에 CPU를 제대로 못 받고 있어요" | steal 추이, 인스턴스 타입, 크레딧 추이 |
| 디스크 병목 | iowait·디스크 util 상승, CPU 사용률은 낮음 | "CPU는 한가한데 디스크가 밀려서 느려요" | diskstats 계산값, 볼륨 종류(gp2·gp3 등), 동시간 DB 부하 |
| 연결 누수 | CLOSE_WAIT 계속 증가, 파일 디스크립터 증가 | "앱이 끝난 연결을 닫지 않아 쌓이고 있어요" | 상태별 연결 수 추이, 로컬 포트별 집계, fd 사용량 |
| 트래픽 급증·공격 의심 | 네트워크 입력·ESTAB·SYN_RECV 평소 대비 급증, ListenOverflows | "평소보다 접속이 5배 몰리고 있어요" | 시간대별 처리량, 연결 상태 분포, 리슨 큐 넘침 수(원인 IP는 보안 영역에서) |
| 서비스가 죽은 채 방치 | systemd 실패 유닛 존재, 재부팅 후 enabled 아님 | "nginx가 꺼진 뒤 다시 켜지지 않았어요" | 유닛명, 마지막 상태·종료 코드, enabled 여부 |
| 시간 어긋남 | NTPSynchronized=no, 오프셋 증가 | "서버 시계가 틀려 로그인·인증서 검사가 실패할 수 있어요" | timedatectl 출력, 사용 중인 시간 동기화 데몬 |

## 3. 평소 대비 감지에 좋은 지표
- CPU 사용률(요일·시간대별 기준선): "새벽 3시에 평소의 3배" 같은 문장에 가장 직관적이다.
- 네트워크 입력 바이트·ESTAB 연결 수: 트래픽 급증과 봇 유입을 바로 드러낸다.
- 디스크 사용 증가 속도(하루 증가량): 절대값보다 기울기 변화가 사고를 먼저 알린다.
- MemAvailable 하루 최저값 추세: 누수를 며칠 단위로 잡는다.
- CPU steal·iowait 비율: 내 코드가 아닌 원인(이웃 VM, 디스크)을 구분해 준다.

## 4. 앱이 꺼져 있던 동안 소급 수집할 수 있는 데이터
- sysstat(sar) 기록: CPU·메모리·디스크·네트워크 10분 간격 통계. 기본 보존 7일(배포판 설정 HISTORY, 28일 넘게 늘릴 수 있음). Debian·Ubuntu는 /var/log/sysstat/saDD이며 설치 후 활성화가 필요할 수 있고, Amazon Linux·RHEL계는 /var/log/sa/saDD이고 AL2023은 기본 미설치(미확인). sadf -j로 JSON 추출 가능.
- systemd 저널: 재부팅 목록(journalctl --list-boots), 커널 OOM·I/O 오류, 유닛 실패 이력. 보존은 저널 크기 한도(기본 파일시스템의 10%, 최대 4GB)까지이며 영구 저장이 꺼진 시스템은 재부팅 시 사라진다.
- /proc/vmstat oom_kill 누적값, uptime: 꺼진 동안 OOM이 있었는지, 재부팅됐는지 숫자로 알 수 있다(부팅 이후 누적).
- last reboot(/var/log/wtmp): 재부팅 시각. 보존은 logrotate 설정에 따름(보통 1개월, 미확인).
- EC2 CloudWatch 기본 지표: 1분 데이터 15일, 5분 63일, 1시간 455일 보존(미확인: 이번에 원문 재확인 못 함). CPU·네트워크·상태 검사·크레딧 소급 가능, 메모리·디스크 사용량은 없음.

## 5. 구현할 때 주의할 점
- 한 번의 SSH 왕복으로 묶기: 연결을 유지(keepalive)하고 주기마다 exec 채널 하나로 고정 스크립트를 보내 `### cpu` 같은 구분자로 섹션을 나눠 출력한다. 사용자가 명령을 검토할 수 있게 스크립트 원문을 화면에 공개한다. 출력 크기 상한과 명령 타임아웃을 둔다.
- 폴링 주기: 가벼운 /proc 읽기는 15~30초, df·ss·systemctl은 60초, 업데이트·저널 조회는 10~30분. /proc 읽기만으로 서버 부하는 무시할 수준이지만 apt-check·dnf 명령은 무거우니 드물게 실행한다. 차이 계산이 필요한 값은 스크립트 안에서 1초 간격 두 번 읽거나 이전 값을 앱이 보관한다.
- 권한 최소화: 기본은 일반 사용자 + systemd-journal(또는 adm) 그룹만 권장한다. docker 그룹은 사실상 root 권한이므로 비권장하고 cgroup 파일 읽기로 대체한다. sudo는 특정 명령만 NOPASSWD로 허용하는 sudoers 예시를 안내한다.
- 배포판 차이 흡수: /etc/os-release로 판별해 Ubuntu·Debian(apt, /var/log/sysstat, rsyslog 있음)과 Amazon Linux 2023(dnf, 저널만 있고 /var/log/messages 없음)의 명령을 나눈다. 명령이 없으면(예: chronyc, PSI) 실패가 아니라 "지원 안 됨"으로 표시한다.
- CloudWatch 비용: GetMetricData는 무료 요청 한도에서 제외되어 항상 과금된다. 기본 지표만 GetMetricStatistics로 5분 간격에 맞춰 조회하면 무료 100만 요청 안에 머문다. 메모리·디스크를 위해 CloudWatch 에이전트(사용자 지정 지표, 지표당 월 과금)를 권하지 말고 SSH 수집으로 채운다.
- 오탐 줄이기: 단발 스파이크는 무시하고 N회 연속 또는 5분 평균으로 판단한다. 재부팅 직후 카운터 초기화(uptime 감소)를 감지해 증가량 계산을 리셋한다.

## 참고 문서
- https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/viewing_metrics_with_cloudwatch.html (EC2 기본 지표 목록, 기본 5분 주기, 상태 검사 1분 무료)
- https://aws.amazon.com/cloudwatch/pricing/ (무료 100만 API 요청에서 GetMetricData 제외, 사용자 지정 지표 요금)
- https://docs.kernel.org/accounting/psi.html (PSI)
- https://man7.org/linux/man-pages/man5/proc.5.html (/proc 파일)
- https://man7.org/linux/man-pages/man1/journalctl.1.html (저널 접근 그룹)
- https://man7.org/linux/man-pages/man8/ss.8.html
- https://sysstat.github.io/ (sar·sadf)
