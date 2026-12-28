//! The model knows nothing about condensing. Here a store that is tidied is held against one that never was.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

use super::convert::{DAY, HOUR, MINUTE, iso};
use super::take_in_tests::{NOON, SERVICE, batch, count, new_store, query, requests, sum};
use super::tidy::tidied_day;
use super::trouble_tests::many;
use super::{Answer, Labels, MetricQuery, Span, Store, StoreError, TakeInError, Why};
use crate::contracts::ingest::Presence;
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

fn take(store: &Store, items: Value, now: i64) {
    store.take_in(batch(now, items), now).unwrap();
}

fn tidy(store: &Store, now: i64) {
    assert!(store.tidy(now).unwrap());
}

fn known(store: &Store, from: i64, to: i64) -> (f64, i64) {
    let known = store.read(|view| view.known_sum(SERVICE, &query(), from, to)).unwrap();
    (known.sum, known.known_ms)
}

/// Cuts every series of a batch into pieces of a few cells and sends some of them twice.
fn pieces(random: &mut Random, items: &Value) -> Vec<Value> {
    let mut result = Vec::new();
    for item in items.as_array().unwrap() {
        let start = super::convert::millis(&serde_json::from_value(item["start"].clone()).unwrap()).unwrap();
        let step = item["stepSec"].as_i64().unwrap() * 1000;
        let values = item["values"].as_array().unwrap();
        let mut at = 0;
        while at < values.len() {
            let end = (at + 1 + random.below(17) as usize).min(values.len());
            let mut piece = item.clone();
            piece["start"] = json!(iso(start + at as i64 * step).unwrap());
            piece["values"] = json!(values[at..end]);
            for _ in 0..=random.below(3) / 2 {
                result.insert(random.below(result.len() as u64 + 1) as usize, json!([piece]));
            }
            at = end;
        }
    }
    result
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

fn assert_same(plain: &Store, tidied: &Store, from: i64, to: i64) {
    let is_close = |left: f64, right: f64| (left - right).abs() < 1e-6;
    for start in (from..to).step_by(HOUR as usize) {
        let known = |store: &Store| store.read(|view| view.known_sum(SERVICE, &query(), start, start + HOUR)).unwrap();
        let (left, right) = (known(plain), known(tidied));
        assert!(is_close(left.sum, right.sum) && left.known_ms == right.known_ms, "{start}: {left:?} {right:?}");
        let highest = |store: &Store| {
            let span = Span { agg: Aggregation::Max, window: HOUR, offset: 0, now: start + HOUR, min_known: 0.0, split: None };
            store.read(|view| view.metric(SERVICE, &query(), &span)).unwrap()
        };
        assert_eq!(highest(plain), highest(tidied), "{start}");
        for agg in [Aggregation::Avg, Aggregation::Max] {
            let span = Span { agg, window: HOUR, offset: 0, now: start + HOUR, min_known: 0.0, split: None };
            let read = |store: &Store| store.read(|view| view.metric(SERVICE, &cpu_query(), &span)).unwrap();
            let (left, right) = match (read(plain), read(tidied)) {
                (Answer::Known(left), Answer::Known(right)) => (left, right),
                (left, right) => {
                    assert_eq!(left, right, "{start}");
                    continue;
                }
            };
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
    let mut sent = Vec::new();
    for hour in 0..hours {
        let start = START + hour * HOUR;
        let items = hour_of(&mut random, start);
        // Some hours come up to 17 days later, in pieces, out of order and partly twice.
        if random.below(12) == 0 {
            let late = START + (hour + 1 + random.below(17 * 24) as i64) * HOUR;
            sent.extend(pieces(&mut random, &items).into_iter().zip(1..).map(|(piece, minutes)| (late + minutes * 11 * MINUTE, piece)));
        } else {
            sent.push((start + HOUR, items));
        }
    }
    sent.sort_by_key(|(now, _)| *now);
    let end = START + (hours + 18 * 24) * HOUR;
    let (mut tidied_at, mut tidied_times) = (START, 0);
    for (now, items) in sent {
        take(&plain, items.clone(), now);
        take(&seldom, items.clone(), now);
        take(&tidied, items, now);
        if now - tidied_at >= 5 * HOUR {
            tidy(&tidied, now);
            tidied_at = now;
            tidied_times += 1;
            // Where each kind of cell gives way to the next.
            for age in [14 * DAY, 2 * DAY, 6 * HOUR].into_iter().filter(|_| tidied_times % 5 == 0) {
                let from = (now - age - 3 * HOUR).max(START) / HOUR * HOUR;
                assert_same(&plain, &tidied, from, from + 6 * HOUR);
            }
        }
    }
    assert_same(&plain, &tidied, START, START + hours * HOUR);
    tidy(&tidied, end);
    assert_same(&plain, &tidied, START, START + hours * HOUR);
    assert!(cells(&tidied, 3600) > 0 && cells(&tidied, 1800) > 0);

    // Weeks without tidying end up the same, and doing it twice changes nothing.
    tidy(&seldom, end);
    // What is too old goes a day after a break.
    let end = end + DAY;
    tidy(&seldom, end);
    tidy(&tidied, end);
    assert_same(&plain, &seldom, START, START + hours * HOUR);
    for table in ["metric_point", "usual"] {
        assert_eq!(dump(&seldom, table), dump(&tidied, table), "{table}");
    }
    let before = dump(&tidied, "metric_point");
    tidy(&tidied, end);
    assert_eq!(dump(&tidied, "metric_point"), before);
}

#[test]
fn every_length_is_kept_as_long_as_it_should_be() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let now = START + 16 * DAY;
    for day in 0..16 {
        take(&store, json!([requests(START + day * DAY, 60, &[Some(1.0); 1440])]), now);
    }
    tidy(&store, now);
    assert_eq!((cells(&store, 60), cells(&store, 300), cells(&store, 3600)), (2 * 1440, 12 * 288, 2 * 24));
    assert_eq!(cells_after(&store, 60, now - 2 * DAY - 1), 2 * 1440);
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
    tidy(&store, START + 3 * DAY);
    assert_eq!((cells(&store, 60), cells(&store, 300), cells(&store, 1800)), (0, 2, 0));
    let now = START + 5 * MINUTE;
    assert_eq!(sum(&store, 5 * MINUTE, now), Answer::Unknown(Why::PartlyRead));
    let read = |agg| {
        let span = Span { agg, window: 5 * MINUTE, offset: 0, now, min_known: 0.4, split: None };
        store.read(|view| view.metric(SERVICE, &cpu_query(), &span)).unwrap()
    };
    assert_eq!((read(Aggregation::Avg), read(Aggregation::Max)), (Answer::Known(0.5), Answer::Known(0.9)));
    assert_eq!(read(Aggregation::Min), Answer::Unknown(Why::TooCoarse), "the lowest value is not kept");
    let span = Span { agg: Aggregation::Avg, window: 5 * MINUTE, offset: 0, now, min_known: 0.0, split: None };
    let average = store.read(|view| view.metric(SERVICE, &query(), &span)).unwrap();
    assert_eq!(average, Answer::Unknown(Why::TooCoarse), "nor of how many cells a count was made");
    let one = store.read(|view| view.known_sum(SERVICE, &query(), START, now)).unwrap();
    let several = store.read(|view| view.known_sums(SERVICE, &query(), START, 5 * MINUTE, 1)).unwrap();
    assert_eq!((one.sum, one.known_ms), (11.0, 2 * MINUTE));
    assert_eq!((several[0].sum, several[0].known_ms), (11.0, 2 * MINUTE), "several spans at once say the same as one");
}

#[test]
fn a_half_hour_is_kept_only_if_most_of_it_was_read_and_is_made_anew_when_more_comes() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    take(&store, json!([requests(START, 60, &[Some(1.0); 23])]), START);
    tidy(&store, START + HOUR);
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
        tidy(&store, now);
        let hour = || known(&store, START, START + HOUR);
        assert_eq!(hour(), (60.0, HOUR));

        take(&store, json!([requests(START, 60, &[Some(9.0)])]), now);
        assert_eq!(hour(), (60.0, HOUR), "one minute hides no longer cell");
        tidy(&store, now + 2 * DAY);
        assert_eq!((hour(), cells(&store, 60)), ((60.0, HOUR), 0));

        take(&store, json!([requests(START, 60, &[Some(2.0); 60])]), now + 2 * DAY);
        assert_eq!(hour(), (120.0, HOUR));
        tidy(&store, now + 4 * DAY);
        assert_eq!((hour(), cells(&store, 60)), ((120.0, HOUR), 0));
        let half: f64 =
            store.with(|connection| Ok(connection.query_row("SELECT sum(value) FROM metric_point WHERE step_sec = 1800", [], |row| row.get(0))?)).unwrap();
        assert_eq!(half, 120.0);
    }
}

