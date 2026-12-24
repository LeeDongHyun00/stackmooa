//! 창이 부르는 명령. 계약은 contracts/commands.rs의 표에 있다.

use tauri::{AppHandle, Manager, State};

use crate::contracts::ipc::{AppError, AppStart, OpenScreen, Platform, Settings, SettingsChange, UpdateInfo};
use crate::state::AppState;
use crate::{autostart, menu, settings, still_open, tray, updates, window};

const PLATFORM: Platform = if cfg!(target_os = "macos") { Platform::Macos } else { Platform::Windows };

/// 자동 실행은 운영체제의 설정에서도 끌 수 있어 실제 상태를 보여 준다.
fn with_real_autostart(app: &AppHandle, settings: Settings) -> Settings {
    Settings { autostart: autostart::is_on(app), ..settings }
}

#[tauri::command]
pub async fn app_start(app: AppHandle, state: State<'_, AppState>) -> Result<AppStart, AppError> {
    let settings = with_real_autostart(&app, state.settings()?);
    let still_open_notice = still_open::is_waiting(&*state.store()?)?;
    Ok(AppStart { version: app.package_info().version.to_string(), platform: PLATFORM, settings, open: OpenScreen::Welcome, service: None, still_open_notice })
}

#[tauri::command]
pub async fn settings_set(app: AppHandle, state: State<'_, AppState>, change: SettingsChange) -> Result<Settings, AppError> {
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
fn show_change(app: &AppHandle, change: &SettingsChange, now: &Settings) {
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

#[tauri::command]
pub async fn still_open_seen(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(still_open::seen(&*state.store()?)?)
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<UpdateInfo>, AppError> {
    updates::check(&app).await
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), AppError> {
    updates::install(&app)
}

#[cfg(test)]
mod contract;

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::Value;

    use crate::COMMAND_NAMES;

    /// 창의 권한이 우리 명령과 이벤트 듣기, 창 버튼이 쓰는 것뿐인지 본다. 묶음 권한이 끼어들면 떨어진다.
    #[test]
    fn the_window_may_call_only_our_commands_listen_and_control_itself() {
        let file: Value = serde_json::from_str(include_str!("../../capabilities/main.json")).unwrap();
        let given: BTreeSet<String> = file["permissions"].as_array().unwrap().iter().map(|one| one.as_str().unwrap().to_owned()).collect();
        let ours = COMMAND_NAMES.iter().map(|name| format!("allow-{}", name.replace('_', "-")));
        let events = ["listen", "unlisten"].map(|name| format!("core:event:allow-{name}"));
        // 자기 창을 끌고, 줄이고, 키우고, 닫는 것까지만이다. 크기나 자리, 제목을 마음대로 바꾸지는 못한다.
        let controls = ["close", "internal-toggle-maximize", "is-maximized", "minimize", "start-dragging", "toggle-maximize"]
            .map(|name| format!("core:window:allow-{name}"));
        let wanted: BTreeSet<String> = ours.chain(events).chain(controls).collect();
        assert_eq!(given, wanted);
        assert_eq!(file["windows"], serde_json::json!(["main"]));
        assert!(file.get("remote").is_none(), "원격 주소에 IPC를 열지 않는다");
    }

    /// 로컬 주소를 허용하는 설정은 시험판에만 둔다.
    #[test]
    fn the_release_config_keeps_updates_and_the_window_closed() {
        let config: Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        for other in ["windows", "macos"] {
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tauri.{other}.conf.json"));
            assert!(!file.exists(), "운영체제별 설정은 이 검사를 비켜 간다: {}", file.display());
        }
        let updater = &config["plugins"]["updater"];
        let names = updater.as_object().unwrap().keys();
        assert!(names.into_iter().all(|name| !name.to_lowercase().contains("dangerous")));
        assert!(updater["endpoints"].as_array().unwrap().iter().all(|one| one.as_str().unwrap().starts_with("https://")));
        assert_eq!(updater["requireSignedVersion"], true);
        let release: Value = serde_json::from_str(include_str!("../../tauri.release.conf.json")).unwrap();
        assert_eq!(release["bundle"], serde_json::json!({ "createUpdaterArtifacts": true }));
        assert_eq!(release.as_object().unwrap().len(), 2, "배포할 때 덮어쓰는 것은 bundle뿐이다");
        assert!(config["bundle"]["resources"].to_string().contains("WantedSans-OFL.txt"), "글꼴의 라이선스 글을 함께 넣는다");
        assert_eq!(config["app"]["withGlobalTauri"], false);
        let csp = config["app"]["security"]["csp"].to_string();
        assert!(csp.contains("'none'") && !csp.contains("unsafe") && !csp.contains("https:"));
    }
}
