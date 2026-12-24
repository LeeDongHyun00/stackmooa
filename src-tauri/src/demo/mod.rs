//! Demo mode. The scenes are files in the app with every screen already worked out by the reference engine, so nothing is judged here.
//! What is pressed stays in memory: nothing is written to the database and nothing goes to the network.

mod playing;
mod pressed;
mod scenes;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Manager, Runtime};

use crate::contracts::common::TargetId;
use crate::contracts::demo::{DEMO_SERVICE_ID, DemoScenario, DemoStep, RecordingSize};
use crate::contracts::ipc::{AppError, DemoAction, DemoState, DemoSummary, FindingRef, Locale};
use crate::contracts::screen::{Answer, Finding, TargetDetail};
use crate::demo::playing::Playing;
use crate::home::Feed;
use crate::texts::Speech;
use crate::{errors, events, window};

/// The scene that is open now
#[derive(Clone, Default)]
pub struct Demo(Arc<Mutex<Stage>>);

#[derive(Default)]
struct Stage {
    playing: Option<Playing>,
    /// Counts every start and stop, so that a task that waited for the next step notices that it is no longer needed.
    run: u64,
    waiting: Option<JoinHandle<()>>,
}

pub struct Started {
    pub state: DemoState,
    /// The size of the window this scene is recorded in
    pub recording: Option<RecordingSize>,
}

pub fn list() -> Result<Vec<DemoSummary>, AppError> {
    let summary = |scene: DemoScenario| DemoSummary { id: scene.id, title: scene.title, summary: scene.summary, duration_ms: scene.duration_ms };
    Ok(scenes::all()?.into_iter().map(summary).collect())
}

/// Opens a scene and plays it from its first step. The scene before it, and what was pressed there, is gone.
pub fn start<R: Runtime>(app: &AppHandle<R>, scenario_id: &str) -> Result<Started, AppError> {
    let scene = scenes::find(scenario_id)?;
    let recording = scene.recording.clone();
    let playing = Playing::start(scene, Instant::now())?;
    let demo = app.state::<Demo>();
    let mut stage = demo.stage();
    stage.playing = Some(playing);
    let state = stage.changed(app).ok_or_else(errors::internal)?;
    Ok(Started { state, recording })
}

pub fn control<R: Runtime>(app: &AppHandle<R>, action: DemoAction) -> Result<DemoState, AppError> {
    let demo = app.state::<Demo>();
    let mut stage = demo.stage();
    let playing = stage.playing.as_mut().ok_or_else(errors::not_found)?;
    let now = Instant::now();
    match action {
        DemoAction::Play => playing.play(now),
        DemoAction::Pause => pause_at(playing, now),
        DemoAction::Restart => playing.restart(now),
    }
    stage.changed(app).ok_or_else(errors::internal)
}

/// Nobody is looking. It stays where it is until someone presses play.
pub fn pause<R: Runtime>(app: &AppHandle<R>) {
    let demo = app.state::<Demo>();
    let mut stage = demo.stage();
    if let Some(playing) = stage.playing.as_mut().filter(|playing| playing.is_playing()) {
        pause_at(playing, Instant::now());
        stage.changed(app);
    }
}

/// A step that is due but not shown yet comes first. Otherwise the bar would stand behind it with the words of the step before.
fn pause_at(playing: &mut Playing, now: Instant) {
    playing.follow(now);
    playing.pause(now);
}

/// Ends the demo and forgets what was pressed.
pub fn stop<R: Runtime>(app: &AppHandle<R>) {
    let demo = app.state::<Demo>();
    let mut stage = demo.stage();
    stage.playing = None;
    stage.next_run();
    app.state::<Feed>().forget(DEMO_SERVICE_ID);
}

pub fn fold<R: Runtime>(app: &AppHandle<R>, which: &FindingRef, folded: bool) -> Result<Finding, AppError> {
    press(app, &which.service_id, |playing, step| playing.pressed.fold(step, which, folded))
}

