//! 앱을 켠다. 창이 없어도 트레이와 함께 살아 있고, 끝내기를 눌러야 꺼진다.

use tauri::{AppHandle, Builder, Manager, RunEvent, Runtime};

use crate::collect::{RightNow, keep_reading};
use crate::connect::{Connections, keep_house};
use crate::demo::Demo;
#[cfg(windows)]
use crate::edge;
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
    let builder = tauri::Builder::default()
        // 가장 먼저 넣어야 두 번째로 켠 앱이 아무것도 하지 않고 끝난다.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !is_hidden(&args) {
                window::show(app);
            }
        }));
    let app = set_up(builder)
        .setup(|app| {
            start(app.handle()).unwrap_or_else(|error| give_up(&error));
            Ok(())
        })
        .build(context)
        .unwrap_or_else(|error| give_up(&error));
    app.run(on_run_event);
    Ok(())
}

/// 앱과 시험이 함께 쓰는 것: 들고 있는 상태, 플러그인, 창이 부르는 명령, 창의 이벤트. 가짜 런타임은 창의 이벤트를 보내지 않으므로, 그것을 잇는 줄은 글자로만 확인한다.
fn set_up<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder
        // 플러그인이 준비되는 동안에도 두 번째로 켠 앱의 신호가 올 수 있다.
        .manage(Visits::default())
        .manage(Updates::default())
        .manage(Feed::default())
        .manage(RightNow::default())
        .manage(Demo::default())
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
            commands::life::life_today,
            commands::home::target_detail,
            commands::findings::finding_fold,
            commands::findings::intent_answer,
            commands::ai::ai_preview,
            commands::links::link_open,
            commands::connections::connection_check,
            commands::connections::connection_save,
            commands::connections::connection_replace,
            commands::connections::connection_list,
            commands::connections::connection_remove,
            commands::services::service_candidates,
            commands::services::service_create,
            commands::services::service_add,
            commands::services::service_remove,
            commands::services::service_settings_get,
            commands::services::service_settings_set,
            commands::coverage::coverage_list,
            commands::coverage::coverage_recheck,
            commands::coverage::blind_spot_list
        ])
        .on_window_event(window::on_event)
}

/// 로그인할 때 켜지는 것은 조용해야 한다. 이미 켜져 있을 때도 그렇다.
fn is_hidden(args: &[String]) -> bool {
    args.iter().any(|arg| arg == HIDDEN)
}

#[expect(clippy::disallowed_macros, reason = "Tauri가 만든 코드 안에 eprintln!이 있다")]
fn context<R: Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

/// 트레이도 창도 없으면 켜졌는지조차 알 수 없다. 말하고 끝낸다.
fn give_up(error: &tauri::Error) -> ! {
    log::error!("앱을 켜지 못했다: {error}");
    dialog::show(settings::locale_from(system_locale().as_deref()), dialog::NOT_STARTED);
    std::process::exit(1)
}

fn start<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    autostart::leave_login_to_us();
    let state = AppState::new(app.path().app_local_data_dir()?.join(DB_FILE));
    if let Err(error) = state.settings() {
        log::error!("저장된 자료를 열지 못했다: {error}");
    }
    let (locale, wants_autostart) = (state.settings_or_default().locale, state.wants_autostart());
    app.manage(state);
    app.manage(Connections::new(&app.config().identifier));
    menu::set_locale(app, locale)?;
    tray::create(app, locale)?;
    // 개발판은 등록하지 않는다.
    if !tauri::is_dev() && wants_autostart {
        autostart::restore(app);
    }
    #[cfg(windows)]
    tauri::async_runtime::spawn(tray::follow_taskbar(app.clone()));
    #[cfg(windows)]
    edge::start(app);
    let updated = app.state::<AppState>().store().is_ok_and(|store| updates::take_show_after_update(&store));
    let starts_hidden = !updated && is_hidden(&std::env::args().collect::<Vec<_>>());
    if starts_hidden {
        window::show_if_asked(app);
    } else {
        window::show(app);
    }
    tauri::async_runtime::spawn(updates::watch(app.clone(), starts_hidden));
    tauri::async_runtime::spawn(keep_house(app.clone()));
    tauri::async_runtime::spawn(keep_reading(app.clone()));
    Ok(())
}

