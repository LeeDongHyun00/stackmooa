//! 앱이 켜져 있는 동안 새 판을 보고, 로그인할 때 창 없이 켜졌으면 받자마자 설치한다.
//! 끝내기를 누르지 않고 컴퓨터를 끄는 사람은 "끝낼 때 설치"를 만나지 못한다. Windows는 끄는 동안 설치할 시간도 주지 않는다.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime};

use tauri::{AppHandle, Manager, Runtime};

use super::slot::Tried;
use super::{Downloaded, Updates, look, remember_to_show, schedule};
use crate::contracts::ipc::ErrorCode;
use crate::errors;
use crate::state::AppState;
use crate::store::StoreError;
use crate::window::Visits;

/// 저절로 설치해 본 판. 다시 켜졌는데 여전히 옛 판이면 같은 판을 또 설치하지 않는다.
const TRIED_UNSEEN: &str = "update_tried_unseen";
const LOOK_EVERY: Duration = Duration::from_secs(60);

/// 업데이트 주소가 없는 판이면 되풀이하지 않는다.
pub async fn watch<R: Runtime>(app: AppHandle<R>, started_hidden: bool) {
    let mut is_fresh = started_hidden;
    let mut failures = 0;
    loop {
        failures = match look(&app).await {
            Ok(()) => {
                // 지켜보기 시작한 뒤에는 멋대로 다시 켜지 않는다. 그래서 처음 확인된 때 한 번뿐이다.
                if std::mem::take(&mut is_fresh) {
                    install_unseen(&app);
                }
                0
            }
            Err(error) if error.code == ErrorCode::NotFound => return,
            Err(_) => failures + 1,
        };
        rest(schedule::wait(failures)).await;
    }
}

async fn rest(wait: Duration) {
    let (awake, since) = (Instant::now(), SystemTime::now());
    while !schedule::is_due(wait, awake.elapsed(), since, SystemTime::now()) {
        tokio::time::sleep(LOOK_EVERY).await;
    }
}

fn install_unseen<R: Runtime>(app: &AppHandle<R>) {
    let updates = app.state::<Updates>();
    // Windows에서는 진행 막대가 보인다. 조용한 모드(/S)는 실패해도 말이 없고 앱을 다시 켜지도 않아 감시가 꺼진 것을 아무도 모른다.
    let tried = install_unseen_with(app, |ready| ready.update.install(ready.bytes.as_slice()));
    if matches!(tried, Tried::Installed | Tried::Failed(())) && updates.quit_asked.load(Ordering::SeqCst) {
        app.exit(0);
    } else if tried == Tried::Installed || tried == Tried::Failed(()) && updates.cleaned_up.load(Ordering::Relaxed) {
        keep_an_opened_window(app);
        app.restart();
    }
}

pub(super) fn install_unseen_with<R: Runtime>(app: &AppHandle<R>, run: impl FnOnce(&Downloaded) -> tauri_plugin_updater::Result<()>) -> Tried<()> {
    let updates = app.state::<Updates>();
    let Some(ready) = updates.slot.get() else { return Tried::Nothing };
    if app.state::<Visits>().was_opened() || !can_replace_quietly() || !is_first_try(app, &ready.update.version) {
        return Tried::Nothing;
    }
    updates.unseen.store(true, Ordering::Relaxed);
    let report = |error| log::error!("창 없이 켜진 뒤 업데이트를 설치하지 못했다: {}", errors::reason(&error));
    let tried = updates.slot.install(run).report(report);
    if !updates.cleaned_up.load(Ordering::Relaxed) && tried != Tried::Installed {
        updates.unseen.store(false, Ordering::Relaxed);
    }
    tried
}

/// 판 번호를 먼저 적는다. 적지 못하면 되풀이를 막을 수 없으므로 설치하지 않는다.
fn is_first_try<R: Runtime>(app: &AppHandle<R>, version: &str) -> bool {
    let noted = app.state::<AppState>().store().and_then(|store| {
        if store.setting::<String>(TRIED_UNSEEN)?.as_deref() == Some(version) {
            return Ok(false);
        }
        store.save_setting(TRIED_UNSEEN, &version)?;
        Ok::<bool, StoreError>(true)
    });
    noted.unwrap_or_else(|error| {
        log::warn!("설치해 볼 판을 적지 못해 저절로 설치하지 않는다: {error}");
        false
    })
}

/// 저절로 설치하는 사이에 사용자가 창을 열었으면 다시 켜진 뒤에도 창을 보인다.
pub(super) fn keep_an_opened_window<R: Runtime>(app: &AppHandle<R>) {
    if app.state::<Updates>().unseen.load(Ordering::Relaxed) && app.state::<Visits>().was_opened() {
        remember_to_show(app, true);
    }
}

/// macOS에서 관리자 암호를 물어야 하는 자리면 저절로 설치하지 않는다. 로그인하자마자 까닭 모를 암호 창이 뜬다.
#[cfg(target_os = "macos")]
fn can_replace_quietly() -> bool {
    use std::os::unix::fs::MetadataExt;
    let is_ours = |bundle: &std::path::Path| {
        let owner = |path: &std::path::Path| path.metadata().map(|found| found.uid()).ok();
        let home = std::env::home_dir().and_then(|home| owner(&home));
        let probe = bundle.with_file_name(format!(".stackmooa-{}", std::process::id()));
        let is_writable = std::fs::create_dir(&probe).and_then(|()| std::fs::remove_dir(&probe)).is_ok();
        home.is_some() && owner(bundle) == home && is_writable
    };
    // StackMooa.app/Contents/MacOS/stackmooa
    std::env::current_exe().is_ok_and(|exe| exe.ancestors().nth(3).is_some_and(is_ours))
}

#[cfg(not(target_os = "macos"))]
fn can_replace_quietly() -> bool {
    true
}