pub fn answer<R: Runtime>(app: &AppHandle<R>, which: &FindingRef, keys: &[String], answer: Option<Answer>) -> Result<Finding, AppError> {
    press(app, &which.service_id, |playing, step| playing.pressed.answer(step, which, keys, answer))
}

pub fn detail<R: Runtime>(app: &AppHandle<R>, service_id: &str, target: &TargetId) -> Result<TargetDetail, AppError> {
    let demo = app.state::<Demo>();
    let mut stage = demo.stage();
    let playing = stage.of(service_id)?;
    playing.pressed.detail_of(playing.step(), target)
}

/// The finding as it looks now, and the words to talk about it with the names of its places
pub fn finding<R: Runtime>(app: &AppHandle<R>, which: &FindingRef, locale: Locale) -> Result<(Finding, Speech), AppError> {
    let demo = app.state::<Demo>();
    let mut stage = demo.stage();
    let playing = stage.of(&which.service_id)?;
    let shown = &playing.step().expected;
    let (groups, nodes) = (shown.groups.iter().map(|one| (one.id.0.as_str(), &one.label)), shown.nodes.iter().map(|one| (one.id.0.as_str(), &one.label)));
    let speech = Speech::new(locale, groups.chain(nodes));
    Ok((playing.pressed.finding(playing.step(), which)?, speech))
}

/// Pressing changes only the screen, not where the scene is.
fn press<R: Runtime>(
    app: &AppHandle<R>,
    service_id: &str,
    work: impl FnOnce(&mut Playing, &DemoStep) -> Result<Finding, AppError>,
) -> Result<Finding, AppError> {
    let demo = app.state::<Demo>();
    let mut stage = demo.stage();
    let playing = stage.of(service_id)?;
    let step = playing.step().clone();
    let finding = work(playing, &step)?;
    show(app, playing, Instant::now());
    Ok(finding)
}

/// The event goes first: it tells the window to expect a picture. One that got lost on the way is then asked for again.
fn show<R: Runtime>(app: &AppHandle<R>, playing: &Playing, now: Instant) -> DemoState {
    let state = playing.state(now);
    events::send(app, &state);
    app.state::<Feed>().publish(DEMO_SERVICE_ID, playing.pressed.screen_of(playing.step()));
    state
}

impl Demo {
    fn stage(&self) -> MutexGuard<'_, Stage> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Stage {
    fn of(&mut self, service_id: &str) -> Result<&mut Playing, AppError> {
        self.playing.as_mut().filter(|_| service_id == DEMO_SERVICE_ID).ok_or_else(errors::not_found)
    }

    /// Whoever waited for a step of the run before need not wait any longer.
    fn next_run(&mut self) {
        self.run += 1;
        if let Some(waiting) = self.waiting.take() {
            waiting.abort();
        }
    }

    /// Shows where the scene is now, and waits for its next step if it runs. The events are the only thing the window goes by, so that
    /// an answer that arrives late cannot take it back to an older state.
    fn changed<R: Runtime>(&mut self, app: &AppHandle<R>) -> Option<DemoState> {
        self.next_run();
        let playing = self.playing.as_ref()?;
        let state = show(app, playing, Instant::now());
        if playing.is_playing() {
            self.waiting = Some(tauri::async_runtime::spawn(play_on(app.clone(), self.run)));
        }
        Some(state)
    }
}

/// Follows one run of a scene from step to step. Each step is taken on the main thread, where the presses are handled too. Sent from
/// another thread, an event could be overtaken by the one of a pause that came after it.
async fn play_on<R: Runtime>(app: AppHandle<R>, run: u64) {
    while let Some(wait) = window::on_main(&app, move |app| next_step(app, run)).await.flatten() {
        tokio::time::sleep(wait).await;
    }
}

