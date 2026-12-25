//! 이 PC 안의 작은 서버로 updater 플러그인까지 거쳐 본다. 서명이 맞는 판을 받는 것은 scripts/update-test가 본다.

use std::fs;
use std::sync::Mutex as StdMutex;
use std::time::Duration;

use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
use tauri::{App, Listener, Manager};

use super::watch::install_unseen_with;
use super::*;
use crate::contracts::ipc::{AppEvent, ErrorCode};
use crate::testing::{TempDir, serve};
use crate::window::Visits;

const NEWER: &str = "9.9.9";

/// 시험이 끝나면 저장소를 닫는다. Tauri의 앱은 제 상태(PathResolver) 안에 자기를 가리키는 손잡이를 두어, 시험이 끝나도 상태를 놓지 않는다.
/// 저장소가 열려 있으면 Windows에서는 시험 폴더를 지우지 못한다. 진짜 앱은 프로세스와 함께 끝나므로 상관없다.
struct TestApp(App<MockRuntime>);

impl Drop for TestApp {
    fn drop(&mut self) {
        self.0.state::<AppState>().close();
    }
}

impl std::ops::Deref for TestApp {
    type Target = App<MockRuntime>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

fn app(dir: &TempDir, endpoint: Option<&str>) -> TestApp {
    app_trusting("", dir, endpoint)
}

fn app_trusting(pubkey: &str, dir: &TempDir, endpoint: Option<&str>) -> TestApp {
    let mut context = mock_context(noop_assets());
    let endpoints: Vec<&str> = endpoint.into_iter().collect();
    let config = serde_json::json!({ "pubkey": pubkey, "requireSignedVersion": true, "endpoints": endpoints, "dangerousInsecureTransportProtocol": true });
    context.config_mut().plugins.0.insert("updater".to_owned(), config);
    let app = mock_builder().plugin(tauri_plugin_updater::Builder::new().build()).build(context).unwrap();
    app.manage(AppState::new(dir.path().join("a.db")));
    app.manage(Updates::default());
    app.manage(Visits::default());
    TestApp(app)
}

/// 설치 파일의 주소는 늘 404인 latest.json
fn release(version: &str, base: &str) -> String {
    let file = serde_json::json!({ "url": format!("{base}/missing"), "signature": "c2ln" });
    let names = ["windows-x86_64", "windows-aarch64", "darwin-aarch64", "darwin-x86_64", "linux-x86_64"];
    let platforms: serde_json::Map<String, serde_json::Value> = names.iter().map(|name| ((*name).to_owned(), file.clone())).collect();
    serde_json::json!({ "version": version, "platforms": platforms }).to_string()
}

fn block<T>(work: impl Future<Output = T>) -> T {
    tauri::async_runtime::block_on(work)
}

/// 내려받은 것처럼 넣어 둔다.
fn keep(app: &App<MockRuntime>) {
    let update = block(offered(app.handle())).unwrap().unwrap();
    app.state::<Updates>().slot.put(Downloaded { update, bytes: Arc::default() });
}

fn kept(app: &App<MockRuntime>) -> Option<String> {
    app.state::<Updates>().slot.get().map(|ready| ready.update.version)
}

#[test]
fn says_which_side_the_problem_is_on() {
    let missing_file = serve(|path, base| if path == "/latest.json" { (200, release(NEWER, base)) } else { (404, String::new()) });
    let not_found = serve(|_, _| (404, String::new()));
    let html = serve(|_, _| (200, "<html>로그인하세요</html>".to_owned()));
    for server in [missing_file, not_found, html] {
        let dir = TempDir::new();
        let app = app(&dir, Some(&format!("{server}/latest.json")));
        assert_eq!(block(check(app.handle())).unwrap_err().code, ErrorCode::UpdateUnavailable);
    }
}

#[test]
fn says_the_network_is_down_only_when_nothing_answers() {
    let dir = TempDir::new();
    // 포트 1에는 아무도 없다.
    let app = app(&dir, Some("http://127.0.0.1:1/latest.json"));
    let error = block(check(app.handle())).unwrap_err();
    // 인터넷은 되는데 업데이트 서버만 답하지 않을 때도 여기로 온다. 인터넷이 끊겼다고 잘라 말하지 않는다.
    assert_eq!((error.code, error.message.key.as_str()), (ErrorCode::NetworkDown, "error.update_server_unreachable"));
}

/// 응답의 앞부분만 보내고 멈추는 서버에서 받을 때의 오류. 시계는 시험이 돌린다. 진짜 시간을 재면 바쁜 PC에서는 앞부분이 오기 전에 시간이 다 될 수 있다.
fn stalled(sent: &'static str) -> AppError {
    const LIMIT: Duration = Duration::from_secs(60);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        std::io::Write::write_all(&mut stream, sent.as_bytes()).unwrap();
        // 받는 쪽이 끊을 때까지 이어 둔다. 끊는 모양은 시험의 결과와 상관없다.
        let _ = std::io::copy(&mut stream, &mut std::io::sink());
    });
    let ask = async {
        let request = reqwest::Client::builder().timeout(LIMIT).build()?.get(address);
        if sent.is_empty() {
            // 멈춘 시계는 기다릴 일만 남으면 다음 시각으로 건너뛴다.
            tokio::time::pause();
        }
        let answer = request.send().await?;
        tokio::time::pause();
        tokio::time::advance(LIMIT).await;
        answer.bytes().await
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    AppError::from(tauri_plugin_updater::Error::Reqwest(runtime.block_on(ask).unwrap_err()))
}

