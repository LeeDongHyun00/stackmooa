//! 자동 업데이트(D-5). 켤 때와 하루에 한 번 확인해 받아 두고, 누르거나 앱을 끌 때 설치한다. 창 없이 켜진 직후에는 저절로 설치한다(watch.rs).
//! 서명은 받을 때와 설치할 때 updater 플러그인이 확인한다.

mod schedule;
mod slot;
#[cfg(test)]
mod tests;
mod watch;

pub use watch::watch;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::async_runtime::Mutex;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::contracts::ipc::{AppError, UpdateInfo, UpdateWithdrawn};
use crate::state::AppState;
use crate::store::Store;
use crate::{errors, events};
use schedule::Next;
use slot::{Slot, Tried};

const SHOW_AFTER_UPDATE: &str = "show_after_update";
/// 서버가 답하다 멈추면 다음 확인도 막힌다. 그래서 시간을 정해 둔다.
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// macOS가 앱을 끝내라고 할 때, 하던 설치를 기다리는 시간
#[cfg(target_os = "macos")]
const LAST_WAIT: Duration = Duration::from_secs(10);

#[derive(Clone)]
struct Downloaded {
    update: Update,
    bytes: Arc<Vec<u8>>,
}

#[derive(Default)]
pub struct Updates {
    slot: Slot<Downloaded>,
    /// 확인과 내려받기가 겹치지 않게 한다. 설치는 이것을 기다리지 않는다.
    checking: Mutex<()>,
    /// Windows에서 설치 프로그램을 띄우려고 트레이까지 정리했으면 참
    cleaned_up: AtomicBool,
    /// 끝내면서 설치하다 실패했으면 참
    gave_up: AtomicBool,
    /// 창 없이 켜진 뒤 저절로 설치하는 중이면 참
    unseen: AtomicBool,
    /// 저절로 설치하는 사이에 끝내기를 눌렀으면 참
    quit_asked: AtomicBool,
}

/// 새 판이 있으면 받아 두고 돌려준다. 확인하지 못해도 받아 둔 것이 있으면 그것을 돌려준다.
pub async fn check<R: Runtime>(app: &AppHandle<R>) -> Result<Option<UpdateInfo>, AppError> {
    let looked = look(app).await;
    let kept = app.state::<Updates>().slot.get().map(|ready| info(&ready.update));
    match looked {
        Err(error) if kept.is_none() => Err(error),
        _ => Ok(kept),
    }
}

/// 서버를 한 번 보고 받아 둔 것을 맞춘다. 받아 둔 것이 남아 있어도 확인하지 못했으면 실패다.
async fn look<R: Runtime>(app: &AppHandle<R>) -> Result<(), AppError> {
    let updates = app.state::<Updates>();
    let _one_at_a_time = updates.checking.lock().await;
    let offered = offered(app).await?;
    let kept = updates.slot.get().map(|ready| ready.update.version);
    let next = schedule::decide(kept.as_deref(), offered.as_ref().map(|update| update.version.as_str()));
    if let (Next::Drop | Next::DropAndDownload, Some(version)) = (&next, kept) {
        updates.slot.clear();
        events::send(app, &UpdateWithdrawn { version });
    }
    if let (Next::Download | Next::DropAndDownload, Some(update)) = (next, offered) {
        let newer = download(update).await?;
        let found = info(&newer.update);
        updates.slot.put(newer);
        events::send(app, &found);
    }
    Ok(())
}

async fn offered<R: Runtime>(app: &AppHandle<R>) -> Result<Option<Update>, AppError> {
    let hook = app.clone();
    let builder = app.updater_builder().timeout(CHECK_TIMEOUT).on_before_exit(move || {
        hook.state::<Updates>().cleaned_up.store(true, Ordering::Relaxed);
        watch::keep_an_opened_window(&hook);
        hook.cleanup_before_exit();
    });
    let found = builder.build().map_err(refused)?.check().await;
    if matches!(found, Err(Error::ReleaseNotFound)) {
        log_status(app).await;
    }
    found.map_err(refused)
}

/// 화면으로 가는 오류에는 문구만 있다. 원래 까닭은 앱 로그에 남긴다.
fn refused(error: Error) -> AppError {
    if !matches!(error, Error::EmptyEndpoints) {
        log::warn!("업데이트를 받지 못했다: {}", errors::reason(&error));
    }
    error.into()
}

/// 플러그인은 서버가 거절한 상태 코드를 버린다. 한 번 더 물어 코드만 적는다.
async fn log_status<R: Runtime>(app: &AppHandle<R>) {
    let config = app.config().plugins.0.get("updater").and_then(|updater| updater["endpoints"].as_array());
    // 주소의 {{target}} 같은 자리는 플러그인만 채운다. 그대로 물으면 다른 답이 온다.
    let whole = |endpoint: &&str| !endpoint.contains("{{");
    for endpoint in config.into_iter().flatten().filter_map(|one| one.as_str()).filter(whole) {
        log::warn!("업데이트 서버의 답: {}", status(endpoint).await);
    }
}