/// Shows the step that is due and says how long the next one takes. None if the scene is over, paused or no longer this run.
fn next_step<R: Runtime>(app: &AppHandle<R>, run: u64) -> Option<Duration> {
    let demo = app.state::<Demo>();
    let mut stage = demo.stage();
    if stage.run != run {
        return None;
    }
    let playing = stage.playing.as_mut()?;
    let now = Instant::now();
    if playing.follow(now) {
        show(app, playing, now);
    }
    playing.next_in(now)
}

#[cfg(test)]
pub mod tests {
    use std::path::Path;
    use std::sync::mpsc::{Receiver, channel};

    use serde_json::{Value, json};
    use tauri::Listener;
    use tauri::ipc::{Channel, InvokeResponseBody};
    use tauri::test::{MockRuntime, mock_app};

    use super::*;
    use crate::contracts::ipc::{AppEvent, ErrorCode};
    use crate::contracts::screen::HomeSnapshot;

    pub fn scenes() -> Vec<DemoScenario> {
        scenes::all().unwrap()
    }

    pub fn first_screen() -> HomeSnapshot {
        pressed::Pressed::default().screen_of(&scenes::find("normal").unwrap().steps[0])
    }

    fn app() -> tauri::App<MockRuntime> {
        let app = mock_app();
        app.manage(Feed::default());
        app.manage(Demo::default());
        app
    }

    /// The screens a window gets
    fn window(app: &AppHandle<MockRuntime>) -> Receiver<Value> {
        let (sender, receiver) = channel();
        let window = Channel::new(move |body| {
            let InvokeResponseBody::Json(json) = body else { panic!("not JSON") };
            sender.send(serde_json::from_str(&json).unwrap()).unwrap();
            Ok(())
        });
        app.state::<Feed>().subscribe(DEMO_SERVICE_ID, window).unwrap();
        receiver
    }

    fn events(app: &AppHandle<MockRuntime>) -> Receiver<DemoState> {
        let (sender, receiver) = channel();
        app.listen_any(DemoState::NAME, move |event| sender.send(serde_json::from_str(event.payload()).unwrap()).unwrap());
        receiver
    }

    fn pause_risk(step: usize) -> FindingRef {
        let finding = scenes::find("pause-risk").unwrap().steps[step].expected.findings[0].clone();
        FindingRef { service_id: DEMO_SERVICE_ID.to_owned(), finding_id: finding.id, opened_at: finding.started_at }
    }

    /// 1 and 1.0 are the same number.
    fn plain(value: &Value) -> Value {
        match value {
            Value::Number(number) => json!(number.as_f64()),
            Value::Array(items) => items.iter().map(plain).collect(),
            Value::Object(fields) => fields.iter().map(|(key, item)| (key.clone(), plain(item))).collect(),
            other => other.clone(),
        }
    }

    #[test]
    fn the_window_gets_the_first_step_exactly_as_the_file_says() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/stage1/demo/normal.json");
        let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let app = app();
        let state = start(app.handle(), "normal").unwrap().state;