#[test]
fn it_doesnt_matter_how_late_values_are_cut_into_batches() {
    for days in [3, 20] {
        for cut in 1..5 {
            let dir = TempDir::new();
            let store = new_store(&dir);
            let now = START + days * DAY;
            tidy(&store, now);
            take(&store, json!([requests(now, 60, &[Some(1.0)])]), now);
            tidy(&store, now);
            take(&store, json!([requests(START, 60, &vec![Some(1.0); cut])]), now);
            tidy(&store, now + HOUR);
            take(&store, json!([requests(START + cut as i64 * MINUTE, 60, &vec![Some(1.0); 5 - cut])]), now + HOUR);
            assert_eq!(known(&store, START, START + HOUR), (5.0, 5 * MINUTE));
            // Waits a day for more, then goes the usual way.
            tidy(&store, now + DAY);
            assert_eq!((known(&store, START, START + HOUR), cells(&store, 60)), ((5.0, 5 * MINUTE), 6));
            tidy(&store, now + 26 * HOUR);
            assert_eq!((known(&store, START, START + HOUR), cells(&store, 60)), ((5.0, 5 * MINUTE), 1));
        }
    }
}

/// Tidying keeps the time it began with, and a batch the time it was sent.
#[test]
fn a_batch_and_a_tidying_can_overtake_each_other() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let now = START + 20 * DAY;
    take(&store, json!([requests(now - HOUR, 60, &[Some(1.0)])]), now);
    tidy(&store, now);
    take(&store, json!([requests(START, 60, &[Some(1.0); 3])]), now + 1000);
    tidy(&store, now);
    take(&store, json!([requests(START + 3 * MINUTE, 60, &[Some(1.0); 2])]), now + 2000);
    assert_eq!(known(&store, START, START + HOUR), (5.0, 5 * MINUTE));

    let start = now + HOUR;
    take(&store, json!([requests(start, 60, &[Some(1.0); 23])]), start + 23 * MINUTE);
    tidy(&store, start + 31 * MINUTE);
    take(&store, json!([requests(start + 23 * MINUTE, 60, &[Some(1.0); 7])]), start + 30 * MINUTE - 1);
    assert_eq!(cells(&store, 1800), 1, "the half hour was over for the tidying, not for the batch");
}

