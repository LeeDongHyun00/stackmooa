//! One judgement of a real service from end to end. What the screen says is compared with the model in rules/model.rs; here is what only
//! the app has: a service nobody read yet, a restart, and how much of the timeline goes with the screen.

use std::path::Path;

use serde_json::{Value, json};

use super::{JudgeError, Judgement, Moment, judge};
use crate::contracts::screen::{FindingEventKind, HomeSnapshot, TimelineKind, Tone};
use crate::store::{Incoming, Store, add_test_service, iso};
use crate::testing::TempDir;

const SERVICE: &str = "service-1";
const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;
/// 2026-12-15T06:00:00Z
const NOON: i64 = 1_797_314_400_000;
const FUNCTIONS: &str = "functions@r1";

fn open(dir: &TempDir) -> Store {
    let store = Store::open(&file(dir.path())).unwrap();
    add_test_service(&store, SERVICE);
    store
}

fn file(folder: &Path) -> std::path::PathBuf {
    folder.join("stackmooa.db")
}

fn take(store: &Store, now: i64, items: Value) {
    let batch = json!({ "schemaVersion": 1, "source": { "kind": "live", "collector": "test" }, "sentAt": iso(now).unwrap(), "items": items });
    store.take_in(Incoming { service_id: SERVICE.to_owned(), batch: serde_json::from_value(batch).unwrap(), progress: None }, now).unwrap();
}

fn at(now: i64) -> Moment {
    Moment { now, day_start: NOON - NOON.rem_euclid(DAY), starting: false }
}

fn screen(store: &Store, now: i64) -> HomeSnapshot {
    let Judgement { home, given_up } = judge(store, SERVICE, at(now)).unwrap();
    assert!(given_up.is_empty());
    home
}

/// A project whose functions were called.
fn project(now: i64) -> Value {
    json!({ "type": "topology", "collector": "vercel.deployment_detail", "group": { "id": "vercel@r1", "provider": "vercel", "label": { "text": "shop" } }, "asOf": iso(now).unwrap(),
        "complete": true, "places": [{ "kind": "vercel.functions", "firstSeenAt": iso(NOON - DAY).unwrap(), "lastSeenAt": iso(now).unwrap() }], "calls": [] })
}

fn deployment(id: &str, at: i64) -> Value {
    json!({ "type": "event", "id": id, "kind": "deployment.live", "sourceId": id, "at": iso(at).unwrap(), "endAt": iso(at).unwrap(), "target": "site@r1",
        "itemId": null, "severity": "info", "confidence": "confirmed", "message": { "key": "event.deployment.live" } })
}

/// The minutes of an hour before `now`, with this many failures in each.
fn requests(now: i64, failed: f64) -> [Value; 2] {
    let series = |metric: &str, value: f64| {
        json!({ "type": "metric", "metric": metric, "target": FUNCTIONS, "start": iso(now - 60 * MINUTE).unwrap(), "stepSec": 60, "values": vec![value; 60],
            "quality": "measured" })
    };
    [series("http.requests", 20.0), series("http.server_errors", failed)]
}

#[test]
fn a_service_that_is_not_there_is_not_judged() {
    let dir = TempDir::new();
    let store = Store::open(&file(dir.path())).unwrap();
    assert!(matches!(judge(&store, SERVICE, at(NOON)), Err(JudgeError::UnknownService)));
    add_test_service(&store, SERVICE);
    assert!(matches!(judge(&store, "another", at(NOON)), Err(JudgeError::UnknownService)));
    assert!(judge(&store, SERVICE, at(NOON)).is_ok());
}

#[test]
fn what_nobody_read_yet_is_never_called_fine() {
    let dir = TempDir::new();
    let store = open(&dir);
    assert_ne!(screen(&store, NOON).headline.tone, Tone::Calm, "nothing at all was read");
    take(&store, NOON, json!([project(NOON)]));

    let home = screen(&store, NOON);

    assert_eq!(home.headline.tone, Tone::Unknown);
    assert!(home.findings.is_empty());
    assert!(!home.states.is_empty());
    // The users are on the map from the start, and nobody watches them.
    for place in home.states.into_iter().filter(|state| state.target.0 != "client") {
        assert_eq!(serde_json::to_value(place.health).unwrap(), "unknown", "{:?}", place.target);
        assert!(place.reason.is_some(), "{:?} doesn't say why", place.target);
    }
}

#[test]
fn a_problem_goes_on_after_a_restart_and_its_beginning_is_told_once() {
    let dir = TempDir::new();
    let store = open(&dir);
    take(&store, NOON, json!([project(NOON)]));
    let [all, failed] = requests(NOON, 15.0);
    take(&store, NOON, json!([all, failed]));
    let mut before = screen(&store, NOON);
    for minute in 1..=5 {
        before = screen(&store, NOON + minute * MINUTE);
    }
    let [known] = &before.findings[..] else { panic!("{:?}", before.findings) };
    drop(store);

    let after = screen(&Store::open(&file(dir.path())).unwrap(), NOON + 6 * MINUTE);

    let [still] = &after.findings[..] else { panic!("{:?}", after.findings) };
    assert_eq!((&still.id, &still.started_at), (&known.id, &known.started_at));
    let opened =
        |home: &HomeSnapshot| home.timeline.iter().filter(|one| one.kind == TimelineKind::Finding(FindingEventKind::Opened)).cloned().collect::<Vec<_>>();
    assert_eq!(opened(&after).len(), 1);
    assert_eq!(opened(&after), opened(&before));
}

#[test]
fn the_screen_carries_seven_days_of_the_timeline() {
    let dir = TempDir::new();
    let store = open(&dir);
    take(&store, NOON, json!([project(NOON), deployment("old", NOON - 7 * DAY - MINUTE), deployment("new", NOON - 7 * DAY + MINUTE)]));
    let told: Vec<String> = screen(&store, NOON).timeline.into_iter().map(|entry| entry.id).collect();
    assert!(told.iter().any(|id| id.contains("new")), "{told:?}");
    assert!(!told.iter().any(|id| id.contains("old")), "{told:?}");
}
