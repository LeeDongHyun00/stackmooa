//! Demo mode. The scenes are files in the app with every screen already worked out by the reference engine, so nothing is judged here.

mod scenes;

use crate::contracts::SchemaVersion;
use crate::contracts::demo::{DEMO_SERVICE_ID, DemoScenario, DemoStep};
use crate::contracts::ingest::SourceKind;
use crate::contracts::ipc::{AppError, DemoState, DemoSummary};
use crate::contracts::screen::HomeSnapshot;
use crate::errors;
use crate::home::Feed;

pub fn list() -> Result<Vec<DemoSummary>, AppError> {
    let summary = |scene: DemoScenario| DemoSummary { id: scene.id, title: scene.title, summary: scene.summary, duration_ms: scene.duration_ms };
    Ok(scenes::all()?.into_iter().map(summary).collect())
}

/// Shows the first step. Playing on from there comes with the player.
pub fn start(feed: &Feed, scenario_id: &str) -> Result<DemoState, AppError> {
    let scene = scenes::find(scenario_id)?;
    let Some(step) = scene.steps.into_iter().next() else {
        log::error!("the demo {} has no steps", scene.id);
        return Err(errors::internal());
    };
    let state = DemoState { id: scene.id, playing: false, at_ms: step.at_ms, caption: step.caption.clone() };
    feed.publish(DEMO_SERVICE_ID, screen_of(step));
    Ok(state)
}

/// Ends the demo. Stopping what is not running is fine.
pub fn stop(feed: &Feed) {
    feed.forget(DEMO_SERVICE_ID);
}

/// The screen of a step on which nothing was pressed.
fn screen_of(step: DemoStep) -> HomeSnapshot {
    let shown = step.expected;
    HomeSnapshot {
        schema_version: SchemaVersion,
        mode: SourceKind::Demo,
        as_of: step.as_of,
        headline: shown.headline,
        groups: shown.groups,
        nodes: shown.nodes,
        edges: shown.edges,
        flows: shown.flows,
        states: shown.states,
        findings: shown.findings,
        timeline: shown.timeline,
        glance: shown.glance,
        monitor: shown.monitor,
    }
}

#[cfg(test)]
pub mod tests {
    use std::sync::mpsc;

    use serde_json::{Value, json};
    use tauri::ipc::{Channel, InvokeResponseBody};

    use super::*;
    use crate::contracts::ipc::ErrorCode;

    pub fn first_screen() -> HomeSnapshot {
        screen_of(scenes::find("normal").unwrap().steps.remove(0))
    }

    fn file(name: &str) -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../docs/stage1/demo/{name}.json"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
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
        let feed = Feed::default();
        let state = start(&feed, "normal").unwrap();
        let (sender, receiver) = mpsc::channel();
        let window = Channel::new(move |body| {
            let InvokeResponseBody::Json(json) = body else { panic!("not JSON") };
            sender.send(serde_json::from_str::<Value>(&json).unwrap()).unwrap();
            Ok(())
        });
        feed.subscribe(DEMO_SERVICE_ID, window).unwrap();

        let step = &file("normal")["steps"][0];
        let mut wanted = step["expected"].clone();
        let fields = wanted.as_object_mut().unwrap();
        fields.remove("touched");
        fields.remove("details");
        fields.insert("schemaVersion".to_owned(), json!(1));
        fields.insert("mode".to_owned(), json!("demo"));
        fields.insert("asOf".to_owned(), step["asOf"].clone());
        assert_eq!(plain(&receiver.try_recv().unwrap()), plain(&wanted));
        assert_eq!((state.id.as_str(), state.playing, state.at_ms), ("normal", false, 0));
        assert_eq!(json!(state.caption), step["caption"]);
    }

    #[test]
    fn an_unknown_scene_is_not_found_and_leaves_the_screen_alone() {
        let feed = Feed::default();
        let (sender, receiver) = mpsc::channel();
        start(&feed, "normal").unwrap();
        for id in ["", "nothing", "../normal", "NORMAL"] {
            assert_eq!(start(&feed, id).unwrap_err().code, ErrorCode::NotFound, "{id}");
            let sender = sender.clone();
            let window = Channel::new(move |body| {
                sender.send(body.deserialize::<HomeSnapshot>().unwrap()).unwrap();
                Ok(())
            });
            feed.subscribe(DEMO_SERVICE_ID, window).unwrap();
            assert_eq!(json!(receiver.try_recv().unwrap()), json!(first_screen()), "{id}");
        }
    }

    #[test]
    fn lists_only_scenes_that_can_be_started() {
        let list = list().unwrap();
        assert!(list.iter().any(|one| one.id == "normal"));
        for one in list {
            assert_eq!(start(&Feed::default(), &one.id).unwrap().id, one.id);
        }
    }
}
