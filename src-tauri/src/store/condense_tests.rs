//! The model knows nothing about condensing. Here a store that is tidied is held against one that never was.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

use super::convert::{DAY, HOUR, MINUTE, iso};
use super::take_in_tests::{NOON, SERVICE, batch, count, new_store, query, requests, sum};
use super::tidy::tidied_day;
use super::trouble_tests::many;
use super::{Answer, Labels, MetricQuery, Span, Store, Why};
use crate::contracts::rules::{Aggregation, UsualPick};
use crate::testing::TempDir;

/// Midnight UTC, a Tuesday.
const START: i64 = NOON / DAY * DAY;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        // xorshift: enough to make gaps and values.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }
}

fn cpu(start: i64, step_sec: u32, values: &[Option<f64>]) -> Value {
    json!({ "type": "metric", "metric": "host.cpu_ratio", "target": "database@r2", "start": iso(start).unwrap(), "stepSec": step_sec, "values": values, "quality": "measured" })
}

fn cpu_query() -> MetricQuery {
    MetricQuery { metric: "host.cpu_ratio".into(), target: "database@r2".into(), dims: Labels::new() }
}

/// One hour of a count and a gauge with gaps, but always with its last minute. Some hours come in cells of five minutes.
fn hour_of(random: &mut Random, start: i64) -> Value {
    let step = if random.below(4) == 0 { 300 } else { 60 };
    let cells = 3600 / step;
    let gaps = [2, 5, 50][random.below(3) as usize];
    let mut values = |scale: f64| -> Vec<Option<f64>> {
        (0..cells).map(|cell| (cell == cells - 1 || random.below(gaps) > 0).then(|| random.below(1000) as f64 / scale)).collect()
    };
    let (many, share) = (values(1.0), values(1000.0));
    json!([requests(start, step as u32, &many), cpu(start + step as i64 * 1000, step as u32, &share)])
}

fn take(store: &Store, items: Value, now: i64) -> usize {
    store.take_in(batch(now, items), now).unwrap().skipped.late
}

/// The rows of a table as text.
fn dump(store: &Store, table: &str) -> Vec<String> {
    store
        .with(|connection| {
            let mut query = connection.prepare(&format!("SELECT * FROM {table}"))?;
            let width = query.column_count();
            let rows = query.query_map([], |row| Ok((0..width).map(|index| format!("{:?}", row.get_ref(index).unwrap())).collect::<Vec<_>>().join("|")))?;
            Ok(rows.map(Result::unwrap).collect())
        })
        .unwrap()
}

/// How many rows there are of one length, in seconds.
fn cells(store: &Store, step: i64) -> i64 {
    store.with(|connection| Ok(connection.query_row("SELECT count(*) FROM metric_point WHERE step_sec = ?1", [step], |row| row.get(0))?)).unwrap()
}

fn assert_same_hours(plain: &Store, tidied: &Store, from: i64, to: i64) {
    let is_close = |left: f64, right: f64| (left - right).abs() < 1e-6;
    for start in (from..to).step_by(HOUR as usize) {
        let known = |store: &Store| store.read(|view| view.known_sum(SERVICE, &query(), start, start + HOUR)).unwrap();
        let (left, right) = (known(plain), known(tidied));
        assert!(is_close(left.sum, right.sum) && left.known_ms == right.known_ms, "{start}: {left:?} {right:?}");
        for agg in [Aggregation::Avg, Aggregation::Max] {
            let span = Span { agg, window: HOUR, offset: 0, now: start + HOUR, min_known: 0.0, split: None };
            let read = |store: &Store| store.read(|view| view.metric(SERVICE, &cpu_query(), &span)).unwrap();
            let (Answer::Known(left), Answer::Known(right)) = (read(plain), read(tidied)) else { panic!("{start} is unknown") };
            assert!(is_close(left, right), "{agg:?} at {start}: {left} {right}");
        }
    }
}

