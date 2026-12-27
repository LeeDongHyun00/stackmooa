use serde_json::{Value, json};

use super::convert::{DAY, HOUR, MINUTE, iso, millis};
use super::{Answer, Incoming, Labels, MIN_KNOWN_RATIO, MetricQuery, Progress, ShareQuery, Span, Store, TakeInError, Why};
use crate::contracts::common::{IsoTime, Label};
use crate::contracts::ingest::Presence;
use crate::contracts::rules::{Aggregation, SplitSide};
use crate::testing::TempDir;

pub const SERVICE: &str = "service-1";
const METRIC: &str = "http.requests";
const TARGET: &str = "data_api@r2";

/// 2026-12-15T06:00:00Z
pub const NOON: i64 = 1_797_314_400_000;

pub fn add_service(store: &Store, id: &str) {
    store.with(|connection| Ok(connection.execute("INSERT INTO service (id, name, created_ms) VALUES (?1, 'Shop', 0)", [id])?)).unwrap();
}

pub fn new_store(dir: &TempDir) -> Store {
    let store = Store::open(&dir.path().join("stackmooa.db")).unwrap();
    add_service(&store, SERVICE);
    store
}

pub fn batch(sent: i64, items: Value) -> Incoming {
    let text = json!({ "schemaVersion": 1, "source": { "kind": "live", "collector": "test" }, "sentAt": iso(sent).unwrap(), "items": items });
    Incoming { service_id: SERVICE.to_owned(), batch: serde_json::from_value(text).unwrap(), progress: None }
}

pub fn requests(start: i64, step_sec: u32, values: &[Option<f64>]) -> Value {
    json!({ "type": "metric", "metric": METRIC, "target": TARGET, "start": iso(start).unwrap(), "stepSec": step_sec, "values": values, "quality": "measured" })
}

pub fn query() -> MetricQuery {
    MetricQuery { metric: METRIC.to_owned(), target: TARGET.to_owned(), dims: Labels::new() }
}

/// The number of requests in the time before `now`.
fn span(window: i64, now: i64) -> Span {
    Span { agg: Aggregation::Sum, window, offset: 0, now, min_known: MIN_KNOWN_RATIO, split: None }
}

pub fn sum(store: &Store, window: i64, now: i64) -> Answer {
    store.read(|view| view.metric(SERVICE, &query(), &span(window, now))).unwrap()
}

pub fn count(store: &Store, table: &str) -> i64 {
    store.with(|connection| Ok(connection.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row.get(0))?)).unwrap()
}

/// Everything in the tables a batch can write to.
fn contents(store: &Store) -> Vec<String> {
    const TABLES: [&str; 6] = ["metric_series", "metric_point", "fact", "event", "coverage", "collector_state"];
    let dump = |table: &str| {
        store.with(|connection| {
            let mut query = connection.prepare(&format!("SELECT * FROM {table}"))?;
            let width = query.column_count();
            let rows = query.query_map([], |row| Ok((0..width).map(|index| format!("{:?}", row.get_ref(index).unwrap())).collect::<Vec<_>>().join("|")))?;
            Ok(rows.map(Result::unwrap).collect::<Vec<_>>())
        })
    };
    TABLES.iter().flat_map(|table| dump(table).unwrap()).collect()
}

fn fact(value: &str, at: i64) -> Value {
    json!({ "type": "fact", "fact": "supabase.plan", "target": "supabase@r2", "value": value, "at": iso(at).unwrap() })
}

fn coverage(reading: &str, at: i64, stale: i64) -> Value {
    json!({ "type": "coverage", "itemId": "SB-4", "target": TARGET, "capability": "on", "reading": reading,
        "reason": if reading == "ok" { Value::Null } else { json!("timeout") },
        "lastSuccessAt": iso(at).unwrap(), "lastAttemptAt": iso(at).unwrap(), "staleAfter": iso(stale).unwrap() })
}

fn event(id: &str, source: &str, at: i64) -> Value {
    json!({ "type": "event", "id": id, "kind": "deployment.live", "sourceId": source, "at": iso(at).unwrap(), "endAt": null, "target": "site@r1",
        "itemId": null, "severity": "info", "confidence": "confirmed", "message": { "key": "event.deployment.live", "params": {} } })
}