async fn status(endpoint: &str) -> String {
    let asked = async { reqwest::Client::builder().timeout(CHECK_TIMEOUT).build()?.get(endpoint).send().await }.await;
    asked.map_or_else(|error| errors::reason(&error), |answer| format!("HTTP {}", answer.status()))
}

async fn download(mut update: Update) -> Result<Downloaded, AppError> {
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    let bytes = update.download(|_, _| {}, || {}).await.map_err(refused)?;
    Ok(Downloaded { update, bytes: Arc::new(bytes) })
}

fn info(update: &Update) -> UpdateInfo {
    UpdateInfo { version: update.version.clone(), ready: true }
}

/// 설치하고 다시 켠다. Windows에서는 설치 프로그램이 앱을 끝내고 다시 켠다.
pub fn install<R: Runtime>(app: &AppHandle<R>) -> Result<(), AppError> {
    let done = install_with(app, |ready| ready.update.install(ready.bytes.as_slice()));
    // 트레이까지 정리했으면 실패해도 끝낼 길이 없다. 지금 판으로 다시 켠다.
    // 다른 쪽이 설치하는 중이면 그 설치를 끊지 않게 둔다.
    let is_elsewhere = done == Err(errors::already_installing());
    if done.is_ok() || !is_elsewhere && app.state::<Updates>().cleaned_up.load(Ordering::Relaxed) {
        app.restart();
    }
    done
}

fn install_with<R: Runtime>(app: &AppHandle<R>, run: impl FnOnce(&Downloaded) -> tauri_plugin_updater::Result<()>) -> Result<(), AppError> {
    // 로그인할 때 켜진 앱은 --hidden을 물려받는다. 사용자가 눌렀으니 다시 켜지면 창을 보여야 한다.
    let updates = app.state::<Updates>();
    let tried = updates.slot.install(|ready| {
        remember_to_show(app, true);
        run(ready)
    });
    match tried {
        Tried::Installed => Ok(()),
        Tried::Nothing => Err(errors::nothing_to_install()),
        Tried::Busy => Err(errors::already_installing()),
        Tried::Failed(error) => {
            log::error!("업데이트를 설치하지 못했다: {}", errors::reason(&error));
            // 트레이까지 정리했으면 곧 다시 켜진다. 그때도 누른 사람에게 창을 보여야 한다.
            if !updates.cleaned_up.load(Ordering::Relaxed) {
                remember_to_show(app, false);
            }
            Err(error.into())
        }
    }
}

/// 적지 못해도 설치는 이어 간다. 저장 파일이 고장 난 것을 고친 판일 수도 있다.
fn remember_to_show<R: Runtime>(app: &AppHandle<R>, show: bool) {
    let saved = app.state::<AppState>().store().and_then(|store| store.save_setting(SHOW_AFTER_UPDATE, &show));
    if let Err(error) = saved {
        log::warn!("업데이트 뒤에 창을 보이라고 적지 못했다: {error}");
    }
}

/// 받아 둔 업데이트가 있으면 설치하고 끝낸다. 다시 켜지는 않는다.
pub fn quit<R: Runtime>(app: &AppHandle<R>) {
    // 설치하는 중이면 그 일이 앱을 끝낸다. 실패하면 앱이 남아 다시 누를 수 있다.
    if install_quietly(app) != Tried::Busy {
        app.exit(0);
    }
}

/// 앱을 끝내는 길은 모두 여기를 거친다(트레이, Cmd+Q, Dock).
fn install_quietly<R: Runtime>(app: &AppHandle<R>) -> Tried<()> {
    let updates = app.state::<Updates>();
    // 저절로 설치하는 중이었으면 watch.rs가 이것을 보고 다시 켜지 않는다.
    updates.quit_asked.store(true, Ordering::SeqCst);
    // 끝내면서 한 번 실패했으면 앱이 꺼지는 길에 또 묻지 않는다.
    if updates.gave_up.load(Ordering::Relaxed) {
        return Tried::Nothing;
    }
    let report = |error| {
        log::error!("끝내면서 업데이트를 설치하지 못했다: {}", errors::reason(&error));
        updates.gave_up.store(true, Ordering::Relaxed);
    };
    updates.slot.install(|ready| ready.update.clone().restart_after_install(false).install(ready.bytes.as_slice())).report(report)
}

/// Cmd+Q와 Dock의 종료는 막을 수 없다. 앱을 바꿔 넣는 도중에 꺼지지 않게 잠깐만 기다린다.
#[cfg(target_os = "macos")]
pub fn install_before_exit<R: Runtime>(app: &AppHandle<R>) {
    let until = std::time::Instant::now() + LAST_WAIT;
    while install_quietly(app) == Tried::Busy && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// 사용자가 눌러 설치한 뒤 처음 켜진 것이면 참. 한 번만 참이다.
pub fn take_show_after_update(store: &Store) -> bool {
    let asked = store.setting::<bool>(SHOW_AFTER_UPDATE).ok().flatten() == Some(true);
    // 지우지 못하면 다음 로그인 때 창이 한 번 더 보일 뿐이다.
    asked && store.save_setting(SHOW_AFTER_UPDATE, &false).is_ok()
}
