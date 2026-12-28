//! 설정을 바꾸고, 바꾼 것을 트레이와 창에 바로 보인다.

use tauri::{AppHandle, Manager, Runtime, State};

use crate::contracts::ipc::{AppError, Settings, SettingsChange};
#[cfg(windows)]
use crate::edge;
use crate::state::AppState;
use crate::{autostart, menu, settings, tray, window};

/// 자동 실행은 운영체제의 설정에서도 끌 수 있어 실제 상태를 보여 준다.
pub fn with_real_autostart<R: Runtime>(app: &AppHandle<R>, settings: Settings) -> Settings {
    // The same for the small window: it may have failed to start, and on macOS there is none.
    #[cfg(windows)]
    let has_edge = edge::is_there();
    #[cfg(not(windows))]
    let has_edge = false;
    Settings { autostart: autostart::is_on(app), edge_window: settings.edge_window && has_edge, ..settings }
}

#[tauri::command]
pub async fn settings_set<R: Runtime>(app: AppHandle<R>, state: State<'_, AppState>, change: SettingsChange) -> Result<Settings, AppError> {
    // 켤 때는 등록한 뒤에, 끌 때는 지우기 전에 적는다. 도중에 실패해도 끈 것을 다음에 되살리지 않는다.
    if change.autostart == Some(true) {
        autostart::set(&app, true)?;
    }
    settings::save(&*state.store()?, &change)?;
    if change.autostart == Some(false) {
        autostart::set(&app, false)?;
    }
    let now = state.settings()?;
    show_change(&app, &change, &now);
    Ok(with_real_autostart(&app, now))
}

/// 값은 이미 저장했다. 트레이나 창에 바로 보이지 못해도 다시 켜면 맞으므로, 저장하지 못했다고 답하지 않고 로그에만 적는다.
fn show_change<R: Runtime>(app: &AppHandle<R>, change: &SettingsChange, now: &Settings) {
    #[cfg(windows)]
    {
        edge::follow_settings();
        // Whoever switches it on wants to see it, also after it has ended.
        if change.edge_window == Some(true) {
            edge::start(app);
        }
    }
    if change.locale.is_some()
        && let Err(error) = tray::set_locale(app, now.locale).and_then(|()| menu::set_locale(app, now.locale))
    {
        log::warn!("트레이와 메뉴의 언어를 바꾸지 못했다: {error}");
    }
    if let (Some(theme), Some(window)) = (change.theme, app.get_webview_window(window::LABEL)) {
        match window.set_theme(window::native_theme(theme)).and_then(|()| window.theme()) {
            Ok(shown) => window::color_behind(app, shown),
            Err(error) => log::warn!("창의 밝기를 바꾸지 못했다: {error}"),
        }
    }
}
