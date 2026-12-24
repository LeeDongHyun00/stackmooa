//! 앱을 켤 때 화면이 묻는 것

use tauri::{AppHandle, Runtime, State};

use crate::commands::settings::with_real_autostart;
use crate::contracts::ipc::{AppError, AppStart, OpenScreen, Platform};
use crate::state::AppState;
use crate::still_open;

const PLATFORM: Platform = if cfg!(target_os = "macos") { Platform::Macos } else { Platform::Windows };

#[tauri::command]
pub async fn app_start<R: Runtime>(app: AppHandle<R>, state: State<'_, AppState>) -> Result<AppStart, AppError> {
    let settings = with_real_autostart(&app, state.settings()?);
    let still_open_notice = still_open::is_waiting(&*state.store()?)?;
    Ok(AppStart { version: app.package_info().version.to_string(), platform: PLATFORM, settings, open: OpenScreen::Welcome, service: None, still_open_notice })
}

#[tauri::command]
pub async fn still_open_seen(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(still_open::seen(&*state.store()?)?)
}