#[test]
fn condensing_changes_no_sum_no_average_and_no_highest_value() {
    let (dir, other, third) = (TempDir::new(), TempDir::new(), TempDir::new());
    let (plain, tidied, seldom) = (new_store(&dir), new_store(&other), new_store(&third));
    let mut random = Random(7);
    let hours = 20 * 24;
    let mut late = Vec::new();
    for hour in 0..hours {
        let start = START + hour * HOUR;
        let items = hour_of(&mut random, start);
        // Some hours come a few hours or up to four days later.
        if random.below(12) == 0 {
            late.push((hour + 1 + random.below(96) as i64, items));
            continue;
        }
        late.push((hour, items));
    }
    late.sort_by_key(|(hour, _)| *hour);
    let end = START + (hours + 100) * HOUR;
    for (hour, items) in late {
        let now = START + (hour + 1) * HOUR;
        take(&plain, items.clone(), now);
        take(&seldom, items.clone(), now);
        assert_eq!(take(&tidied, items, now), 0);
        if hour % 5 == 0 {
            tidied.tidy(now).unwrap();
        }
    }
    assert_same_hours(&plain, &tidied, START, START + hours * HOUR);
    tidied.tidy(end).unwrap();
    assert_same_hours(&plain, &tidied, START, START + hours * HOUR);
    assert_eq!(cells(&tidied, 60), cells_after(&plain, 60, end - 2 * DAY));
    assert!(cells(&tidied, 300) > 0 && cells(&tidied, 3600) > 0 && cells(&tidied, 1800) > 0);

    // Twenty days without tidying end up the same, and doing it twice changes nothing.
    seldom.tidy(end).unwrap();
    assert_eq!(dump(&seldom, "metric_point"), dump(&tidied, "metric_point"));
    assert_eq!(dump(&seldom, "usual"), dump(&tidied, "usual"));
    let before = dump(&tidied, "metric_point");
    tidied.tidy(end).unwrap();
    assert_eq!(dump(&tidied, "metric_point"), before);
}

fn cells_after(store: &Store, step: i64, after: i64) -> i64 {
    store
        .with(|connection| Ok(connection.query_row("SELECT count(*) FROM metric_point WHERE step_sec = ?1 AND at_ms > ?2", [step, after], |row| row.get(0))?))
        .unwrap()
}

#[test]
fn a_condensed_cell_doesnt_claim_more_than_was_read() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    take(&store, json!([requests(START, 60, &[Some(10.0)]), requests(START + 4 * MINUTE, 60, &[Some(1.0)]), cpu(START + MINUTE, 60, &[Some(0.9)])]), START);
    take(&store, json!([cpu(START + 5 * MINUTE, 60, &[Some(0.1)])]), START);
    store.tidy(START + 3 * DAY).unwrap();
    assert_eq!((cells(&store, 60), cells(&store, 300), cells(&store, 1800)), (0, 2, 0));
    let now = START + 5 * MINUTE;
    assert_eq!(sum(&store, 5 * MINUTE, now), Answer::Unknown(Why::PartlyRead));
    let read = |agg| {
        let span = Span { agg, window: 5 * MINUTE, offset: 0, now, min_known: 0.4, split: None };
        store.read(|view| view.metric(SERVICE, &cpu_query(), &span)).unwrap()
    };
    assert_eq!((read(Aggregation::Avg), read(Aggregation::Max)), (Answer::Known(0.5), Answer::Known(0.9)));
    assert_eq!(read(Aggregation::Min), Answer::Unknown(Why::TooCoarse), "the lowest value is not kept");
}

#[test]
fn a_half_hour_is_kept_only_if_most_of_it_was_read_and_is_made_anew_when_more_comes() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    take(&store, json!([requests(START, 60, &[Some(1.0); 23])]), START);
    store.tidy(START + HOUR).unwrap();
    assert_eq!(cells(&store, 1800), 0);
    take(&store, json!([requests(START + 23 * MINUTE, 60, &[Some(1.0)])]), START + HOUR);
    assert_eq!(cells(&store, 1800), 1, "24 of 30 minutes");
    take(&store, json!([requests(START + 24 * MINUTE, 60, &[Some(5.0); 6])]), START + HOUR);
    let value: f64 = store.with(|connection| Ok(connection.query_row("SELECT value FROM metric_point WHERE step_sec = 1800", [], |row| row.get(0))?)).unwrap();
    assert_eq!(value, 54.0);
    assert_eq!(sum(&store, 30 * MINUTE, START + 30 * MINUTE), Answer::Known(54.0), "not counted twice");
}

#[test]
fn what_comes_after_its_time_was_condensed_replaces_it_only_if_it_knows_as_much() {
    for days in [3, 20] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let now = START + days * DAY;
        take(&store, json!([requests(START, 60, &[Some(1.0); 60])]), START);
        store.tidy(now).unwrap();
        let read = || store.read(|view| view.known_sum(SERVICE, &query(), START, START + HOUR)).unwrap();
        assert_eq!((read().sum, read().known_ms), (60.0, HOUR));
        assert!(take(&store, json!([requests(START, 60, &[Some(9.0)])]), now) > 0, "one minute can't replace a longer cell");
        assert_eq!((read().sum, read().known_ms, cells(&store, 60)), (60.0, HOUR, 0));
        assert_eq!(take(&store, json!([requests(START, 60, &[Some(2.0); 60])]), now), 0);
        assert_eq!((read().sum, read().known_ms, cells(&store, 60)), (120.0, HOUR, 0));
        let half: f64 =
            store.with(|connection| Ok(connection.query_row("SELECT sum(value) FROM metric_point WHERE step_sec = 1800", [], |row| row.get(0))?)).unwrap();
        assert_eq!(half, 120.0);
        // Time that nothing was known about.
        assert_eq!(take(&store, json!([requests(START + HOUR, 60, &[Some(3.0); 30])]), now), 0);
        assert_eq!(store.read(|view| view.known_sum(SERVICE, &query(), START, START + 2 * HOUR)).unwrap().sum, 210.0);
    }
}