#[test]
fn what_came_late_before_a_break_doesnt_hurry_what_comes_after_it() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let now = START + 20 * DAY;
    take(&store, json!([requests(now, 60, &[Some(1.0)])]), now);
    tidy(&store, now);
    take(&store, json!([requests(START + DAY, 60, &[Some(1.0)])]), now);
    let back = now + 8 * DAY;
    take(&store, json!([requests(START, 60, &[Some(1.0); 3])]), back);
    tidy(&store, back);
    take(&store, json!([requests(START + 3 * MINUTE, 60, &[Some(1.0); 2])]), back);
    assert_eq!(known(&store, START, START + HOUR), (5.0, 5 * MINUTE));
}

#[test]
fn a_clock_that_was_ahead_costs_no_new_value() {
    for ahead in [10 * DAY, 20 * DAY] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let now = START + 30 * DAY;
        take(&store, json!([requests(now - HOUR, 60, &[Some(1.0); 60])]), now);
        tidy(&store, now);
        tidy(&store, now + ahead);
        for minute in 0..60 {
            let at = now + minute * MINUTE;
            take(&store, json!([requests(at, 60, &[Some(1.0)])]), at + MINUTE);
            if minute % 20 == 7 {
                tidy(&store, at + MINUTE);
            }
        }
        assert_eq!(known(&store, now - HOUR, now + HOUR), (120.0, 2 * HOUR));
        assert_eq!(cells(&store, 60), 60, "the new minutes are kept as minutes");
        assert_eq!(tidied_day(&store), Some(now / DAY), "the right day is tidied too");
        tidy(&store, now + 3 * DAY);
        assert_eq!((known(&store, now - HOUR, now + HOUR), cells(&store, 60)), ((120.0, 2 * HOUR), 0));
    }
}

#[test]
fn a_late_minute_hides_nothing_while_the_disk_is_full() {
    for days in [3, 20] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let now = START + days * DAY;
        take(&store, json!([requests(START, 60, &[Some(1.0); 60])]), START);
        tidy(&store, now);
        store.fill_up();
        // One late minute alone may still fit into a page that is there. Ten hours of others don't.
        take(&store, json!([requests(START, 60, &[Some(1.0)]), requests(now - 10 * HOUR, 60, &[Some(1.0); 600])]), now);
        assert!(store.waiting_since().is_some());
        assert_eq!(known(&store, START, START + HOUR), (60.0, HOUR));
    }
}

