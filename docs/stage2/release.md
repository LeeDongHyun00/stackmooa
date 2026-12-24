# 배포 순서와 서명 키 사고 대응

- 작성일: 2026-12-23
- 상태: **아직 돌려 보지 못했다.** 진짜 서명 키가 없다. 워크플로 파일과 스크립트의 시험만 이 PC에서 확인했다.
- 키를 만들고 보관하는 방법: [0단계 서명 키](../stage0/04-updater-key.md)

## 1. 처음 한 번

| 할 일 | 어디에 |
|---|---|
| 서명 키를 만들고, 개인 키와 비밀번호를 서로 다른 곳에 백업한다 | 저장소 밖 |
| 공개 키의 내용을 적는다 | `src-tauri/tauri.conf.json`의 `plugins.updater.pubkey` |
| 업데이트 주소를 적는다: `https://github.com/LeeDongHyun00/stackmooa/releases/latest/download/latest.json` | 같은 파일의 `plugins.updater.endpoints`. 배포하는 저장소의 주소와 다르면 배포가 멈춘다 |
| GitHub에 `release` 환경을 만들고, 배포할 수 있는 태그를 `v*`로, 승인하는 사람을 자신으로 정한다 | 저장소 설정의 Environments |
| 시크릿 `TAURI_SIGNING_PRIVATE_KEY`(개인 키의 내용)와 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`를 넣는다 | **`release` 환경의 시크릿.** 저장소 전체의 시크릿에 넣으면 다른 워크플로도 읽을 수 있다 |
| 서명이 맞지 않아 거절했을 때의 문장(`error.update_not_verified`)에 "배포 페이지"의 주소를 적는다 | `docs/stage1/locales/ko.json`, `en.json` |

키와 주소가 비어 있어도 CI는 통과한다. 앱은 "이 버전에는 자동 업데이트가 아직 들어 있지 않아요"라고 말한다. 배포 워크플로는 둘 가운데 하나라도 비면 시작하자마자 멈춘다.

## 2. 새 판을 낼 때

1. `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `package.json`의 판을 같은 값으로 올린다. `cargo check`로 `Cargo.lock`도 맞춘다.
2. CI가 통과하는지 본다. 업데이트나 저장소 코드를 고쳤으면 Actions의 "업데이트 시험"을 손으로 돌린다.
3. 태그 `v0.1.0`을 올린다. [배포 워크플로](../../.github/workflows/release.yml)가 설치 파일, 업데이트 파일과 `.sig`, `latest.json`, `SHA256SUMS`를 만들어 **초안**으로 올린다. 진짜 키는 앱을 빌드하지 않는 서명 일에만 주고, 올리기 전에 앱에 넣은 공개 키로 서명을 확인한다.
4. 초안의 파일을 받아 Windows와 macOS에 설치해 본다. `latest.json`의 판과 주소가 맞는지 본다.
5. 초안을 공개한다. 이때부터 설치된 앱이 새 판을 받는다. 앱은 켤 때와 하루에 한 번 확인한다.

**잘못 냈을 때.** 릴리스를 지우거나 앞 판을 "최신"으로 돌리면 아직 설치하지 않은 앱은 받아 둔 판을 다음 확인 때 버린다. 이미 설치한 앱은 되돌릴 수 없다. 고친 것을 더 높은 판으로 낸다.

## 3. 키가 새었을 때

새 키로 바로 바꾸면 설치된 앱이 새 판을 거절한다. 옛 키로 서명한 판을 한 번 거친다.

1. **새는 곳부터 막는다.** `release` 환경의 시크릿을 지운다. GitHub의 세션과 토큰을 끊고, 워크플로, 의존성, 환경의 규칙, 태그가 바뀌지 않았는지 본다. 이미 올린 파일의 해시를 저장소 밖에 적어 둔 것(배포 때의 Actions 기록이나 내려받아 둔 `SHA256SUMS`)과 견준다. 릴리스에 있는 `SHA256SUMS`는 파일과 함께 바뀔 수 있어 믿지 않는다.
2. 새 키를 만들고, `pubkey`를 **새 공개 키**로 바꾼 판을 만든다. 업데이트 파일은 **옛 개인 키로 서명한다.** 옛 키를 GitHub에 되돌리지 않고 내 PC에서 한다. 아래 "다리 판 만들기"를 따른다.
3. 다리 판을 공개한 뒤에 시크릿에 새 키를 넣고, 다음 판부터 새 키로 서명한다.
4. 2번의 판을 건너뛴 설치본은 새 판을 거절하고, 배포 페이지에서 다시 설치하라고 말한다. 많은 사람이 넘어갈 시간을 두고 다음 판을 내고, 릴리스 글에 다시 설치하는 방법을 적는다.
5. 옛 키를 가진 사람도 업데이트 주소의 파일까지 바꿔야 가짜를 보낼 수 있다. 그런 흔적이 있었는지까지 사용자에게 알린다.