#[test]
fn what_is_too_old_goes_and_what_goes_on_stays() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let event = |id: &str, end: Option<i64>| {
        json!({ "type": "event", "id": format!("provider.incident:{id}"), "kind": "provider.incident", "sourceId": id, "at": iso(START).unwrap(),
            "endAt": end.map(|end| iso(end).unwrap()), "target": "site@r1", "itemId": null, "severity": "info", "confidence": "confirmed",
            "message": { "key": "event.provider.incident", "params": {} } })
    };
    let list = |at: i64, keys: &[&str]| {
        let objects: Vec<Value> = keys.iter().map(|key| json!({ "key": key, "groupKey": "g", "level": "WARN", "label": key })).collect();
        json!({ "type": "objects", "set": "advisor.security", "target": "supabase@r2", "complete": true, "asOf": iso(at).unwrap(), "objects": objects })
    };
    take(&store, json!([event("over", Some(START)), event("later", Some(START + DAY)), event("running", None)]), START);
    take(&store, json!([list(START - DAY, &["gone", "there"]), list(START, &["there"])]), START);
    take(&store, json!([requests(START - DAY, 86400, &[Some(1.0), Some(2.0)]), requests(START - HOUR, 3600, &[Some(1.0), Some(2.0)])]), START);
    store.alive(START - 1).unwrap();
    store.alive(START + HOUR).unwrap();
    let now = START + 90 * DAY;
    store.tidy(now).unwrap();
    assert_eq!([count(&store, "event"), count(&store, "inventory_object"), count(&store, "monitor_run"), count(&store, "metric_point")], [3, 2, 1, 2]);
    store.tidy(now + 1).unwrap();
    assert_eq!(count(&store, "event"), 3, "once a day is enough");
    store.tidy(now + DAY).unwrap();
    assert_eq!([count(&store, "event"), count(&store, "inventory_object"), count(&store, "monitor_run"), count(&store, "metric_point")], [2, 1, 0, 0]);
    assert_eq!(tidied_day(&store), Some((now + DAY) / DAY));
}

#[test]
fn half_hours_go_after_35_days() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    take(&store, json!([requests(START, 1800, &[Some(1.0), Some(2.0)])]), START);
    store.tidy(START + 35 * DAY).unwrap();
    assert_eq!(cells(&store, 1800), 2);
    store.tidy(START + 36 * DAY).unwrap();
    assert_eq!(cells(&store, 1800), 0);
}

#[test]
fn the_table_of_usual_values_says_what_reading_says() {
    for (days, learnt) in [(5, false), (9, true), (30, true)] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let mut random = Random(days as u64);
        let values: Vec<Option<f64>> = (0..days * 48 + 9).map(|_| (random.below(20) > 0).then(|| random.below(500) as f64)).collect();
        take(&store, json!([requests(START, 1800, &values)]), START);
        let now = START + days * DAY + 9 * HOUR / 2;
        store.tidy(now).unwrap();
        for half in 0..48 {
            let time = now / DAY * DAY + half * 30 * MINUTE;
            let read = store.read(|view| view.usual(SERVICE, &query(), 30 * MINUTE, time + 30 * MINUTE, UsualPick::Max)).unwrap();
            // The weekday counts once this half hour was read on 28 days.
            let slots = [((time / DAY) + 4) % 7 * 48 + half, -1 - half];
            let row = |connection: &mut rusqlite::Connection| {
                Ok(connection.query_row("SELECT median, days FROM usual WHERE slot IN (?1, ?2) ORDER BY slot DESC", slots, |row| {
                    Ok((row.get::<_, f64>(0)?, row.get::<_, i64>(1)?))
                })?)
            };
            let Ok((median, from)) = store.with(row) else {
                assert_eq!(read, None, "{days} days, half hour {half}");
                continue;
            };
            assert_eq!(read, (from >= 7).then_some(median), "{days} days, half hour {half}");
            assert!(learnt || read.is_none());
        }
        assert_eq!(count(&store, "usual") > 48, days >= 28, "all weekdays once there are 28 days");
    }
}