#[test]
fn demo_data_is_refused_and_nothing_is_written() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let mut incoming = batch(NOON, json!([requests(NOON, 60, &[Some(1.0)]), fact("pro", NOON)]));
    incoming.batch.source.kind = crate::contracts::ingest::SourceKind::Demo;
    assert!(matches!(store.take_in(incoming, NOON), Err(TakeInError::Demo)));
    assert!(contents(&store).is_empty());
}

#[test]
fn the_same_batch_twice_changes_nothing() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let items = json!([
        requests(NOON, 60, &[Some(1.0), None, Some(3.0)]),
        fact("pro", NOON),
        event("deployment.live:dpl@1", "dpl", NOON),
        coverage("ok", NOON, NOON + 1),
        coverage("unavailable", NOON + 1, NOON + 2),
    ]);
    let cursor =
        Progress { collector_id: "c".into(), target_id: TARGET.into(), next_ms: NOON, cursor: json!({ "seen": 5 }), follows: Value::Null, failures: 1 };
    let incoming = Incoming { progress: Some(cursor.clone()), ..batch(NOON, items) };
    store.take_in(incoming.clone(), NOON).unwrap();
    let before = contents(&store);
    store.take_in(incoming, NOON + 1).unwrap();
    assert_eq!(contents(&store), before);
    assert_eq!(before.len(), 1 + 2 + 1 + 1 + 1 + 1, "an unknown cell has no row");
    assert_eq!(store.read(|view| view.progress(SERVICE, "c", TARGET)).unwrap(), Some(cursor));
}

#[test]
fn a_cursor_is_only_stored_if_it_follows_the_stored_one() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let start = Progress { collector_id: "c".into(), target_id: TARGET.into(), next_ms: 0, cursor: Value::Null, follows: Value::Null, failures: 0 };
    let send = |progress: &Progress| {
        let incoming = Incoming { progress: Some(progress.clone()), ..batch(NOON, json!([requests(NOON, 60, &[Some(1.0)])])) };
        store.take_in(incoming, NOON).unwrap().skipped.progress
    };
    let stored = || store.read(|view| view.progress(SERVICE, "c", TARGET)).unwrap();
    let first = start.on_to(json!({ "counted": 0.1 }), 1, 0);
    let second = first.clone().on_to(json!({ "counted": 1.0 / 3.0 }), 2, 0);
    assert!(send(&second), "the first step is missing");
    assert_eq!(stored(), None);
    assert!(!send(&first));
    assert!(!send(&second));
    // Went on from what was read back, and only the failures counted up.
    let third = stored().unwrap().on_to(second.cursor.clone(), 3, 1);
    assert!(!send(&third));
    assert!(send(&first), "a step back would read everything in between again");
    assert_eq!(stored().map(|progress| (progress.cursor, progress.next_ms, progress.failures)), Some((second.cursor, 3, 1)));
}

#[test]
fn a_split_span_of_which_nothing_was_read_is_unknown() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.take_in(batch(NOON, json!([requests(NOON, 300, &[Some(4.0)])])), NOON).unwrap();
    let ask = |at, side| {
        let span = Span { agg: Aggregation::Sum, window: 5 * MINUTE, offset: 0, now: NOON + 5 * MINUTE, min_known: 0.15, split: Some((at, side)) };
        store.read(|view| view.metric(SERVICE, &query(), &span)).unwrap()
    };
    assert_eq!(ask(NOON, SplitSide::Before), Answer::Unknown(Why::PartlyRead));
    assert_eq!(ask(NOON, SplitSide::After), Answer::Known(4.0));
}

#[test]
fn a_later_value_wins_and_an_unknown_one_erases_nothing() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    for values in [[Some(1.0), Some(2.0)], [None, Some(5.0)]] {
        store.take_in(batch(NOON, json!([requests(NOON, 60, &values)])), NOON).unwrap();
    }
    assert_eq!(sum(&store, 2 * MINUTE, NOON + 2 * MINUTE), Answer::Known(6.0));
}