### 다리 판 만들기

저장소 폴더의 PowerShell에서 한다. `0.2.0`, `<소유자>/<저장소>`, `<실행 번호>`, 키의 자리를 맞게 바꾼다. `$bridge`는 저장소 밖의 빈 폴더다.

1. `pubkey`에 새 공개 키를 넣고 2장 1~2번대로 판을 올린 뒤 태그 `v0.2.0`을 올린다. `release` 환경의 승인을 물으면 **거절한다.** 시크릿이 비어 있어 승인해도 서명에서 멈춘다. "만들기" 일 두 개는 끝까지 돌아 두 운영체제의 설치 파일을 아티팩트로 남긴다.
2. 그 아티팩트를 받아 한 폴더에 모은다.

   ```powershell
   $bridge = "$env:TEMP\stackmooa-bridge"
   gh run list --workflow release.yml --limit 3
   gh run download <실행 번호> --name Windows --name macOS --dir "$bridge\collected"
   New-Item -ItemType Directory "$bridge\files"
   Get-ChildItem "$bridge\collected" -Recurse -File | Move-Item -Destination "$bridge\files"
   ```

3. 업데이트 파일 두 개에 옛 키로 서명한다. 비밀번호는 화면과 명령 기록에 남지 않게 묻는다.

   ```powershell
   $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Net.NetworkCredential]::new('', (Read-Host '옛 키의 비밀번호' -AsSecureString)).Password
   Get-ChildItem "$bridge\files\*-setup.exe", "$bridge\files\*.app.tar.gz" | ForEach-Object { node node_modules/@tauri-apps/cli/tauri.js signer sign --private-key-path '<옛 개인 키 파일>' --app-version 0.2.0 $_.FullName }
   Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
   ```

4. **옛 공개 키**로 확인하고 `latest.json`을 만든다. 옛 공개 키는 앞 판의 태그(`v0.1.0`)에 있는 `tauri.conf.json`에서 꺼낸다. 마지막 칸을 빼면 앱에 넣은 새 키로 확인하므로 거절한다.

   ```powershell
   ((git show v0.1.0:src-tauri/tauri.conf.json) -join "`n" | ConvertFrom-Json).plugins.updater.pubkey | Set-Content -Encoding ascii "$bridge\old.pub"
   node scripts/release/manifest.ts "$bridge\files" v0.2.0 https://github.com/LeeDongHyun00/stackmooa/releases/download/v0.2.0 "$bridge\old.pub"
   Get-ChildItem "$bridge\files" | Get-FileHash -Algorithm SHA256 | ForEach-Object { "$($_.Hash.ToLower())  $(Split-Path -Leaf $_.Path)`n" } | Set-Variable sums
   [IO.File]::WriteAllText("$bridge\files\SHA256SUMS", -join $sums)
   ```

5. 설치 파일, `.sig`, `latest.json`, `SHA256SUMS`를 모두 초안에 올린다. `--notes`를 빼면 `gh`가 되묻고, 그 가운데 바로 공개하는 선택이 있다. 2장 4~5번대로 확인하고 공개한 뒤 `$bridge` 폴더를 지운다.

   ```powershell
   gh release create v0.2.0 (Get-ChildItem "$bridge\files").FullName --draft --verify-tag --title "StackMooa v0.2.0" --notes "업데이트 서명 키를 바꾸는 판이에요. 이 판을 건너뛰면 다음 판부터는 배포 페이지에서 받아 다시 설치해야 해요."
   ```

**해 본 것(2026-12-23).** 버릴 키 두 개와 이름만 같은 가짜 설치 파일로 2번의 모으기부터 4번까지 이 명령대로 했다. 옛 공개 키를 주면 두 운영체제의 `latest.json`이 만들어지고, 주지 않거나 새 공개 키를 주면 거절했다. 아직 배포 태그가 없어 `gh`를 쓰는 받기와 올리기, `git show`로 옛 키를 꺼내는 것은 **해 보지 못했다.** 진짜로 설치되는 것은 시험판으로 따로 봤다(0.0.1 → 옛 키로 서명한 0.0.2 → 새 키로 서명한 0.0.3). 결과는 [README](README.md)에 있다.

## 4. 키를 잃었을 때

백업도 없으면 설치된 앱에 새 판을 보낼 길이 없다. 새 키로 판을 내고, 모두 손으로 다시 설치해야 한다고 릴리스 글과 README에 적는다. 같은 자리에 다시 설치하면 저장된 자료는 남는다.