#[test]
fn a_disk_that_fills_up_while_tidying_loses_nothing() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    // Little at first, so that a later piece is the one that needs too much room.
    take(&store, json!([requests(START, 60, &[Some(1.0); 60])]), START);
    for day in 8..19 {
        take(&store, json!([requests(START + day * DAY, 60, &[Some(1.0); 1440])]), START);
    }
    let limit = |spare: i64| {
        let set = |connection: &mut rusqlite::Connection| {
            let pages: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0))?;
            Ok(connection.pragma_update(None, "max_page_count", pages + spare)?)
        };
        store.with(set).unwrap();
    };
    // A little more room each time, until the first piece goes in and the next one doesn't.
    let begun = (1..100).any(|spare| {
        limit(spare);
        assert!(!store.tidy(START + 20 * DAY).unwrap());
        cells(&store, 1800) > 0
    });
    assert!(begun);
    assert_eq!(known(&store, START, START + 19 * DAY), (60.0 + 11.0 * 1440.0, HOUR + 11 * DAY));
    limit(1000);
    tidy(&store, START + 20 * DAY);
    assert_eq!((known(&store, START, START + 19 * DAY), cells(&store, 60)), ((60.0 + 11.0 * 1440.0, HOUR + 11 * DAY), 1440));
}

#[test]
fn a_new_series_doesnt_inherit_how_far_a_removed_one_was() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    take(&store, json!([requests(START, 60, &[Some(1.0); 60])]), START);
    tidy(&store, START + 30 * DAY);
    store.remove_service(SERVICE).unwrap();
    super::take_in_tests::add_service(&store, SERVICE);
    let now = START + 30 * DAY;
    take(&store, json!([cpu(START, 60, &[Some(0.5); 10])]), now);
    tidy(&store, now);
    assert_eq!(cells(&store, 60), 0, "it is new, so nothing of it is late");
}

#[test]
fn a_piece_that_fails_leaves_everything_as_it_was() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    take(&store, json!([requests(START, 60, &[Some(1.0); 60])]), START);
    let before = dump(&store, "metric_point");
    let run = |sql: &str| store.with(|connection| Ok(connection.execute_batch(sql)?)).unwrap();
    run("CREATE TRIGGER fails BEFORE DELETE ON metric_point BEGIN SELECT raise(ABORT, 'made up'); END");
    // Half hours are made first, on their own. So it is the second round that fails halfway.
    assert!(store.tidy(START + 3 * DAY).is_err());
    let after: Vec<_> = dump(&store, "metric_point").into_iter().filter(|row| !row.contains("Integer(1800)")).collect();
    assert_eq!(after, before);
    run("DROP TRIGGER fails");
    tidy(&store, START + 3 * DAY);
    assert_eq!((known(&store, START, START + HOUR), cells(&store, 60)), ((60.0, HOUR), 0));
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
    store.tidy(now - DAY).unwrap();
    store.tidy(now).unwrap();
    assert_eq!([count(&store, "event"), count(&store, "inventory_object"), count(&store, "monitor_run"), count(&store, "metric_point")], [3, 2, 1, 2]);
    store.tidy(now + 1).unwrap();
    assert_eq!(count(&store, "event"), 3, "once a day is enough");
    store.tidy(now + DAY).unwrap();
    assert_eq!([count(&store, "event"), count(&store, "inventory_object"), count(&store, "monitor_run"), count(&store, "metric_point")], [2, 1, 0, 0]);
    assert_eq!(tidied_day(&store), Some((now + DAY) / DAY));
}

#[test]
fn a_clock_that_was_far_ahead_deletes_nothing() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    take(&store, json!([requests(START, 3600, &[Some(1.0)])]), START);
    tidy(&store, START + DAY);
    tidy(&store, START + 200 * DAY);
    tidy(&store, START + 2 * DAY);
    assert_eq!(count(&store, "metric_point"), 1);
    // After a real break it goes a day later.
    tidy(&store, START + 200 * DAY);
    tidy(&store, START + 201 * DAY);
    assert_eq!(count(&store, "metric_point"), 0);
}

/// 80 days of hours, tidied every day.
fn eighty_days(dir: &TempDir) -> (Store, i64) {
    let store = new_store(dir);
    take(&store, json!([requests(START, 3600, &[Some(1.0); 80 * 24])]), START + 80 * DAY);
    for day in 77..80 {
        tidy(&store, START + day * DAY + HOUR);
    }
    (store, START + 80 * DAY)
}