#[test]
fn a_full_disk_is_no_reason_to_delete_anything_early() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    take(&store, json!([requests(START, 60, &[Some(1.0); 600])]), START);
    store.fill_up();
    store.take_in(many(START, 1.0), START).unwrap();
    assert!(!store.tidy(START + 3 * DAY).unwrap());
    assert_eq!((count(&store, "metric_point"), tidied_day(&store)), (600, None));
}

// ── Lists ────────────────────────────────────────────────

#[test]
fn an_empty_list_an_unread_one_and_an_old_one_are_told_apart() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let list = |at: i64, is_complete: bool, keys: &[&str]| {
        let objects: Vec<Value> = keys.iter().map(|key| json!({ "key": key, "groupKey": "g", "level": "WARN", "label": format!("{key} at {at}") })).collect();
        json!([{ "type": "objects", "set": "advisor.security", "target": "supabase@r2", "complete": is_complete, "asOf": iso(at).unwrap(), "objects": objects }])
    };
    let read = |now| store.read(|view| view.objects(SERVICE, "advisor.security", "supabase@r2", now)).unwrap();
    assert_eq!(read(START), None);
    take(&store, list(START, true, &[]), START);
    assert_eq!(read(START).map(|list| (list.is_complete, list.objects.len())), Some((true, 0)));
    assert_eq!(read(START - 1), None, "only the latest is known");
    assert!(read(START + 2 * DAY).is_some() && read(START + 2 * DAY + 1).is_none());

    // Seen, gone, back. An older list that comes late moves only the first time.
    take(&store, list(START + 10, false, &["a"]), START);
    take(&store, list(START + 20, true, &[]), START);
    assert!(read(START + 20).unwrap().objects.is_empty());
    take(&store, list(START + 30, false, &["a"]), START);
    take(&store, list(START + 5, true, &["a", "b"]), START);
    let found = read(START + 30).unwrap();
    let seen: Vec<_> = found.objects.iter().map(|one| (one.object.label.clone(), one.first_seen_ms, one.last_seen_ms)).collect();
    assert_eq!(seen, [(format!("a at {}", START + 30), START + 5, START + 30)]);
}

// ── Stopped in the middle ────────────────────────────────

const KILLED: &str = "STACKMOOA_TEST_KILLED_TIDYING";
const DAYS: i64 = 24;

fn filled(path: &Path) -> Store {
    let store = Store::open(path).unwrap();
    super::take_in_tests::add_service(&store, SERVICE);
    let mut random = Random(11);
    for hour in 0..DAYS * 24 {
        take(&store, hour_of(&mut random, START + hour * HOUR), START);
    }
    store
}

/// Not a test of its own: `tidying_that_is_killed…` starts it as a process and kills that.
#[test]
#[ignore = "is killed while it runs"]
fn tidies_until_killed() {
    let Some(path) = std::env::var_os(KILLED) else { return };
    Store::open(Path::new(&path)).unwrap().tidy(START + (DAYS + 80) * DAY).unwrap();
}

#[test]
fn tidying_that_is_killed_again_and_again_ends_up_the_same() {
    let dir = TempDir::new();
    let (path, calm) = (dir.path().join("killed.db"), dir.path().join("calm.db"));
    let store = filled(&path);
    drop(store);
    std::fs::copy(&path, &calm).unwrap();
    let now = START + (DAYS + 80) * DAY;
    let calm = Store::open(&calm).unwrap();
    let mut stopped = 0;
    let mut before = None;
    for round in 0..30 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "store::condense_tests::tidies_until_killed", "--ignored"])
            .env(KILLED, &path)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        // Long enough to get going, too short to finish at once.
        std::thread::sleep(Duration::from_millis(60 + round * 5));
        stopped += u32::from(child.try_wait().unwrap().is_none());
        child.kill().unwrap();
        child.wait().unwrap();
        let store = Store::open(&path).unwrap();
        if tidied_day(&store).is_some() {
            break;
        }
        // Nothing is lost or counted twice in between either.
        if round % 6 == 0 {
            let recent = START + (DAYS - 4) * DAY;
            assert_same_hours(&calm, &store, recent, recent + DAY);
        }
        let done = dump(&store, "setting");
        if before.as_ref() == Some(&done) {
            continue;
        }
        before = Some(done);
    }
    assert!(stopped >= 3, "only {stopped} were stopped in the middle");
    let store = Store::open(&path).unwrap();
    store.tidy(now).unwrap();
    calm.tidy(now).unwrap();
    for table in ["metric_point", "usual", "setting"] {
        assert_eq!(dump(&store, table), dump(&calm, table), "{table}");
    }
}