#[test]
fn a_slow_download_is_not_called_a_lost_connection() {
    // 플러그인이 한 번 물어야 reqwest가 쓸 암호 모듈이 준비된다.
    let dir = TempDir::new();
    block(check(app(&dir, Some("http://127.0.0.1:1/latest.json")).handle())).unwrap_err();
    assert_eq!(stalled("").message.key, "error.update_server_unreachable");
    assert_eq!(stalled("HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\nabc").message.key, "error.update_unavailable");
}

#[test]
fn keeps_the_download_when_the_same_version_is_offered_or_the_check_fails() {
    let dir = TempDir::new();
    let gone = Arc::new(AtomicBool::new(false));
    let is_gone = Arc::clone(&gone);
    let server = serve(move |_, base| if is_gone.load(Ordering::Relaxed) { (500, String::new()) } else { (200, release(NEWER, base)) });
    let app = app(&dir, Some(&server));
    keep(&app);
    block(look(app.handle())).unwrap();
    assert_eq!(kept(&app).as_deref(), Some(NEWER));

    gone.store(true, Ordering::Relaxed);
    assert!(block(look(app.handle())).is_err(), "확인하지 못한 것은 실패로 세어 곧 다시 본다");
    assert_eq!(block(check(app.handle())).unwrap().unwrap().version, NEWER);
}

