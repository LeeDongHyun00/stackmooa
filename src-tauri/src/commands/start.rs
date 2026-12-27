//! 앱을 켤 때 화면이 묻는 것

use tauri::{AppHandle, Runtime, State};

use crate::commands::settings::with_real_autostart;
use crate::contracts::ipc::{AppError, AppStart, OpenScreen, Platform};
use crate::state::AppState;
use crate::{demo, still_open, window};

const PLATFORM: Platform = if cfg!(target_os = "macos") { Platform::Macos } else { Platform::Windows };

/// 서비스가 있으면 홈에서 시작한다. 앞의 화면이 틀어 둔 데모가 남아 있으면 끝낸다.
#[tauri::command]
pub async fn app_start<R: Runtime>(app: AppHandle<R>, state: State<'_, AppState>) -> Result<AppStart, AppError> {
    demo::stop(&app);
    window::end_recording(&app);
    let settings = with_real_autostart(&app, state.settings()?);
    let store = state.store()?;
    let still_open_notice = still_open::is_waiting(&store)?;
    let service = store.service()?;
    let open = if service.is_some() { OpenScreen::Home } else { OpenScreen::Welcome };
    Ok(AppStart { version: app.package_info().version.to_string(), platform: PLATFORM, settings, open, service, still_open_notice })
}

#[tauri::command]
pub async fn still_open_seen(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(still_open::seen(&*state.store()?)?)
}