#[test]
fn time_that_was_not_read_is_unknown_and_not_zero() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    assert_eq!(sum(&store, MINUTE, NOON), Answer::Unknown(Why::NotCheckedYet));
    store.take_in(batch(NOON, json!([requests(NOON, 60, &[None, None, Some(0.0)])])), NOON).unwrap();
    assert_eq!(sum(&store, 3 * MINUTE, NOON + 3 * MINUTE), Answer::Unknown(Why::PartlyRead));
    assert_eq!(sum(&store, MINUTE, NOON + 3 * MINUTE), Answer::Known(0.0));
    assert_eq!(sum(&store, MINUTE, NOON + 14 * MINUTE), Answer::Unknown(Why::NoNewData));
}

/// A deployment at 12:00 while the errors are read up to 11:58, and the last ten minutes of an hour that came as one number.
#[test]
fn a_span_shorter_than_a_cell_is_unknown() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.take_in(batch(NOON, json!([requests(NOON - HOUR, 60, &[Some(1.0); 58])])), NOON).unwrap();
    let after = Span { split: Some((NOON, SplitSide::After)), ..span(10 * MINUTE, NOON) };
    assert_eq!(store.read(|view| view.metric(SERVICE, &query(), &after)).unwrap(), Answer::Unknown(Why::PartlyRead));

    let dir = TempDir::new();
    let store = new_store(&dir);
    store.take_in(batch(NOON, json!([requests(NOON - HOUR, 3600, &[Some(50.0)])])), NOON).unwrap();
    assert_eq!(sum(&store, 10 * MINUTE, NOON), Answer::Unknown(Why::PartlyRead));
    assert_eq!(sum(&store, HOUR, NOON), Answer::Known(50.0));
}

/// Otherwise a deployment gets the blame for failures nobody could see before it.
#[test]
fn a_share_before_is_unknown_where_the_failures_were_not_read() {
    let share = |errors: &[Value]| {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let mut items = vec![requests(NOON - 2 * HOUR, 60, &[Some(10.0); 120])];
        items.extend(errors.iter().map(|one| {
            let mut one = one.clone();
            one["metric"] = json!("http.server_errors");
            one
        }));
        store.take_in(batch(NOON, json!(items)), NOON).unwrap();
        let asked = ShareQuery {
            part: "http.server_errors".into(),
            whole: METRIC.into(),
            target: TARGET.into(),
            dims: Labels::new(),
            before: 30 * MINUTE,
            at_least: 600.0,
            within: DAY,
            now: NOON,
        };
        store.read(|view| view.share_before(SERVICE, &asked)).unwrap()
    };
    let unread = Answer::Unknown(Why::PartlyRead);
    let one = [Some(1.0); 120];
    assert_eq!(share(&[]), unread);
    // Only for the last 30 minutes, and only for half of the time before.
    assert_eq!(share(&[requests(NOON - 30 * MINUTE, 60, &one[..30])]), unread);
    assert_eq!(share(&[requests(NOON - HOUR, 60, &one[..60])]), unread);
    // An hour that only touches the time before says little about it.
    assert_eq!(share(&[requests(NOON - 150 * MINUTE, 3600, &[Some(0.0)])]), unread);
    // A label alone doesn't say that the whole was read.
    let mut labelled = requests(NOON - 2 * HOUR, 60, &one);
    labelled["dims"] = json!({ "route": "/orders" });
    assert_eq!(share(&[labelled]), unread);
    assert_eq!(share(&[requests(NOON - 2 * HOUR, 60, &one)]), Answer::Known(0.1));
    assert_eq!(share(&[requests(NOON - 2 * HOUR, 60, &[Some(0.0); 120])]), Answer::Known(0.0));
}