#[test]
fn drops_a_version_the_publisher_took_back() {
    let dir = TempDir::new();
    let taken_back = Arc::new(AtomicBool::new(false));
    let is_taken_back = Arc::clone(&taken_back);
    let server = serve(move |_, base| (200, release(if is_taken_back.load(Ordering::Relaxed) { "0.0.0" } else { NEWER }, base)));
    let app = app(&dir, Some(&server));
    keep(&app);
    let heard = heard(&app, UpdateWithdrawn::NAME);
    taken_back.store(true, Ordering::Relaxed);
    assert_eq!(block(check(app.handle())), Ok(None));
    assert_eq!(kept(&app), None);
    assert_eq!(*heard.lock().unwrap(), [format!(r#"{{"version":"{NEWER}"}}"#)], "열린 화면도 안다");
    assert_eq!(install_with(app.handle(), |_| Ok(())).unwrap_err().message.key, "update.nothing_to_install");
}

#[test]
fn tells_the_screen_even_when_the_older_version_cannot_be_downloaded() {
    let dir = TempDir::new();
    let offered = Arc::new(StdMutex::new(NEWER));
    let now = Arc::clone(&offered);
    let server = serve(move |path, base| if path.ends_with("missing") { (404, String::new()) } else { (200, release(*now.lock().unwrap(), base)) });
    let app = app(&dir, Some(&server));
    keep(&app);
    let heard = heard(&app, UpdateWithdrawn::NAME);
    *offered.lock().unwrap() = "9.9.8";
    assert_eq!(block(check(app.handle())).unwrap_err().code, ErrorCode::UpdateUnavailable);
    assert_eq!(heard.lock().unwrap().len(), 1);
}

fn heard(app: &App<MockRuntime>, name: &str) -> Arc<StdMutex<Vec<String>>> {
    let heard = Arc::new(StdMutex::new(Vec::new()));
    let into = Arc::clone(&heard);
    app.listen_any(name, move |event| into.lock().unwrap().push(event.payload().to_owned()));
    heard
}

#[test]
fn says_an_install_is_already_running() {
    let dir = TempDir::new();
    let server = serve(|_, base| (200, release(NEWER, base)));
    let app = app(&dir, Some(&server));
    keep(&app);
    install_with(app.handle(), |_| {
        assert_eq!(install_with(app.handle(), |_| Ok(())).unwrap_err().message.key, "update.installing");
        Ok(())
    })
    .unwrap();
}

/// 버린 시험 키로 만들었다. 파일의 내용은 INSTALLER, 판은 NEWER다.
const INSTALLER: &str = "installer";
const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTL1JMTDk3ZjB0U2hHN3hZOUJKcVRIcldYV1BUbjlXeFV2UGwwQ3hBY3JPdUZCZHB0ZlU5RlF2QitHckVYOUdGMG5rNEdaT1I4RlJWZVpPSzRZc1QwWEdFNFpOYkM2QmdvPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3OTc3NjI0CWZpbGU6YS5iaW4JdmVyc2lvbjo5LjkuOQpqUGFCRkowR0pCUFNVZTFweHVGNHRzZzFVcDV1ai9GelhRTmxGNUlobFo0WjNwMUdjNzk4anM3eWI0YXJ4RnBMWnZoWjVUSExZcDA3NURxekliV0JDUT09Cg==";
const ITS_KEY: &str =
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDRBMkRGREVERkRCMjQ0QkYKUldTL1JMTDk3ZjB0U214a1h1NndRMHZkT3VnNDl4RjBOb0l1UVphS3VGalc1NDV4WkpzZWpVQXIK";
const OTHER_KEY: &str =
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IENDRjMyQzkzMjBEREYwQjkKUldTNThOMGdreXp6elAxZzJCWjJNcHg0ZXBSMmx1RWlUMWJaSE80NmZvM3A3Y0lBZlU2Q2xHVkIK";

#[test]
fn takes_only_files_signed_with_the_key_it_trusts() {
    let server = serve(|path, base| match path {
        "/latest.json" => (200, release(NEWER, base).replace("c2ln", SIGNATURE)),
        _ => (200, INSTALLER.to_owned()),
    });
    let checked = |pubkey: &str| {
        let dir = TempDir::new();
        let app = app_trusting(pubkey, &dir, Some(&format!("{server}/latest.json")));
        block(check(app.handle()))
    };
    assert_eq!(checked(ITS_KEY).unwrap().unwrap().version, NEWER);
    let refused = checked(OTHER_KEY).unwrap_err();
    assert_eq!((refused.code, refused.message.key.as_str()), (ErrorCode::UpdateUnavailable, "error.update_not_verified"));
}

#[test]
fn finds_out_why_the_server_refused() {
    let gone = serve(|_, _| (404, String::new()));
    // TLS 제공자는 플러그인이 처음 확인할 때 넣는다. 앱에서도 늘 확인한 뒤에 묻는다.
    let dir = TempDir::new();
    assert!(block(check(app(&dir, Some(&gone)).handle())).is_err());
    assert!(block(status(&gone)).starts_with("HTTP 404"));
    let nobody = block(status("http://127.0.0.1:1/latest.json"));
    assert!(nobody.contains("127.0.0.1:1") && nobody.matches(": ").count() >= 2, "까닭까지 적는다: {nobody}");
}

#[test]
fn installs_by_itself_only_once_and_only_before_a_window_was_opened() {
    let server = serve(|_, base| (200, release(NEWER, base)));
    let dir = TempDir::new();
    let first = app(&dir, Some(&server));
    assert_eq!(install_unseen_with(first.handle(), |_| Ok(())), Tried::Nothing, "받아 둔 것이 없다");
    keep(&first);
    assert_eq!(install_unseen_with(first.handle(), |_| Err(Error::InvalidUpdaterFormat)), Tried::Failed(()));

    let again = app(&dir, Some(&server));
    keep(&again);
    assert_eq!(install_unseen_with(again.handle(), |_| Ok(())), Tried::Nothing, "다시 켜져도 같은 판을 또 해 보지 않는다");
    assert_eq!(kept(&again).as_deref(), Some(NEWER), "끝낼 때 설치할 것은 남는다");

    let fresh = TempDir::new();
    let opened = app(&fresh, Some(&server));
    keep(&opened);
    opened.state::<Visits>().open_for_test();
    assert_eq!(install_unseen_with(opened.handle(), |_| Ok(())), Tried::Nothing, "창을 연 사람 앞에서 다시 켜지 않는다");
}

#[test]
fn remembers_a_quit_during_an_install_nobody_asked_for() {
    let server = serve(|_, base| (200, release(NEWER, base)));
    let dir = TempDir::new();
    let app = app(&dir, Some(&server));
    keep(&app);
    let asked = || app.state::<Updates>().quit_asked.load(Ordering::SeqCst);
    let tried = install_unseen_with(app.handle(), |_| {
        assert!(!asked());
        assert_eq!(install_quietly(app.handle()), Tried::Busy);
        Ok(())
    });
    assert_eq!(tried, Tried::Installed);
    assert!(asked(), "다시 켜지 않고 끝낸다");
}

#[test]
fn does_not_install_by_itself_when_it_cannot_note_the_version() {
    let server = serve(|_, base| (200, release(NEWER, base)));
    let dir = TempDir::new();
    fs::write(dir.path().join("a.db"), "not a database ".repeat(400)).unwrap();
    let app = app(&dir, Some(&server));
    keep(&app);
    assert_eq!(install_unseen_with(app.handle(), |_| Ok(())), Tried::Nothing);
}

#[test]
fn installs_even_when_the_saved_file_cannot_be_written() {
    let server = serve(|_, base| (200, release(NEWER, base)));
    let newer = |dir: &TempDir| {
        drop(Store::open(&dir.path().join("a.db")).unwrap());
        rusqlite::Connection::open(dir.path().join("a.db")).unwrap().pragma_update(None, "user_version", 99).unwrap();
    };
    let broken = |dir: &TempDir| fs::write(dir.path().join("a.db"), "not a database ".repeat(400)).unwrap();
    let nothing = |_: &TempDir| {};
    type Prepare<'a> = &'a dyn Fn(&TempDir);
    let cases: [(&str, Prepare<'_>); 3] = [("더 새 판", &newer), ("깨짐", &broken), ("가득 참", &nothing)];
    for (name, prepare) in cases {
        let dir = TempDir::new();
        prepare(&dir);
        let app = app(&dir, Some(&server));
        if name == "가득 참" {
            app.state::<AppState>().store().unwrap().fill_up();
        }
        assert!(app.state::<AppState>().store().and_then(|store| store.save_setting(SHOW_AFTER_UPDATE, &true)).is_err(), "{name}");
        keep(&app);

        let refused = install_with(app.handle(), |_| Err(tauri_plugin_updater::Error::InvalidUpdaterFormat));
        assert!(refused.is_err());
        assert_eq!(kept(&app).as_deref(), Some(NEWER), "{name}: 실패해도 남는다");

        let mut reached = false;
        install_with(app.handle(), |_| {
            reached = true;
            Ok(())
        })
        .unwrap();
        assert!(reached, "{name}");
    }
}

#[test]
fn installs_while_a_check_is_still_waiting_for_the_server() {
    let dir = TempDir::new();
    // 시험이 쥐고 있는 동안 서버가 답하지 않는다.
    let answers = Arc::new(StdMutex::new(()));
    let allowed = Arc::clone(&answers);
    let server = serve(move |_, base| {
        drop(allowed.lock().unwrap());
        (200, release(NEWER, base))
    });
    let app = app(&dir, Some(&server));
    keep(&app);
    let held_back = answers.lock().unwrap();
    let handle = app.handle().clone();
    let checking = tauri::async_runtime::spawn(async move { look(&handle).await });
    while app.state::<Updates>().checking.try_lock().is_ok() {
        std::thread::sleep(Duration::from_millis(5));
    }
    install_with(app.handle(), |_| Ok(())).unwrap();
    assert!(!checking.inner().is_finished(), "확인을 기다리지 않고 설치했다");
    drop(held_back);
    // 설치 파일이 없는 서버라서 내려받기는 실패한다. 답을 받고 끝나기만 하면 된다.
    drop(block(checking).unwrap());
}

#[test]
fn stops_looking_when_updates_are_not_set_up() {
    let dir = TempDir::new();
    let app = app(&dir, None);
    block(async { tokio::time::timeout(Duration::from_secs(5), watch(app.handle().clone(), true)).await }).unwrap();
}

#[test]
fn shows_the_window_once_after_a_clicked_update() {
    let dir = TempDir::new();
    let server = serve(|_, base| (200, release(NEWER, base)));
    let app = app(&dir, Some(&server));
    // 다음에 켜진 앱이 하는 대로 묻는다.
    let shows = || take_show_after_update(&*app.state::<AppState>().store().unwrap());
    let fail = || install_with(app.handle(), |_| Err(tauri_plugin_updater::Error::InvalidUpdaterFormat)).unwrap_err();
    assert!(!shows());

    keep(&app);
    // Windows에서는 설치 프로그램이 앱을 끝내므로 설치하기 전에 적혀 있어야 한다.
    let mut noted = false;
    install_with(app.handle(), |_| {
        noted = app.state::<AppState>().store().unwrap().setting(SHOW_AFTER_UPDATE).unwrap() == Some(true);
        Ok(())
    })
    .unwrap();
    assert!(noted && shows());
    assert!(!shows(), "한 번만 보인다");

    keep(&app);
    fail();
    assert!(!shows(), "설치하지 못했고 앱은 그대로 켜져 있다");
    app.state::<Updates>().cleaned_up.store(true, Ordering::Relaxed);
    fail();
    assert!(shows(), "트레이까지 정리한 앱은 곧 다시 켜진다");
}