#[test]
fn a_clock_that_was_wrong_for_less_than_a_day_deletes_nothing() {
    // Just before midnight UTC, wrong in two ways one after the other, and a second time after it was right.
    let wrong: [&[i64]; 3] = [&[200 * DAY - 10 * MINUTE, 200 * DAY + 10 * MINUTE], &[200 * DAY, 400 * DAY], &[30 * DAY, DAY, 200 * DAY, 200 * DAY + 23 * HOUR]];
    for ahead in wrong {
        let dir = TempDir::new();
        let (store, now) = eighty_days(&dir);
        for ahead in ahead {
            tidy(&store, now + ahead);
            assert_eq!(cells(&store, 3600), 80 * 24, "{ahead}");
        }
        tidy(&store, now + DAY + HOUR);
        assert_eq!(cells(&store, 3600), 80 * 24);
    }
}

#[test]
fn a_real_break_only_puts_the_deleting_off_for_a_day() {
    let dir = TempDir::new();
    let (store, now) = eighty_days(&dir);
    tidy(&store, now + 100 * DAY);
    assert_eq!(cells(&store, 3600), 80 * 24);
    tidy(&store, now + 101 * DAY);
    assert_eq!(cells(&store, 3600), 0);
}

#[test]
fn who_opens_the_app_every_third_day_keeps_nothing_for_ever() {
    let dir = TempDir::new();
    let (store, now) = eighty_days(&dir);
    for visit in 1..=60 {
        let now = now + visit * 3 * DAY;
        tidy(&store, now);
        // What was too old at the visit before.
        let too_old = (now - 3 * DAY - 90 * DAY - START).div_euclid(HOUR).clamp(0, 80 * 24);
        assert_eq!(cells(&store, 3600), 80 * 24 - too_old, "{visit}");
    }
    assert_eq!(cells(&store, 3600), 0);
}

#[test]
fn late_values_that_never_stop_are_folded_after_a_week() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let begin = START + 30 * DAY;
    take(&store, json!([requests(begin - HOUR, 60, &[Some(1.0); 60])]), begin);
    tidy(&store, begin);
    for hour in 1..=8 * 24 {
        let now = begin + hour * HOUR;
        take(&store, json!([requests(START + hour * HOUR, 60, &[Some(1.0); 60])]), now);
        tidy(&store, now);
        assert!(cells(&store, 60) <= 60 * (7 * 24 + 1));
    }
    assert_eq!(known(&store, START, begin), (60.0 * (8.0 * 24.0 + 1.0), (8 * 24 + 1) * HOUR));
}

#[test]
fn half_hours_go_after_35_days() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    take(&store, json!([requests(START, 1800, &[Some(1.0), Some(2.0)])]), START);
    tidy(&store, START + 35 * DAY);
    assert_eq!(cells(&store, 1800), 2);
    tidy(&store, START + 36 * DAY);
    assert_eq!(cells(&store, 1800), 0);
}

#[test]
fn the_table_of_usual_values_says_what_reading_says() {
    for (days, learnt) in [(5, false), (9, true), (30, true)] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let mut random = Random(days as u64);
        let values: Vec<Option<f64>> = (0..days * 48 + 9).map(|_| (days == 30 || random.below(20) > 0).then(|| random.below(500) as f64)).collect();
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
        let most: i64 = store.with(|connection| Ok(connection.query_row("SELECT max(days) FROM usual", [], |row| row.get(0))?)).unwrap();
        assert!(most <= days, "today isn't over yet");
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

/// The disk can fill up between two pieces of a tidying that has begun.
#[test]
fn a_tidying_stops_as_soon_as_batches_wait() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.fill_up();
    assert!(store.take_in(many(NOON, 1.0), NOON).unwrap().is_waiting);
    let result = store.piece(|_| -> Result<(), _> { panic!("nothing may be deleted now") });
    assert!(matches!(result, Err(StoreError::Full)));
}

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
/// The days before are too old when it is tidied, 80 days after the last one.
const FIRST_KEPT: i64 = 14;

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
    let (mut halfway, mut before) = (0, Vec::new());
    for round in 0..40 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "store::condense_tests::tidies_until_killed", "--ignored"])
            .env(KILLED, &path)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        // As soon as it got further than the one before, and then a little more.
        let watching = rusqlite::Connection::open(&path).unwrap();
        let far = || watching.query_row("SELECT group_concat(value_json) FROM setting", [], |row| row.get::<_, Option<String>>(0)).unwrap_or_default();
        let from = far();
        while far() == from && child.try_wait().unwrap().is_none() {}
        std::thread::sleep(Duration::from_millis(round % 5));
        drop(watching);
        child.kill().unwrap();
        child.wait().unwrap();
        let store = Store::open(&path).unwrap();
        if tidied_day(&store).is_some() {
            break;
        }
        let done = dump(&store, "setting");
        if done != before {
            // It got further and isn't finished. Nothing is lost or counted twice in between either.
            halfway += 1;
            let day = START + (FIRST_KEPT + halfway % (DAYS - FIRST_KEPT)) * DAY;
            assert_same(&calm, &store, day, day + DAY);
            before = done;
        }
    }
    assert!(halfway >= 3, "stopped only {halfway} times in the middle");
    let store = Store::open(&path).unwrap();
    store.tidy(now).unwrap();
    calm.tidy(now).unwrap();
    for table in ["metric_point", "usual", "setting"] {
        assert_eq!(dump(&store, table), dump(&calm, table), "{table}");
    }
}