#[test]
fn a_batch_with_one_bad_item_is_refused_as_a_whole() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let good = requests(NOON, 60, &[Some(1.0)]);
    let changed = |name: &str, value: Value| {
        let mut item = good.clone();
        item[name] = value;
        item
    };
    let bad = [
        changed("metric", json!("http.unheard_of")),
        changed("stepSec", json!(61)),
        changed("start", json!("yesterday")),
        changed("dims", json!({ "unheard_of": "x" })),
        fact("pro", NOON + 11 * MINUTE),
        json!({ "type": "fact", "fact": "supabase.plam", "target": "supabase@r2", "value": 1, "at": iso(NOON).unwrap() }),
        json!({ "type": "coverage", "itemId": "SB-4", "target": TARGET, "capability": "on", "reading": "ok", "reason": null,
            "lastSuccessAt": iso(NOON).unwrap(), "lastAttemptAt": iso(NOON).unwrap(), "staleAfter": null }),
        coverage("ok", NOON, NOON + 3 * DAY + 10 * MINUTE + 1),
        coverage("unavailable", NOON, NOON + 400 * DAY),
    ];
    for item in bad {
        let result = store.take_in(batch(NOON, json!([good, item])), NOON);
        assert!(matches!(result, Err(TakeInError::Invalid(_))), "{item}: {result:?}");
        assert!(contents(&store).is_empty());
    }
    // A clock that was set back a little between the reading and this doesn't cost the batch.
    let other = TempDir::new();
    new_store(&other).take_in(batch(NOON, json!([coverage("ok", NOON, NOON + 3 * DAY + 10 * MINUTE)])), NOON).unwrap();
    let mut infinite = batch(NOON, json!([good]));
    if let crate::contracts::ingest::IngestItem::Metric(series) = &mut infinite.batch.items[0] {
        series.values[0] = Some(f64::INFINITY);
    }
    assert!(matches!(store.take_in(infinite, NOON), Err(TakeInError::Invalid("a value"))));
    let stranger = Incoming { service_id: "nobody".to_owned(), ..batch(NOON, json!([good])) };
    assert!(matches!(store.take_in(stranger, NOON), Err(TakeInError::UnknownService)));
}

#[test]
fn what_was_seen_of_a_project_stays_after_closing_and_goes_with_its_service() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let deployment = |at: i64, places: Value| {
        json!({ "type": "topology", "collector": "vercel.deployment_detail", "group": { "id": "vercel@r1", "provider": "vercel", "label": { "text": "shop" }, "region": "icn1" },
            "asOf": iso(at).unwrap(), "complete": true, "places": places, "calls": [] })
    };
    let functions = json!([{ "kind": "vercel.functions", "firstSeenAt": iso(NOON).unwrap(), "lastSeenAt": iso(NOON).unwrap() }]);
    store.take_in(batch(NOON - HOUR, json!([deployment(NOON - HOUR, json!([]))])), NOON).unwrap();
    store.take_in(batch(NOON, json!([deployment(NOON, functions)])), NOON).unwrap();
    let before = store.read(|view| view.map(SERVICE, NOON)).unwrap();
    drop(store);

    let store = Store::open(&dir.path().join("stackmooa.db")).unwrap();
    let map = store.read(|view| view.map(SERVICE, NOON)).unwrap();
    assert_eq!(map, before);
    let shown: Vec<_> = map.nodes.iter().map(|node| (node.id.0.as_str(), node.presence)).collect();
    assert_eq!(shown, [("client", Presence::Present), ("site@r1", Presence::Present), ("functions@r1", Presence::Present)]);
    assert_eq!((&map.groups[0].label, map.groups[0].region.as_deref()), (&Label::Text { text: "shop".to_owned() }, Some("icn1")));
    let events = store.read(|view| view.events_between(SERVICE, 0, NOON)).unwrap();
    assert_eq!(events.iter().map(|event| event.id.as_str()).collect::<Vec<_>>(), [format!("place.first_seen:functions@r1@{}", NOON / 1000)]);

    store.remove_service(SERVICE).unwrap();
    for table in ["topology_group", "topology_seen", "topology_read"] {
        assert_eq!(count(&store, table), 0, "{table}");
    }
}

/// What was read as "none" a moment ago may only have missed it: a request shows up in the log up to ten minutes late.
#[test]
fn a_place_is_news_only_if_it_was_called_after_the_app_had_looked() {
    for (called, is_news) in [(NOON - 10 * MINUTE, true), (NOON - 10 * MINUTE - 1000, false)] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let read = |collector: &str, places: Value| {
            json!({ "type": "topology", "collector": collector, "group": { "id": "supabase@r2", "provider": "supabase" }, "asOf": iso(NOON).unwrap(),
                "complete": true, "places": places, "calls": [] })
        };
        store.take_in(batch(NOON, json!([read("supabase.usage_daily", json!([])), read("supabase.logs.edge", json!([]))])), NOON).unwrap();
        let storage = json!([{ "kind": "supabase.storage", "firstSeenAt": iso(called).unwrap(), "lastSeenAt": iso(called).unwrap() }]);
        store.take_in(batch(NOON, json!([read("supabase.logs.edge", storage)])), NOON).unwrap();
        assert_eq!(count(&store, "event") == 1, is_news);
    }
}