fn on_run_event<R: Runtime>(app: &AppHandle<R>, event: RunEvent) {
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

#[cfg(test)]
mod tests {
    //! Real calls through Tauri: the same state, handler and permissions as in the app. Only the runtime is a stand-in.

    use std::sync::mpsc::{Receiver, channel};
    use std::thread::{ThreadId, current, sleep};
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};
    use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponse, InvokeResponseBody};
    use tauri::test::{INVOKE_KEY, MockRuntime, mock_builder};
    use tauri::webview::InvokeRequest;
    use tauri::{App, Listener, PhysicalPosition, PhysicalRect, PhysicalSize, WebviewWindow, WebviewWindowBuilder, WindowEvent};

    use tauri::Manager;

    use super::{context, set_up};
    use crate::connect::Connections;
    use crate::demo::tests::{first_screen, scenes};
    use crate::home::Feed;
    use crate::shape::{Remembered, Screen};
    use crate::state::AppState;
    use crate::testing::TempDir;
    use crate::window::{self, Visits};

    type Answer = Result<Value, Value>;

    fn opened() -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
        let (app, window, _) = opened_with_pictures();
        (app, window)
    }

    /// Also hands over what arrives at the channel of the window, by its number.
    fn opened_with_pictures() -> (App<MockRuntime>, WebviewWindow<MockRuntime>, Receiver<(u32, Value)>) {
        let (sender, pictures) = channel();
        let catch = move |_: &tauri::Webview<MockRuntime>, channel: CallbackFn, _: usize, body: &InvokeResponseBody| {
            let InvokeResponseBody::Json(json) = body else { panic!("not JSON") };
            drop(sender.send((channel.0, serde_json::from_str(json).unwrap())));
            true
        };
        let app = set_up(mock_builder().channel_interceptor(catch)).build(context()).unwrap();
        let window = WebviewWindowBuilder::new(&app, window::LABEL, tauri::WebviewUrl::default()).build().unwrap();
        (app, window, pictures)
    }

    /// The answer, and the thread that gave it
    fn send(window: &WebviewWindow<MockRuntime>, command: &str, args: Value) -> Receiver<(Answer, ThreadId)> {
        let (sender, receiver) = channel();
        let request = InvokeRequest {
            cmd: command.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: window.url().unwrap(),
            body: InvokeBody::Json(args),
            headers: tauri::http::HeaderMap::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        };
        let respond = move |_: tauri::Webview<MockRuntime>, _: String, response: InvokeResponse, _: CallbackFn, _: CallbackFn| {
            let answer = match response {
                InvokeResponse::Ok(InvokeResponseBody::Json(json)) => Ok(serde_json::from_str(&json).unwrap()),
                InvokeResponse::Ok(InvokeResponseBody::Raw(_)) => panic!("not JSON"),
                InvokeResponse::Err(error) => Err(error.0),
            };
            sender.send((answer, current().id())).unwrap();
        };
        window.as_ref().clone().on_message(request, Box::new(respond));
        receiver
    }

    fn call(window: &WebviewWindow<MockRuntime>, command: &str, args: Value) -> Answer {
        send(window, command, args).recv().unwrap().0
    }

    fn start(window: &WebviewWindow<MockRuntime>) -> Answer {
        call(window, "demo_start", json!({ "scenarioId": "normal", "recording": false }))
    }

    fn subscribe(window: &WebviewWindow<MockRuntime>) -> Answer {
        call(window, "home_subscribe", json!({ "serviceId": "demo", "updates": "__CHANNEL__:7" }))
    }

    fn code(answer: &Answer) -> &str {
        answer.as_ref().unwrap_err()["code"].as_str().unwrap_or("refused before it reached the command")
    }

    #[test]
    fn the_window_opens_the_demo_listens_to_it_and_ends_it() {
        let (_app, window, pictures) = opened_with_pictures();
        assert_eq!(code(&subscribe(&window)), "not_found", "nothing is shown before the start");
        let state = start(&window).unwrap();
        assert_eq!((&state["id"], &state["atMs"]), (&json!("normal"), &json!(0)));
        assert_eq!(subscribe(&window), Ok(Value::Null));
        assert_eq!(
            pictures.try_recv().unwrap(),
            (7, json!({ "picture": state["picture"], "snapshot": first_screen(), "hasUnreadable": false })),
            "the first picture arrives at the channel of the window"
        );
        let (sender, states) = std::sync::mpsc::channel();
        window.listen("demo-state", move |event| drop(sender.send(serde_json::from_str::<Value>(event.payload()).unwrap())));
        assert_eq!(subscribe(&window), Ok(Value::Null), "a window that missed a picture asks again");
        assert_eq!(states.try_recv().unwrap()["picture"], state["picture"], "the state may have got lost instead");
        assert_eq!(pictures.try_recv().unwrap().1["snapshot"], json!(first_screen()));
        assert_eq!(call(&window, "demo_stop", json!({})), Ok(Value::Null));
        assert_eq!(code(&subscribe(&window)), "not_found", "nothing is left after the end");
        assert!(call(&window, "demo_list", json!({})).unwrap().as_array().is_some_and(|list| !list.is_empty()));
    }

    /// An async command would answer from another thread, and two of them could overtake each other: a late stop would end a newer demo.
    #[test]
    fn starting_stopping_and_listening_happen_in_the_order_of_the_calls() {
        let (_app, window) = opened();
        for (command, args) in [
            ("demo_start", json!({ "scenarioId": "normal", "recording": false })),
            ("home_subscribe", json!({ "serviceId": "demo", "updates": "__CHANNEL__:7" })),
            ("demo_control", json!({ "action": "pause" })),
            ("demo_stop", json!({})),
        ] {
            let (answer, thread) = send(&window, command, args).recv().unwrap();
            assert!(answer.is_ok(), "{command}: {answer:?}");
            assert_eq!(thread, current().id(), "{command} ran somewhere else and has no fixed order");
        }
        // Nothing plays any more, so these refuse. Where they ran is what counts.
        let press = json!({ "serviceId": "demo", "findingId": "a", "openedAt": "2026-01-01T00:00:00Z", "folded": true, "subjectKeys": ["a"], "answer": null });
        for command in ["finding_fold", "intent_answer"] {
            let (answer, thread) = send(&window, command, press.clone()).recv().unwrap();
            assert_eq!((code(&answer), thread), ("not_found", current().id()), "{command}");
        }
    }

    #[test]
    fn what_the_window_presses_reaches_the_scene_that_plays() {
        let dir = TempDir::new();
        let (app, window) = opened();
        app.manage(AppState::new(dir.path().join("stackmooa.db")));
        let step = scenes().into_iter().find(|scene| scene.id == "pause-risk").unwrap().steps.swap_remove(0).expected;
        let (finding, place) = (&step.findings[0], &step.details[0].target);
        let which = json!({ "serviceId": "demo", "findingId": finding.id, "openedAt": finding.started_at });
        let with = |more: Value| Value::Object(which.as_object().unwrap().clone().into_iter().chain(more.as_object().unwrap().clone()).collect());
        call(&window, "demo_start", json!({ "scenarioId": "pause-risk", "recording": false })).unwrap();

        assert_eq!(call(&window, "demo_control", json!({ "action": "pause" })).unwrap()["playing"], false);
        assert_eq!(call(&window, "target_detail", json!({ "serviceId": "demo", "target": place })).unwrap()["target"], json!(place));
        let folded = |folded: bool| call(&window, "finding_fold", with(json!({ "folded": folded }))).unwrap()["foldedAt"].is_string();
        assert!(folded(true) && !folded(false));
        let no_question = call(&window, "intent_answer", with(json!({ "subjectKeys": ["a"], "answer": null })));
        assert_eq!(code(&no_question), "invalid_input");
        let preview = call(&window, "ai_preview", with(json!({ "question": null, "logSampleIds": [] }))).unwrap();
        assert!(preview["text"].as_str().is_some_and(|text| !text.is_empty()));
        let asked = |question: String| call(&window, "ai_preview", with(json!({ "question": question, "logSampleIds": [] })));
        assert!(asked("왜".repeat(4000)).is_ok(), "the limit counts characters, not bytes");
        assert_eq!(code(&asked("왜".repeat(4001))), "invalid_input");
        let with_logs = call(&window, "ai_preview", with(json!({ "question": null, "logSampleIds": [1] })));
        assert_eq!(code(&with_logs), "not_found", "the demo has no logs");
        let [in_korean, in_english] = ["ko", "en"].map(|locale| {
            call(&window, "settings_set", json!({ "change": { "locale": locale } })).unwrap();
            call(&window, "ai_preview", with(json!({ "question": null, "logSampleIds": [] }))).unwrap()["text"].clone()
        });
        assert_ne!(in_korean, in_english, "it is written in the language of the window");
        assert_eq!(code(&call(&window, "link_open", json!({ "url": "https://example.com" }))), "invalid_input");
        app.state::<AppState>().close();
    }

    #[test]
    fn a_problem_of_the_own_service_can_be_written_down_for_an_ai_as_the_window_shows_it() {
        let dir = TempDir::new();
        let (app, window) = opened();
        app.manage(AppState::new(dir.path().join("stackmooa.db")));
        let shop = crate::contracts::ipc::ServiceSummary { id: "shop".to_owned(), name: "Shop".to_owned() };
        app.state::<AppState>().store().unwrap().create_service(&shop, &[], 1).unwrap();
        let step = scenes().into_iter().find(|scene| scene.id == "deploy-regression").unwrap().steps.swap_remove(3).expected;
        let (mut screen, finding) = (first_screen(), step.findings[0].clone());
        screen.findings = step.findings;
        app.state::<Feed>().publish("shop", screen);
        let asked = |service: &str, id: &str, at: &str| {
            let args = json!({ "serviceId": service, "findingId": id, "openedAt": at, "question": "mina@example.com 도 그래요", "logSampleIds": [] });
            call(&window, "ai_preview", args)
        };

        let preview = asked("shop", &finding.id, &finding.started_at.0).unwrap();
        let text = preview["text"].as_str().unwrap();
        assert!(text.ends_with("[이메일] 도 그래요") && !text.contains("mina@"), "{text}");
        assert!(!text.contains("@r"), "places have their names: {text}");
        assert_eq!(preview["masked"], json!([{ "kind": "email", "count": 1 }]));
        for (service, id, at) in
            [("other", finding.id.as_str(), finding.started_at.0.as_str()), ("shop", "a", &finding.started_at.0), ("shop", &finding.id, "2026-01-01T00:00:00Z")]
        {
            assert_eq!(code(&asked(service, id, at)), "not_found", "{service} {id} {at}");
        }
        app.state::<AppState>().close();
    }

    /// The ID of a project says whose service it is. Nobody who can't tell the IDs may write a text.
    #[test]
    fn no_text_for_an_ai_holds_the_id_of_a_project() {
        use crate::contracts::ingest::Provider;
        use crate::contracts::ipc::{ConnectionStatus, ExpirySource, ServiceSummary};
        use crate::store::{NewProject, StoredConnection, run_test_sql};
        const ID: &str = "abcdefghijklmnopqrst";
        let dir = TempDir::new();
        let (app, window) = opened();
        app.manage(AppState::new(dir.path().join("stackmooa.db")));
        let store = app.state::<AppState>().store().unwrap();
        let connection = StoredConnection {
            id: "c".to_owned(),
            provider: Provider::Supabase,
            secret_ref: "s".to_owned(),
            status: ConnectionStatus::Ok,
            expires_ms: None,
            expiry_source: ExpirySource::User,
            created_ms: 1,
        };
        store.add_connection(&connection, &[]).unwrap();
        let project = NewProject {
            id: "p".to_owned(),
            connection_id: "c".to_owned(),
            provider: Provider::Supabase,
            provider_id: ID.to_owned(),
            name: "Shop".to_owned(),
            region: None,
            organization: None,
        };
        store.create_service(&ServiceSummary { id: "shop".to_owned(), name: "Shop".to_owned() }, &[project], 1).unwrap();
        let findings = scenes().into_iter().find(|scene| scene.id == "deploy-regression").unwrap().steps.swap_remove(3).expected.findings;
        let finding = findings[0].clone();
        app.state::<Feed>().publish("shop", crate::contracts::screen::HomeSnapshot { findings, ..first_screen() });
        let args =
            json!({ "serviceId": "shop", "findingId": finding.id, "openedAt": finding.started_at, "question": format!("{ID} 만 그래요"), "logSampleIds": [] });

        let text = call(&window, "ai_preview", args.clone()).unwrap()["text"].as_str().unwrap().to_owned();
        assert!(!text.contains(ID) && text.ends_with("\n\nr1 만 그래요"), "{text}");
        run_test_sql(&store, "ALTER TABLE resource RENAME TO gone");
        let refused = call(&window, "ai_preview", args);
        assert!(refused.is_err() && !format!("{refused:?}").contains(ID), "{refused:?}");
        app.state::<AppState>().close();
    }

    fn on_a_screen(width: u32, height: u32) -> Remembered {
        let screen = Screen(PhysicalRect { position: PhysicalPosition::new(0, 0), size: PhysicalSize::new(width, height) });
        Remembered { position: PhysicalPosition::new(150, 80), size: PhysicalSize::new(1100, 760), screens: vec![screen], ..Remembered::default() }
    }

    /// The person puts the window there, and the app hears of it.
    fn put(window: &WebviewWindow<MockRuntime>, shape: &Remembered) {
        *window.state::<Visits>().shape.lock().unwrap() = shape.clone();
        window::on_event(&window.as_ref().window(), &WindowEvent::Resized(shape.size));
    }

    fn shape(window: &WebviewWindow<MockRuntime>) -> Remembered {
        window.state::<Visits>().shape.lock().unwrap().clone()
    }

    /// The window gets its size in steps of a tenth of a second.
    fn wait_until(window: &WebviewWindow<MockRuntime>, is_there: impl Fn(&Remembered) -> bool) {
        let until = Instant::now() + Duration::from_secs(5);
        while !is_there(&shape(window)) && Instant::now() < until {
            sleep(Duration::from_millis(10));
        }
        assert!(is_there(&shape(window)));
    }

    #[test]
    fn a_recording_gives_the_window_its_size_and_every_way_out_gives_the_old_place_back() {
        let normal = on_a_screen(1920, 1032);
        let maximized = Remembered { is_maximized: true, ..normal.clone() };
        // The size the app opens with, in a corner: the play bar would stay outside the picture.
        let in_a_corner = Remembered { position: PhysicalPosition::new(900, 400), size: PhysicalSize::new(1280, 800), ..normal.clone() };
        for (command, args) in [
            ("demo_start", json!({ "scenarioId": "normal", "recording": false })),
            ("demo_start", json!({ "scenarioId": "recording", "recording": false })),
            ("demo_stop", json!({})),
            ("app_start", json!({})),
        ] {
            for before in [&normal, &maximized, &in_a_corner] {
                let dir = TempDir::new();
                let (app, window) = opened();
                app.manage(AppState::new(dir.path().join("stackmooa.db")));
                put(&window, &normal);
                put(&window, before);
                let state = call(&window, "demo_start", json!({ "scenarioId": "recording", "recording": true })).unwrap();
                assert_eq!(state["tooSmallFor"], Value::Null);
                wait_until(&window, |now| now.size == PhysicalSize::new(1280, 800) && now.position == PhysicalPosition::new(320, 116));
                let recording = shape(&window);
                assert_eq!((recording.position, recording.is_maximized), (PhysicalPosition::new(320, 116), false), "in the middle");
                window::on_event(&window.as_ref().window(), &WindowEvent::Resized(recording.size));

                call(&window, command, args.clone()).unwrap();
                assert_eq!(shape(&window).place(), before.place(), "{command} {args}");
                app.state::<AppState>().close();
            }
        }
    }

    #[test]
    fn a_window_changes_only_for_a_recording_that_was_asked_for_and_fits() {
        for (scene, recording, screen, too_small_for) in [
            ("recording", false, (1920, 1032), Value::Null),
            ("normal", true, (1920, 1032), Value::Null),
            ("recording", true, (1280, 672), json!({ "width": 1280, "height": 800 })),
        ] {
            let (_app, window) = opened();
            let before = on_a_screen(screen.0, screen.1);
            put(&window, &before);
            let state = call(&window, "demo_start", json!({ "scenarioId": scene, "recording": recording })).unwrap();
            assert_eq!(state["tooSmallFor"], too_small_for, "{scene} {recording}");
            sleep(Duration::from_millis(250));
            assert_eq!(shape(&window).place(), before.place(), "{scene} {recording}");
        }
    }

    #[test]
    fn a_page_that_loads_again_ends_the_demo_of_the_page_before() {
        let dir = TempDir::new();
        let (app, window) = opened();
        app.manage(AppState::new(dir.path().join("stackmooa.db")));
        start(&window).unwrap();
        assert_eq!(subscribe(&window), Ok(Value::Null));
        call(&window, "app_start", json!({})).unwrap();
        assert_eq!(code(&subscribe(&window)), "not_found");
        assert_eq!(code(&call(&window, "demo_control", json!({ "action": "play" }))), "not_found");
        app.state::<AppState>().close();
    }

    /// The mock runtime sends no window events, so this only reads that `set_up` hands them on.
    #[test]
    fn the_events_of_the_window_reach_their_handler() {
        let code = include_str!("app.rs").split("#[cfg(test)]\nmod tests").next().unwrap().replace('\r', "");
        let set_up = code.split_once("fn set_up").unwrap().1.split_once("\n}").unwrap().0;
        assert!(set_up.contains("\n        .on_window_event(window::on_event)"));
    }

    #[test]
    fn a_key_goes_in_once_and_an_answer_never_holds_it() {
        let dir = TempDir::new();
        let (app, window) = opened();
        app.manage(AppState::new(dir.path().join("stackmooa.db")));
        app.manage(Connections::new("io.example.app"));
        let refused = call(&window, "connection_check", json!({ "provider": "supabase", "token": "sb_secret_made_up" }));
        assert_eq!(code(&refused), "invalid_input");
        assert!(!refused.unwrap_err().to_string().contains("made_up"));
        assert_eq!(call(&window, "connection_list", json!({})), Ok(json!([])));
        assert_eq!(code(&call(&window, "connection_save", json!({ "checkId": "a", "expiresAt": null }))), "not_found");
        assert_eq!(code(&call(&window, "coverage_list", json!({ "serviceId": "a" }))), "not_found");
        assert_eq!(code(&call(&window, "service_settings_set", json!({ "serviceId": "a", "change": { "mainDomain": null } }))), "not_found");
        assert!(call(&window, "blind_spot_list", json!({})).unwrap().as_array().is_some_and(|list| !list.is_empty()));

        assert_eq!(call(&window, "app_start", json!({})).unwrap()["open"], "welcome");
        let shop = crate::contracts::ipc::ServiceSummary { id: "s".to_owned(), name: "Shop".to_owned() };
        app.state::<AppState>().store().unwrap().create_service(&shop, &[], 1).unwrap();
        let start = call(&window, "app_start", json!({})).unwrap();
        assert_eq!((&start["open"], &start["service"]["name"]), (&json!("home"), &json!("Shop")));
        app.state::<AppState>().close();
    }

    #[test]
    fn a_window_that_is_gone_ends_the_demo() {
        let (_app, window) = opened();
        start(&window).unwrap();
        subscribe(&window).unwrap();
        window::on_event(&window.as_ref().window(), &WindowEvent::Focused(false));
        assert_eq!(subscribe(&window), Ok(Value::Null), "only its end counts");
        window::on_event(&window.as_ref().window(), &WindowEvent::Destroyed);
        assert_eq!(code(&subscribe(&window)), "not_found");
        assert_eq!(code(&call(&window, "demo_control", json!({ "action": "play" }))), "not_found", "the scene does not play on");
        assert_eq!(start(&window).unwrap()["id"], "normal", "a new window can open it again");
    }
}