fn warnings(at: i64, is_complete: bool, keys: &[&str]) -> Value {
    let objects: Vec<Value> = keys.iter().map(|key| json!({ "key": key, "groupKey": "g", "level": "WARN", "label": key })).collect();
    json!([{ "type": "objects", "set": "advisor.security", "target": "supabase@r2", "complete": is_complete, "asOf": iso(at).unwrap(), "objects": objects }])
}

fn warnings_now(store: &Store, now: i64) -> Option<(bool, usize)> {
    let list = store.read(|view| view.objects(SERVICE, "advisor.security", "supabase@r2", now)).unwrap();
    list.map(|list| (list.is_complete, list.objects.len()))
}

#[test]
fn a_list_read_to_its_end_long_ago_is_not_complete_now() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    take(&store, warnings(START, true, &[]), START);
    for day in 1..=30 {
        let now = START + day * DAY;
        take(&store, warnings(now, false, &[]), now);
        assert_eq!(warnings_now(&store, now), Some((day <= 2, 0)), "{day}");
    }
    let now = START + 31 * DAY;
    take(&store, warnings(now, true, &[]), now);
    assert_eq!(warnings_now(&store, now), Some((true, 0)));
}

#[test]
fn a_list_from_the_future_is_refused() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let refused = store.take_in(batch(START, warnings(START + 10 * DAY, true, &[])), START);
    assert!(matches!(refused, Err(TakeInError::Invalid(_))), "{refused:?}");
    for day in 0..=11 {
        let now = START + day * DAY;
        take(&store, warnings(now, true, &["open"]), now);
        assert_eq!(warnings_now(&store, now), Some((true, 1)), "{day}");
    }
}

#[test]
fn the_newest_deployment_of_a_project_is_never_too_old() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let live = |id: &str, target: &str, at: i64| {
        json!({ "type": "event", "id": id, "kind": "deployment.live", "sourceId": id, "at": iso(at).unwrap(), "endAt": iso(at).unwrap(), "target": target,
            "itemId": null, "severity": "info", "confidence": "confirmed", "message": { "key": "event.deployment.live" } })
    };
    let read = |collector: &str, at: i64| {
        json!({ "type": "topology", "collector": collector, "group": { "id": "vercel@r1", "provider": "vercel" }, "asOf": iso(at).unwrap(), "complete": true,
            "places": [], "calls": [] })
    };
    let events = [live("old", "site@r1", START), live("new", "site@r1", START + 2 * DAY), live("other", "site@r3", START + DAY)];
    // The functions of the first deployment were read, those of the second never.
    take(&store, json!([read("vercel.deployment_detail", START + DAY), events[0], events[1], events[2]]), START + 3 * DAY);

    for day in 90..=100 {
        let now = START + day * DAY;
        take(&store, json!([read("vercel.project", now)]), now);
        tidy(&store, now);
    }

    let now = START + 100 * DAY;
    let kept = store.read(|view| view.events_between(SERVICE, i64::MIN, now)).unwrap();
    assert_eq!(kept.iter().map(|event| event.id.as_str()).collect::<Vec<_>>(), ["other", "new"]);
    let map = store.read(|view| view.map(SERVICE, now)).unwrap();
    let functions = map.nodes.iter().find(|node| node.id.0 == "functions@r1").unwrap();
    assert_eq!(functions.presence, Presence::Unknown, "\"not in use\" does not come back");
}