#[test]
fn a_place_is_gone_since_the_newest_list_without_it_whatever_the_order() {
    for order in [[20, 10], [10, 20]] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let list = |minutes: i64, places: Value| {
            json!({ "type": "topology", "collector": "vercel.deployment_detail", "group": { "id": "vercel@r1", "provider": "vercel" }, "asOf": iso(NOON + minutes * MINUTE).unwrap(),
                "complete": true, "places": places, "calls": [] })
        };
        let other = json!({ "type": "topology", "collector": "supabase.projects", "group": { "id": "supabase@r2", "provider": "supabase" }, "asOf": iso(NOON + 50 * MINUTE).unwrap(),
            "complete": true, "places": [], "calls": [] });
        let functions = json!([{ "kind": "vercel.functions", "firstSeenAt": iso(NOON).unwrap(), "lastSeenAt": iso(NOON).unwrap() }]);
        let now = NOON + 60 * MINUTE;
        store.take_in(batch(now, json!([list(0, functions)])), now).unwrap();
        store.take_in(batch(now, json!([list(order[0], json!([]))])), now).unwrap();
        store.take_in(batch(now, json!([list(order[1], json!([])), other])), now).unwrap();
        let told: (String, i64) =
            store.with(|connection| Ok(connection.query_row("SELECT kind, at_ms FROM event", [], |row| Ok((row.get(0)?, row.get(1)?)))?)).unwrap();
        assert_eq!(told, ("place.gone".to_owned(), NOON + 20 * MINUTE));
    }
}

#[test]
fn a_project_that_names_another_provider_is_refused() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    for id in ["vercel@r2", "somewhere@r2", "supabase"] {
        let message = json!({ "type": "topology", "collector": "c", "group": { "id": id, "provider": "supabase" }, "asOf": iso(NOON).unwrap(), "complete": true, "places": [], "calls": [] });
        assert!(matches!(store.take_in(batch(NOON, json!([message])), NOON), Err(TakeInError::Invalid(_))), "{id}");
        assert_eq!(count(&store, "topology_seen"), 0);
    }
}

#[test]
fn facts_go_by_their_own_time_and_an_earlier_moment_is_unknown() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    for (value, at) in [("free", NOON), ("pro", NOON + 10), ("free", NOON + 5), ("pro", NOON + 20)] {
        store.take_in(batch(NOON, json!([fact(value, at)])), NOON).unwrap();
    }
    let read = |now| store.read(|view| view.fact(SERVICE, "supabase.plan", "supabase@r2", now)).unwrap();
    let latest = read(NOON + 20).unwrap();
    assert_eq!(serde_json::to_value(&latest.value).unwrap(), json!("pro"));
    assert_eq!((latest.changed_ms, latest.seen_ms), (NOON + 10, NOON + 20));
    assert_eq!(read(NOON + 19), None);
}

#[test]
fn coverage_keeps_since_and_runs_out() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let read = |now| store.read(|view| view.coverage(SERVICE, now)).unwrap().remove(0);
    for (reading, at) in [("ok", NOON), ("ok", NOON + 10), ("unavailable", NOON + 20), ("ok", NOON + 30)] {
        store.take_in(batch(NOON, json!([coverage(reading, at, at + 100)])), NOON).unwrap();
        let since = if at == NOON + 10 { NOON } else { at };
        assert_eq!(read(at).since_ms, Some(since));
    }
    let name = |row: super::CoverageNow| (super::convert::name_of(&row.reading).unwrap(), row.since_ms);
    assert_eq!(name(read(NOON + 130)), ("ok".to_owned(), Some(NOON + 30)));
    assert_eq!(name(read(NOON + 131)), ("unavailable".to_owned(), Some(NOON + 130)));
}