        let step = &file["steps"][0];
        let mut wanted = step["expected"].clone();
        let fields = wanted.as_object_mut().unwrap();
        fields.remove("touched");
        fields.remove("details");
        fields.insert("schemaVersion".to_owned(), json!(1));
        fields.insert("mode".to_owned(), json!("demo"));
        fields.insert("asOf".to_owned(), step["asOf"].clone());
        assert_eq!(plain(&window(app.handle()).try_recv().unwrap()), plain(&wanted));
        assert_eq!((state.id.as_str(), state.playing), ("normal", true));
        assert_eq!(json!(state.caption), step["caption"]);
    }

    #[test]
    fn an_unknown_scene_is_not_found_and_leaves_the_screen_alone() {
        let app = app();
        start(app.handle(), "normal").unwrap();
        for id in ["", "nothing", "../normal", "NORMAL"] {
            assert_eq!(start(app.handle(), id).err().unwrap().code, ErrorCode::NotFound, "{id}");
            assert_eq!(window(app.handle()).try_recv().unwrap(), json!(first_screen()), "{id}");
            assert_eq!(control(app.handle(), DemoAction::Pause).unwrap().id, "normal");
        }
    }

    #[test]
    fn lists_only_scenes_that_can_be_started() {
        let app = app();
        for one in list().unwrap() {
            let started = start(app.handle(), &one.id).unwrap();
            assert_eq!(started.state.id, one.id);
            assert_eq!(started.recording.is_some(), one.id == "recording");
        }
    }

    #[test]
    fn a_running_scene_moves_on_by_itself_and_tells_the_window() {
        let app = app();
        let events = events(app.handle());
        start(app.handle(), "normal").unwrap();
        let screens = window(app.handle());
        let second = scenes::find("normal").unwrap().steps[1].clone();
        {
            // Just before the second step, so that the test need not wait for it
            let demo = app.state::<Demo>();
            let mut stage = demo.stage();
            let (now, playing) = (Instant::now(), stage.playing.as_mut().unwrap());
            playing.pause(now.checked_add(Duration::from_millis(u64::from(second.at_ms) - 50)).unwrap());
            playing.play(now);
            stage.changed(app.handle());
        }
        let wait = Duration::from_secs(10);
        let moved = std::iter::repeat_with(|| events.recv_timeout(wait).unwrap()).find(|state| state.caption == second.caption).unwrap();
        assert!(moved.playing && moved.at_ms >= second.at_ms);
        let shown = std::iter::repeat_with(|| screens.recv_timeout(wait).unwrap()).find(|screen| screen["asOf"] == json!(second.as_of));
        assert!(shown.is_some());
    }

    #[test]
    fn a_hidden_window_pauses_the_scene_and_a_run_that_ended_moves_nothing() {
        let app = app();
        start(app.handle(), "normal").unwrap();
        let old = app.state::<Demo>().stage().run;
        let events = events(app.handle());
        pause(app.handle());
        pause(app.handle());
        assert!(!events.try_recv().unwrap().playing);
        assert!(events.try_recv().is_err(), "a paused scene has nothing new to say");
        assert_ne!(app.state::<Demo>().stage().run, old);
        assert!(control(app.handle(), DemoAction::Play).unwrap().playing, "it goes on when someone presses play");
        assert!(next_step(app.handle(), old).is_none(), "a run that ended takes no step of the one after it");
    }

    #[test]
    fn a_pause_shows_the_step_that_was_due() {
        let scene = scenes::find("normal").unwrap();
        let (now, second) = (Instant::now(), scene.steps[1].clone());
        let mut playing = Playing::start(scene, now).unwrap();
        let late = now.checked_add(Duration::from_millis(u64::from(second.at_ms) + 20)).unwrap();
        pause_at(&mut playing, late);
        assert_eq!((playing.state(late).caption, playing.is_playing()), (second.caption, false));
    }

    /// The window asks again if no picture comes after the event. So every new picture needs one, and the event has to come first.
    #[test]
    fn every_new_picture_is_announced_before_it_is_sent() {
        let app = app();
        let has_picture = |app: &AppHandle<MockRuntime>| app.state::<Feed>().subscribe(DEMO_SERVICE_ID, Channel::new(|_| Ok(()))).is_ok();
        let (sender, had_picture) = channel();
        let handle = app.handle().clone();
        app.listen_any(DemoState::NAME, move |_| sender.send(has_picture(&handle)).unwrap());
        let next = |app: &AppHandle<MockRuntime>| {
            let run = {
                let demo = app.state::<Demo>();
                let mut stage = demo.stage();
                let (now, due, run) = (Instant::now(), scenes::find("pause-risk").unwrap().steps[1].at_ms, stage.run);
                let playing = stage.playing.as_mut().unwrap();
                playing.pause(now.checked_add(Duration::from_millis(due.into())).unwrap());
                playing.play(now);
                run
            };
            next_step(app, run);
        };
        type Change = fn(&AppHandle<MockRuntime>);
        let changes: [(&str, Change); 5] = [
            ("start", |app| drop(start(app, "pause-risk").unwrap())),
            ("press", |app| drop(fold(app, &pause_risk(0), true).unwrap())),
            ("pause", |app| drop(control(app, DemoAction::Pause).unwrap())),
            ("restart", |app| drop(control(app, DemoAction::Restart).unwrap())),
            ("next step", next),
        ];
        for (name, change) in changes {
            app.state::<Feed>().forget(DEMO_SERVICE_ID);
            change(app.handle());
            assert_eq!(had_picture.try_iter().collect::<Vec<_>>(), [false], "{name}");
            assert!(has_picture(app.handle()), "{name}");
        }
    }

    #[test]
    fn stopping_ends_everything() {
        let app = app();
        start(app.handle(), "pause-risk").unwrap();
        stop(app.handle());
        assert!(app.state::<Feed>().subscribe(DEMO_SERVICE_ID, Channel::new(|_| Ok(()))).is_err());
        for action in [DemoAction::Play, DemoAction::Pause, DemoAction::Restart] {
            assert_eq!(control(app.handle(), action).unwrap_err().code, ErrorCode::NotFound);
        }
        assert_eq!(fold(app.handle(), &pause_risk(0), true).unwrap_err().code, ErrorCode::NotFound);
        pause(app.handle());
        stop(app.handle());
    }

    #[test]
    fn a_press_shows_on_the_screen_and_is_gone_after_a_restart_or_a_new_start() {
        let app = app();
        let is_folded = |app: &AppHandle<MockRuntime>| window(app).try_recv().unwrap()["findings"][0]["foldedAt"].is_string();
        let again: [fn(&AppHandle<MockRuntime>); 2] = [|app| drop(control(app, DemoAction::Restart).unwrap()), |app| drop(start(app, "pause-risk").unwrap())];
        start(app.handle(), "pause-risk").unwrap();
        for again in again {
            assert!(!is_folded(app.handle()));
            assert!(fold(app.handle(), &pause_risk(0), true).unwrap().folded_at.is_some());
            assert!(is_folded(app.handle()));
            control(app.handle(), DemoAction::Pause).unwrap();
            assert!(is_folded(app.handle()), "a pause keeps it");
            again(app.handle());
        }
        assert!(!is_folded(app.handle()));
    }

    #[test]
    fn answers_only_for_its_own_service() {
        let app = app();
        start(app.handle(), "pause-risk").unwrap();
        let other = FindingRef { service_id: "other".to_owned(), ..pause_risk(0) };
        let target = scenes::find("pause-risk").unwrap().steps[0].expected.details[0].target.clone();
        assert!(detail(app.handle(), DEMO_SERVICE_ID, &target).is_ok());
        assert_eq!(detail(app.handle(), "other", &target).unwrap_err().code, ErrorCode::NotFound);
        assert_eq!(fold(app.handle(), &other, true).unwrap_err().code, ErrorCode::NotFound);
        assert_eq!(answer(app.handle(), &other, &[], None).unwrap_err().code, ErrorCode::NotFound);
        assert_eq!(finding(app.handle(), &other, Locale::En).err().unwrap().code, ErrorCode::NotFound);
        assert!(finding(app.handle(), &pause_risk(0), Locale::En).is_ok());
    }

    /// DM-4, and "nothing written" of the plan. Whoever needs one of these here has to come past this test.
    #[test]
    fn the_demo_uses_neither_the_network_nor_the_database() {
        for file in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/demo")).unwrap() {
            let path = file.unwrap().path();
            let source = std::fs::read_to_string(&path).unwrap();
            let code = source.split("#[cfg(test)]").next().unwrap();
            for word in
                ["reqwest", "std::net", "tokio::net", "crate::updates", "crate::link", "crate::store", "crate::settings", "AppState", "rusqlite", "std::fs"]
            {
                assert!(!code.contains(word), "{} uses {word}", path.display());
            }
        }
    }
}
