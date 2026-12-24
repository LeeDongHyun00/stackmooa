# StackMooa

> **개발 중입니다 (2단계 뼈대까지 만들었습니다).** 켜지는 앱과 첫 화면, 설정은 있지만 서비스 연결과 데모는 아직 없습니다. 설치 파일도 아직 없습니다. 직접 켜 보는 방법은 [CONTRIBUTING.md](CONTRIBUTING.md)에 있습니다.
> Work in progress — nothing to install yet.

See your Supabase + Vercel stack as a live flow diagram — and get told in plain words when something looks wrong while the app is running.

Supabase·Vercel 토큰 두 개로 "사용자 → Vercel → Supabase" 흐름을 애니메이션으로 보여 주고, 문제가 생긴 구간과 그 영향을 쉬운 말로 알려 주는 Windows·macOS 데스크톱 오픈소스 모니터링 앱입니다.

- 요구사항: [docs/PRD.md](docs/PRD.md)
- 지금 할 일, 부족한 점과 해결 계획: [docs/gap-plan.md](docs/gap-plan.md)
- 준비 단계 기록: [docs/stage0/](docs/stage0/)
- 설계와 화면 시안: [docs/stage1/](docs/stage1/)
- 뼈대 기록과 배포 순서: [docs/stage2/](docs/stage2/)
- 기여 방법: [CONTRIBUTING.md](CONTRIBUTING.md)
- 보안 문제 신고: [SECURITY.md](SECURITY.md)

## 이 앱이 아직 보지 않는 것

v0.1은 서비스 하나만 지켜봐요. 다른 서비스로 바꾸려면 다시 연결해 주세요. 앱이 켜져 있는 동안에만 지켜봅니다. 연결 화면에도 같은 목록이 나옵니다.

- 앱이나 PC가 꺼져 있는 동안 생긴 일. 다시 켜면 Supabase의 지난 기록은 하루까지 되짚어요
- 성공(200)으로 답했지만 내용이 비었거나 틀린 요청
- 앱이 꺼져 있던 동안의 Vercel 함수 에러와 사이트 접속
- 운영 도메인이 아닌 주소의 장애 알림. 상태는 카드에서 볼 수 있어요
- 주소가 없거나 권한이 없어 거절된 요청(4xx)의 알림. 건수는 볼 수 있어요
- 중복, 시간 초과, 연결 거부, 서로 기다리다 취소된 작업, DB 전체가 읽기 전용이 된 것, 디스크 부족 말고 다른 DB 에러의 알림
- 파일 저장소와 실시간 연결의 에러 알림
- 서버 함수와 로그인 요청이 갑자기 끊긴 것의 알림. 화면에는 보여요
- 예약 작업이 돌지 않았거나 실패한 것. Vercel Schedules로 만든 것도 포함해요
- DB의 잠금과 느린 쿼리
- DB 구조가 바뀐 것
- 환경 변수 같은 서비스 설정이 바뀐 것
- Vercel 함수가 느려진 것
- 개발하면서 내가 보낸 요청과 사용자의 요청을 가르는 일
- 요청이 시간당 120건보다 적은 곳의 응답이 느려진 것
- 서버 에러가 전체 요청의 5%보다 적을 때. 몇 시간 늦거나 알리지 못할 수 있고, 2%보다 적으면 '지금은 괜찮아요'라고 나와요. 요청이 적은 곳에서는 더 큰 실패도 늦거나 놓칠 수 있어요

<!-- TODO(7단계): 10초 흐름도 GIF, 설치 버튼(winget·Homebrew·Releases), 30초 시작하기, 비교표, README.ko.md 링크 (PRD 10장 "첫 공개 README") -->

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