/// "Since when" is unknown until somebody tried. A made-up time would be told on the screen.
#[test]
fn a_place_nobody_tried_to_read_has_no_beginning() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let mut never = coverage("ok", NOON, NOON);
    for name in ["reading", "reason", "lastSuccessAt", "lastAttemptAt", "staleAfter"] {
        never[name] = Value::Null;
    }
    let since = || store.read(|view| view.coverage(SERVICE, NOON)).unwrap().remove(0).since_ms;
    store.take_in(batch(NOON, json!([never])), NOON).unwrap();
    assert_eq!(since(), None);
    store.take_in(batch(NOON, json!([coverage("ok", NOON + 5, NOON + 100)])), NOON).unwrap();
    assert_eq!(since(), Some(NOON + 5));
}

/// The id is not a place to read the source from: another collector can build it in another way.
#[test]
fn an_event_keeps_the_source_it_was_given() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let sources = || {
        let events = store.read(|view| view.events_between(SERVICE, 0, i64::MAX)).unwrap();
        events.into_iter().map(|event| (event.id, event.source_id)).collect::<Vec<_>>()
    };
    let id = "deployment.live:dpl@1";
    store.take_in(batch(NOON, json!([event(id, "a:b@c", NOON)])), NOON).unwrap();
    assert_eq!(sources(), [(id.to_owned(), "a:b@c".to_owned())]);
    store.take_in(batch(NOON, json!([event(id, "dpl", NOON)])), NOON).unwrap();
    assert_eq!(sources(), [(id.to_owned(), "dpl".to_owned())]);
}

#[test]
fn an_average_weighs_cells_by_their_length() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let cpu = |at: i64, step: u32, value: f64| json!({ "type": "metric", "metric": "host.cpu_ratio", "target": "database@r2", "start": iso(at).unwrap(), "stepSec": step, "values": [value], "quality": "measured" });
    // Five minutes at 0.2 and then one at 0.8.
    store.take_in(batch(NOON, json!([cpu(NOON, 300, 0.2), cpu(NOON + MINUTE, 60, 0.8)])), NOON).unwrap();
    let query = MetricQuery { metric: "host.cpu_ratio".into(), target: "database@r2".into(), dims: Labels::new() };
    let span = Span { agg: Aggregation::Avg, window: 6 * MINUTE, offset: 0, now: NOON + MINUTE, min_known: MIN_KNOWN_RATIO, split: None };
    let Answer::Known(average) = store.read(|view| view.metric(SERVICE, &query, &span)).unwrap() else { panic!("unknown") };
    assert!((average - 0.3).abs() < 1e-9, "{average}");
}

#[test]
fn half_hours_only_count_where_no_hour_covers_the_time() {
    const HALF: i64 = 30 * MINUTE;
    let dir = TempDir::new();
    let store = new_store(&dir);
    let items = json!([requests(NOON, 1800, &[Some(1.0), Some(2.0), Some(4.0), Some(8.0)]), requests(NOON, 3600, &[Some(100.0)])]);
    store.take_in(batch(NOON, items), NOON).unwrap();
    assert_eq!(sum(&store, 4 * HALF, NOON + 4 * HALF), Answer::Known(112.0));
}

#[test]
fn the_time_of_the_tests_is_what_it_says() {
    assert_eq!(millis(&IsoTime("2026-12-15T06:00:00Z".to_owned())), Some(NOON));
}

#[test]
fn a_map_from_the_future_is_refused() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let late = iso(NOON + 86_400_000).unwrap();
    let now = iso(NOON).unwrap();
    let topology = |as_of: &IsoTime, seen: &IsoTime| {
        batch(
            NOON,
            json!([{ "type": "topology", "collector": "c", "group": { "id": "supabase@r2", "provider": "supabase" }, "asOf": as_of, "complete": true, "places": [],
            "calls": [{ "caller": "browser", "to": "supabase.auth", "firstSeenAt": now, "lastSeenAt": seen }] }]),
        )
    };
    for (as_of, seen) in [(&late, &now), (&now, &late)] {
        assert!(matches!(store.take_in(topology(as_of, seen), NOON), Err(TakeInError::Invalid(_))), "{as_of:?} {seen:?}");
    }
    assert!(store.take_in(topology(&now, &now), NOON).is_ok());
}
