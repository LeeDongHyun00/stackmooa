//! 앱을 켠다. 창이 없어도 트레이와 함께 살아 있고, 끝내기를 눌러야 꺼진다.

use tauri::{AppHandle, Manager, RunEvent};

use crate::demo::Demo;
use crate::home::Feed;
use crate::state::{AppState, system_locale};
use crate::updates::Updates;
use crate::window::Visits;
use crate::{autostart, commands, dialog, logs, menu, settings, tray, updates, window};

/// 로그인할 때 운영체제가 켠 것이면 창을 열지 않는다.
const HIDDEN: &str = "--hidden";
const DB_FILE: &str = "stackmooa.db";

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let context = context();
    if let Some(folder) = logs::folder(&context.config().identifier) {
        logs::start(&folder);
    }
    let app = tauri::Builder::default()
        // 플러그인이 준비되는 동안에도 두 번째로 켠 앱의 신호가 올 수 있다.
        .manage(Visits::default())
        .manage(Updates::default())
        .manage(Feed::default())
        .manage(Demo::default())
        // 가장 먼저 넣어야 두 번째로 켠 앱이 아무것도 하지 않고 끝난다.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !is_hidden(&args) {
                window::show(app);
            }
        }))
        .plugin(tauri_plugin_autostart::Builder::new().arg(HIDDEN).build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::start::app_start,
            commands::settings::settings_set,
            commands::updates::update_check,
            commands::updates::update_install,
            commands::start::still_open_seen,
            commands::demo::demo_list,
            commands::demo::demo_start,
            commands::demo::demo_control,
            commands::demo::demo_stop,
            commands::home::home_subscribe,
            commands::home::target_detail,
            commands::findings::finding_fold,
            commands::findings::intent_answer,
            commands::ai::ai_preview,
            commands::links::link_open
        ])
        .on_window_event(window::on_event)
        .setup(|app| {
            start(app.handle()).unwrap_or_else(|error| give_up(&error));
            Ok(())
        })
        .build(context)
        .unwrap_or_else(|error| give_up(&error));
    app.run(on_run_event);
    Ok(())
}

/// 로그인할 때 켜지는 것은 조용해야 한다. 이미 켜져 있을 때도 그렇다.
fn is_hidden(args: &[String]) -> bool {
    args.iter().any(|arg| arg == HIDDEN)
}

#[expect(clippy::disallowed_macros, reason = "Tauri가 만든 코드 안에 eprintln!이 있다")]
fn context() -> tauri::Context {
    tauri::generate_context!()
}

/// 트레이도 창도 없으면 켜졌는지조차 알 수 없다. 말하고 끝낸다.
fn give_up(error: &tauri::Error) -> ! {
    log::error!("앱을 켜지 못했다: {error}");
    dialog::show(settings::locale_from(system_locale().as_deref()), dialog::NOT_STARTED);
    std::process::exit(1)
}

fn start(app: &AppHandle) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    autostart::leave_login_to_us();
    let state = AppState::new(app.path().app_local_data_dir()?.join(DB_FILE));
    let saved = state.settings();
    if let Err(error) = &saved {
        log::error!("저장된 자료를 열지 못했다: {error}");
    }
    let locale = state.settings_or_default().locale;
    app.manage(state);
    menu::set_locale(app, locale)?;
    tray::create(app, locale)?;
    // 개발판은 등록하지 않는다. 저장된 뜻을 읽지 못했으면 껐을 수도 있어 그대로 둔다.
    if !tauri::is_dev() && saved.is_ok_and(|settings| settings.autostart) {
        autostart::restore(app);
    }
    #[cfg(windows)]
    tauri::async_runtime::spawn(tray::follow_taskbar(app.clone()));
    let updated = app.state::<AppState>().store().is_ok_and(|store| updates::take_show_after_update(&store));
    let starts_hidden = !updated && is_hidden(&std::env::args().collect::<Vec<_>>());
    if starts_hidden {
        window::show_if_asked(app);
    } else {
        window::show(app);
    }
    tauri::async_runtime::spawn(updates::watch(app.clone(), starts_hidden));
    Ok(())
}

fn on_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        // 창이 모두 없어진 것이면(code가 없음) 계속 살아 있는다.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => window::show(app),
        // Cmd+Q와 Dock의 종료는 트레이의 끝내기를 거치지 않는다.
        #[cfg(target_os = "macos")]
        RunEvent::Exit => updates::install_before_exit(app),
        _ => {
            let _ = app;
        }
    }
}
