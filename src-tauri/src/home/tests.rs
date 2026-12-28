//! One judgement of a real service from end to end. What the screen says is compared with the model in rules/model.rs; here is what only
//! the app has: a service nobody read yet, a restart, and how much of the timeline goes with the screen.

use std::path::Path;

use serde_json::{Value, json};

use super::{JudgeError, Judgement, Moment, judge};
use crate::contracts::screen::{FindingEventKind, FindingStatus, HomeSnapshot, TimelineKind, Tone};
use crate::store::{Incoming, Store, add_test_service, connect_test_project, iso};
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
    let Judgement { home, given_up, not_understood } = judge(store, SERVICE, at(now)).unwrap();
    assert!(given_up.is_empty() && not_understood.is_empty());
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

/// The requests of the functions could be read.
fn read(now: i64) -> Value {
    json!({ "type": "coverage", "itemId": "AP-4", "target": FUNCTIONS, "capability": "on", "reading": "ok", "reason": null, "lastSuccessAt": iso(now).unwrap(),
        "lastAttemptAt": iso(now).unwrap(), "staleAfter": iso(now + DAY).unwrap() })
}

/// Functions that fail, judged for five minutes.
fn failing(store: &Store) -> HomeSnapshot {
    let [all, failed] = requests(NOON, 15.0);
    take(store, NOON, json!([project(NOON), read(NOON), all, failed]));
    (0..=5).map(|minute| screen(store, NOON + minute * MINUTE)).last().unwrap()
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
    let before = failing(&store);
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

/// A later version may write a problem in another shape, and a file can lose a row. Neither may stop the judging or look like "no problem".
#[test]
fn a_problem_that_cannot_be_read_any_more_is_opened_again_and_told() {
    for sql in [
        "UPDATE finding SET body_json = json_remove(body_json, '$.impact')",
        "UPDATE finding SET body_json = json_set(body_json, '$.startedAt', 'soon')",
        "DELETE FROM finding",
    ] {
        let dir = TempDir::new();
        let store = open(&dir);
        let before = failing(&store);
        crate::store::run_test_sql(&store, sql);

        let after = judge(&store, SERVICE, at(NOON + 6 * MINUTE)).unwrap();

        assert!(after.not_understood.iter().any(|(table, _)| *table == "finding"), "{sql}");
        let ids = |home: &HomeSnapshot| home.findings.iter().map(|one| one.id.clone()).collect::<Vec<_>>();
        assert_eq!((ids(&after.home), after.home.headline.tone), (ids(&before), before.headline.tone), "{sql}");
        assert_eq!(ids(&screen(&store, NOON + 7 * MINUTE)), ids(&before), "all is well again after one judgement: {sql}");
    }
}

#[test]
fn a_rule_that_is_switched_off_in_the_store_says_nothing() {
    let dir = TempDir::new();
    let store = open(&dir);
    let rules = failing(&store).findings.into_iter().map(|finding| finding.rule_id).collect::<Vec<_>>();
    assert!(!rules.is_empty());
    for rule in ["a-10.failing-now", "a-10.errors-up"] {
        crate::store::run_test_sql(&store, &format!("INSERT INTO rule_off (service_id, rule_id, off_ms) VALUES ('{SERVICE}', '{rule}', {NOON})"));
    }

    let home = screen(&store, NOON + 6 * MINUTE);

    assert!(home.findings.iter().all(|one| one.status != FindingStatus::Open), "both rules about failing requests are off");
    assert_ne!(home.headline.tone, Tone::Calm, "nobody looks at the failures any more");
}

/// Whoever takes the health path out has nothing to be watched there any more. No value will ever come that could end the problem.
#[test]
fn a_health_path_that_was_taken_out_ends_its_problem() {
    let dir = TempDir::new();
    let store = open(&dir);
    let is_set =
        |now: i64, value: bool| json!({ "type": "fact", "target": "site@r1", "fact": "probe.has_health_url", "value": value, "at": iso(now).unwrap() });
    let minutes = |metric: &str, target: &str, value: f64| json!({ "type": "metric", "metric": metric, "target": target, "start": iso(NOON - 9 * MINUTE).unwrap(), "stepSec": 60, "values": vec![value; 15], "quality": "measured" });
    let place = json!({ "type": "topology", "collector": "vercel.deployment_detail", "group": { "id": "vercel@r1", "provider": "vercel", "label": { "text": "shop" } },
        "asOf": iso(NOON).unwrap(), "complete": true, "places": [{ "kind": "vercel.site", "firstSeenAt": iso(NOON - DAY).unwrap(), "lastSeenAt": iso(NOON).unwrap() }], "calls": [] });
    let looked = json!({ "type": "coverage", "itemId": "IN-1", "target": "site@r1", "capability": "on", "reading": "ok", "reason": null, "lastSuccessAt": iso(NOON).unwrap(),
        "lastAttemptAt": iso(NOON).unwrap(), "staleAfter": iso(NOON + DAY).unwrap() });
    let values = [minutes("probe.ok", "site@r1", 1.0), minutes("probe.health_ok", "site@r1", 0.0), minutes("probe.control_ok", "client", 1.0)];
    let [up, unhealthy, online] = values;
    take(&store, NOON + 5 * MINUTE, json!([place, looked, is_set(NOON, true), up, unhealthy, online]));
    let told = |now: i64| -> Vec<_> {
        let found = screen(&store, now).findings.into_iter().filter(|one| one.rule_id == "in-1.health-failing");
        found.map(|one| (one.status, one.recovery)).collect()
    };
    for minute in 0..5 {
        told(NOON + minute * MINUTE);
    }
    assert_eq!(told(NOON + 5 * MINUTE), [(FindingStatus::Open, None)]);
    take(&store, NOON + 6 * MINUTE, json!([is_set(NOON + 6 * MINUTE, false)]));
    assert_eq!(told(NOON + 6 * MINUTE), [(FindingStatus::Resolved, None)], "it is closed, and nobody says that it got better");
}

/// The hour was read before the clock was set back into it. It must not hide that nothing can be read now.
#[test]
fn an_hour_that_is_not_over_yet_hides_no_outage() {
    let dir = TempDir::new();
    let store = open(&dir);
    let stopped = NOON + 10 * MINUTE;
    let [all, failed] = requests(stopped, 0.0);
    take(&store, stopped, json!([project(stopped), read(stopped), all, failed]));
    let hour = json!({ "type": "metric", "metric": "http.requests", "target": FUNCTIONS, "start": iso(NOON).unwrap(), "stepSec": 3600, "values": [1200.0], "quality": "measured" });
    take(&store, NOON + 60 * MINUTE, json!([hour]));
    let unread = json!({ "type": "coverage", "itemId": "AP-4", "target": FUNCTIONS, "capability": "on", "reading": "unavailable", "reason": "timeout",
        "lastSuccessAt": iso(stopped).unwrap(), "lastAttemptAt": iso(stopped).unwrap(), "staleAfter": null });
    take(&store, NOON + 60 * MINUTE, json!([unread]));
    let told = |now| -> Vec<_> {
        let entries = screen(&store, now).timeline.into_iter().filter(|one| one.id.starts_with("unread:"));
        entries.map(|one| (one.at, one.end_at)).collect()
    };
    assert_eq!(told(NOON + 30 * MINUTE), [(iso(stopped).unwrap(), None)]);
}

/// Vercel was read and is well.
fn vercel_is_well(store: &Store) {
    let [all, failed] = requests(NOON, 0.0);
    let site = json!({ "type": "metric", "metric": "probe.ok", "target": "site@r1", "start": iso(NOON - 60 * MINUTE).unwrap(), "stepSec": 60, "values": vec![1; 61],
        "quality": "measured" });
    let rows: Vec<Value> = [("AP-4", FUNCTIONS), ("IN-1", "site@r1"), ("OP-1", "vercel@r1")].map(|(item, target)| row(item, target, None)).into();
    let items = [project(NOON), all, failed, site].into_iter().chain(rows).collect::<Vec<_>>();
    take(store, NOON, json!(items));
}

/// A row about an item that could be read, or not for this reason.
fn row(item: &str, target: &str, reason: Option<&str>) -> Value {
    let read = reason.is_none().then(|| iso(NOON).unwrap());
    json!({ "type": "coverage", "itemId": item, "target": target, "capability": "on", "reading": if read.is_some() { "ok" } else { "unavailable" }, "reason": reason,
        "lastSuccessAt": read, "lastAttemptAt": iso(NOON).unwrap(), "staleAfter": iso(NOON + DAY).unwrap() })
}

#[test]
fn a_connected_project_that_nobody_could_read_is_missed() {
    let dir = TempDir::new();
    let store = open(&dir);
    connect_test_project(&store, SERVICE, "vercel@r1");
    vercel_is_well(&store);
    let alone = screen(&store, NOON);
    assert_eq!((alone.headline.tone, alone.glance.watched, alone.glance.fine.len()), (Tone::Calm, 2, 2), "{:?}", alone.headline);

    connect_test_project(&store, SERVICE, "supabase@r2");
    let silent = screen(&store, NOON);
    assert_eq!(silent.headline.tone, Tone::Unknown);
    assert!(silent.glance.watched > silent.glance.fine.len() as u32, "{:?}", silent.glance);
    let own: Vec<_> = silent.states.iter().filter(|state| state.target.0.ends_with("@r2")).collect();
    assert!(own.len() > 1 && own.iter().all(|state| state.reason.is_some()), "{own:?}");

    for reason in ["not_checked_yet", "provider_error", "token_invalid"] {
        take(&store, NOON, json!([row("SB-1", "supabase@r2", Some(reason)), row("DB-7", "database@r2", Some(reason))]));
        let home = screen(&store, NOON);
        assert!(![Tone::Calm, Tone::Change].contains(&home.headline.tone), "{reason}: {:?}", home.headline);
        assert_eq!(home.findings.iter().any(|one| one.rule_id == "a-6.reconnect"), reason == "token_invalid", "{reason}");
    }

    // Its records stay, and nobody looks at them any more.
    crate::store::run_test_sql(&store, "DELETE FROM connection WHERE id = 'c-supabase@r2'");
    assert!(screen(&store, NOON).groups.iter().all(|group| group.id.0 != "supabase@r2"));
}

/// The functions can't be read from noon on. Then the clock goes back, and later forward again.
#[test]
fn a_clock_that_is_set_back_during_an_outage_stops_nothing() {
    for back in [5, 20] {
        let dir = TempDir::new();
        let mut store = open(&dir);
        let [all, failed] = requests(NOON, 0.0);
        take(&store, NOON, json!([project(NOON), read(NOON), all, failed]));
        take(&store, NOON, json!([row("AP-4", FUNCTIONS, Some("timeout"))]));
        let told = |store: &Store, now| -> Vec<_> {
            let entries = screen(store, now).timeline.into_iter().filter(|one| one.id.starts_with("unread:"));
            entries.map(|one| (one.at, one.end_at)).collect()
        };
        let open = [(iso(NOON).unwrap(), None)];
        assert_eq!(told(&store, NOON + 10 * MINUTE), open);
        for minute in 0..3 {
            assert_eq!(told(&store, NOON - (back - minute) * MINUTE), [], "nothing was filled in");
        }
        drop(store);
        store = Store::open(&file(dir.path())).unwrap();
        for minute in 3..=8 {
            assert_eq!(told(&store, NOON + minute * MINUTE), open, "{back} minutes back, {minute} after noon");
        }
    }
}
