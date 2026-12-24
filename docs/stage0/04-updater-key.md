# Tauri 업데이트 서명 키 만들기와 보관

- 작성일: 2026-12-21
- 상태: **명령 준비 완료, 실행은 사용자 확인 대기.** 키는 아직 만들지 않았다.
- 근거: Tauri 공식 문서 [Updater 플러그인](https://v2.tauri.app/plugin/updater/) "Signing updates", "Building" 절 (2026-12-21 확인). npm 최신 `@tauri-apps/cli`는 2.13.1 (`npm view @tauri-apps/cli version`, 2026-12-21).

## 왜 지금 만드는가

PRD 10장 원칙: "배포·자동 업데이트는 뼈대 단계에서 실제로 동작시킨다. 고장 난 업데이트 기능은 원격으로 고칠 수 없다." 2단계(뼈대)에서 0.0.1 → 0.0.2 자동 업데이트를 확인하려면 그 전에 키가 있어야 한다.

## 공식 문서로 확인한 사실

| 사실 | 근거 |
|---|---|
| 업데이트 서명은 끌 수 없다. 공개 키로 설치 전에 서명을 검증한다 | 문서: "This cannot be disabled." |
| 키는 두 개다. 공개 키는 `tauri.conf.json`에 넣고 공개해도 된다. 개인 키는 설치 파일 서명에 쓴다 | "Signing updates" 절 |
| **개인 키를 잃으면 이미 설치된 사용자에게 새 업데이트를 보낼 수 없다** | 문서: "if you lose this key you will NOT be able to publish new updates" |
| 키 생성 명령: `tauri signer generate -w <파일 경로>` (npm·cargo 등 어떤 실행 방식이든 같다) | "Signing updates" 절 |
| 빌드할 때 개인 키는 환경 변수 `TAURI_SIGNING_PRIVATE_KEY`(키 내용 또는 파일 경로), 비밀번호는 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`로 준다 | "Building" 절 |
| **`.env` 파일로는 안 된다.** 실제 환경 변수여야 한다 | 문서: ".env files do not work!" |
| `bundle.createUpdaterArtifacts: true`이면 Windows는 `.msi`·`-setup.exe`와 각각의 `.sig`, macOS는 `.app.tar.gz`와 `.sig`를 만든다 | "Building" 절 |
| 업데이터 플러그인은 Rust 1.94 이상이 필요하다 | "Supported Platforms" 절. 이 PC의 cargo는 1.96.0이다(확인함) |

## 확인하지 못한 것

- 비밀번호 없이 만든 키를 CI에서 쓸 때 입력 대기에 걸리는지. 커뮤니티에서 그런 보고를 본 적이 있지만 공식 문서로 확인하지 못했다. → **비밀번호를 정해서 만드는 것을 권한다.** 그러면 이 문제를 피할 수 있다.
- `signer generate`가 비밀번호를 대화형으로 묻는지, 인자(`-p`)로 받는지의 현재 동작. 실행할 때 `--help`로 확인한다. 비밀번호를 명령 인자로 넘기면 셸 기록에 남으므로 대화형 입력을 쓴다.

## 보관 원칙

1. **개인 키 파일은 저장소 폴더(이 저장소를 내려받은 폴더와 그 하위 폴더) 안에 절대 두지 않는다.** `.gitignore`에 `*.key` 등을 넣어 두었지만 이것은 실수 대비일 뿐이다.
2. 개인 키와 비밀번호는 **서로 다른 곳**에 백업한다. 예: 키 파일은 암호화한 외장 저장소나 비밀번호 관리자의 첨부 파일, 비밀번호는 비밀번호 관리자 항목. 둘 다 잃으면 업데이트 경로가 영구히 끊긴다.
3. 공개 키(`.key.pub`)는 비밀이 아니다. 2단계에서 `src-tauri/tauri.conf.json`의 `plugins.updater.pubkey`에 넣고 커밋한다.
4. 2단계에서 CI(GitHub Actions)를 만들 때 개인 키 **내용**을 `release` 환경의 시크릿(저장소 전체의 시크릿이 아니다) `TAURI_SIGNING_PRIVATE_KEY`, 비밀번호를 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`로 등록한다. 시크릿은 릴리스 워크플로에서만 쓰고, 외부 기여자 PR에서 실행되는 워크플로에는 주지 않는다.
5. 키를 채팅, 이슈, 로그에 붙여 넣지 않는다. 유출이 의심되면 옛 키로 서명한 판에 새 공개 키를 넣어 먼저 내고, 그다음 판부터 새 키로 서명한다. 그 판을 건너뛴 설치본은 수동 재설치가 필요하다. 키를 잃어버리면 이 방법도 쓸 수 없어 모두 수동 재설치해야 한다.

## 실행할 명령 (사용자 확인 후 진행)

아래는 **제안**이다. 보관 위치는 사용자가 정한다. 예시 경로 `$HOME\.tauri\stackmooa.key`는 저장소 밖(사용자 홈 폴더)이다.

1) 보관 폴더 만들기 (예시 경로를 쓸 경우)

```powershell
New-Item -ItemType Directory -Force "$HOME\.tauri"
```

2) Tauri CLI로 키 만들기. `npx`로 `@tauri-apps/cli` 2.13.1을 한 번 실행한다. `package.json`에 있는 것과 같은 버전이다. 설치돼 있지 않으면 npm 캐시에 내려받는다. 실행하면 비밀번호를 묻는다.

```powershell
npx --yes @tauri-apps/cli@2.13.1 signer generate -w "$HOME\.tauri\stackmooa.key"
```

3) 결과 확인. 공개 키만 화면에 보여도 된다. 개인 키 내용은 출력하지 않는다.

```powershell
Get-Content "$HOME\.tauri\stackmooa.key.pub"
```

4) 백업: 개인 키 파일과 비밀번호를 각각 다른 안전한 곳에 백업한다(사용자가 직접).

## 사용자가 정할 것

- [ ] 개인 키 보관 경로 (예시: `$HOME\.tauri\stackmooa.key`)
- [ ] 비밀번호를 정할지 (권장: 정한다)
- [ ] 백업 위치 (비밀번호 관리자 등)
- [ ] 위 명령을 Claude가 실행할지, 사용자가 직접 실행할지. 비밀번호 입력이 대화형이므로 **사용자가 터미널에서 직접 실행하는 것을 권한다.**

## 2단계에서 할 일 (참고)

- `tauri.conf.json`: `bundle.createUpdaterArtifacts: true`, `plugins.updater.pubkey`, `plugins.updater.endpoints`(GitHub Releases의 `latest.json` 등)
- CI 시크릿 등록, 0.0.1 → 0.0.2 업데이트를 Windows·macOS에서 실제로 확인
- 키 유출(옛 키로 서명한 판에 새 공개 키를 넣어 넘어감)과 분실(수동 재설치)의 대응을 릴리스 문서에 적어 둔다. 넘어가는 것은 시험 키 두 개로 한 번 해 본다
