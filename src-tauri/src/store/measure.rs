//! How large and how fast a full store is: 120 series over 90 days, in the cells that are left after condensing.
//!
//! `cargo test --release --lib store::measure -- --ignored --nocapture`

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rusqlite::params;
use serde_json::json;

use super::convert::{DAY, HOUR, MINUTE, iso};
use super::take_in_tests::{NOON, SERVICE, batch, new_store};
use super::{Answer, Labels, MIN_KNOWN_RATIO, MetricQuery, Span, Store};
use crate::contracts::rules::{Aggregation, UsualPick};
use crate::testing::TempDir;

const SERIES: i64 = 120;
/// Step and how far back it goes.
const KEPT: [(i64, i64); 4] = [(MINUTE, 2 * DAY), (5 * MINUTE, 14 * DAY), (HOUR, 90 * DAY), (30 * MINUTE, 35 * DAY)];
const ALLOWED: Duration = Duration::from_millis(100);

fn target(index: i64) -> String {
    format!("function-{index}@r1")
}

fn fill(store: &Store) {
    store
        .with(|connection| {
            let transaction = connection.transaction()?;
            for index in 0..SERIES {
                transaction.execute(
                    "INSERT INTO metric_series (id, service_id, metric, target_id, quality) VALUES (?1, ?2, 'http.requests', ?3, 'measured')",
                    params![index + 1, SERVICE, target(index)],
                )?;
                let mut finer = 0;
                for (step, back) in KEPT {
                    // Half hours are a copy beside the others, the rest follow one another.
                    let until = if step == 30 * MINUTE { 0 } else { finer };
                    transaction.execute(
                        "WITH RECURSIVE cell (at) AS (SELECT ?3 UNION ALL SELECT at + ?2 FROM cell WHERE at + 2 * ?2 <= ?4)
                         INSERT INTO metric_point (series_id, step_sec, at_ms, value, known_sec) SELECT ?1, ?2 / 1000, at, abs(random() % 1000) / 7.0, ?2 / 1000 FROM cell",
                        params![index + 1, step, NOON - back, NOON - until],
                    )?;
                    finer = back;
                }
            }
            Ok(transaction.commit()?)
        })
        .unwrap();
}

fn collect(store: &Store, at: i64) -> Duration {
    let items: Vec<_> = (0..SERIES)
        .map(|index| {
            json!({ "type": "metric", "metric": "http.requests", "target": target(index), "start": iso(at - 5 * MINUTE).unwrap(), "stepSec": 60, "values": [1, 2, 3, 4, 5], "quality": "measured" })
        })
        .collect();
    let incoming = batch(at, json!(items));
    let start = Instant::now();
    store.take_in(incoming, at).unwrap();
    start.elapsed()
}

fn sums(store: &Store, window: i64, now: i64) -> Duration {
    let start = Instant::now();
    store
        .read(|view| {
            for index in 0..SERIES {
                let query = MetricQuery { metric: "http.requests".into(), target: target(index), dims: Labels::new() };
                let span = Span { agg: Aggregation::Sum, window, offset: 0, now, min_known: MIN_KNOWN_RATIO, split: None };
                assert!(matches!(view.metric(SERVICE, &query, &span)?, Answer::Known(_)));
            }
            Ok(())
        })
        .unwrap();
    start.elapsed()
}

/// How long the work takes, and the slowest of what goes on beside it.
fn beside(other: impl Fn() -> Duration + Sync, work: impl FnOnce() -> bool) -> (Duration, Duration) {
    let is_done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let beside = scope.spawn(|| {
            let mut slowest = other();
            while !is_done.load(Ordering::Relaxed) {
                slowest = slowest.max(other());
            }
            slowest
        });
        let start = Instant::now();
        assert!(work());
        let took = start.elapsed();
        is_done.store(true, Ordering::Relaxed);
        (took, beside.join().unwrap())
    })
}

fn a_whole_hour(store: &Store, start: i64) {
    let items: Vec<_> = (0..SERIES)
        .map(|index| {
            json!({ "type": "metric", "metric": "http.requests", "target": target(index), "start": iso(start).unwrap(), "stepSec": 60, "values": vec![7; 60], "quality": "measured" })
        })
        .collect();
    store.take_in(batch(start + HOUR, json!(items)), start + HOUR).unwrap();
}

fn usual(store: &Store, now: i64) -> Duration {
    let query = MetricQuery { metric: "http.requests".into(), target: target(5), dims: Labels::new() };
    let start = Instant::now();
    assert!(store.read(|view| view.usual(SERVICE, &query, 30 * MINUTE, now, UsualPick::Max)).unwrap().is_some());
    start.elapsed()
}

/// While the disk is full: how long a question can stand still while the oldest batches are thrown away.
#[test]
#[ignore = "measures for a few seconds, in a release build"]
fn questions_go_on_while_batches_are_given_up() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    collect(&store, NOON);
    store.fill_up();
    // Close to the limit for values: 120 series, five values each, 300 times.
    for index in 1..=300 {
        collect(&store, NOON + index * 20_000);
    }
    assert!(store.waiting_since().is_some());
    let is_done = AtomicBool::new(false);
    let (slowest, took) = std::thread::scope(|scope| {
        let reading = scope.spawn(|| {
            let mut slowest = Duration::ZERO;
            while !is_done.load(Ordering::Relaxed) {
                let start = Instant::now();
                store.read(|view| view.off_times(0, NOON, NOON)).unwrap();
                slowest = slowest.max(start.elapsed());
            }
            slowest
        });
        let start = Instant::now();
        assert_eq!(store.alive(NOON + 2 * HOUR + 5 * MINUTE).unwrap().len(), 1);
        let took = start.elapsed();
        is_done.store(true, Ordering::Relaxed);
        (reading.join().unwrap(), took)
    });
    println!("giving up took {took:?}, a question meanwhile {slowest:?} at most");
    assert!(slowest < ALLOWED);
}

#[test]
#[ignore = "measures for about a minute, in a release build"]
fn a_full_store_is_fast_enough() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    fill(&store);
    let rows = super::take_in_tests::count(&store, "metric_point");
    store.with(|connection| Ok(connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?)).unwrap();
    let size = std::fs::metadata(dir.path().join("stackmooa.db")).unwrap().len();
    println!("{rows} points, {} MB", size / 1024 / 1024);
    let collected: Vec<Duration> = (1..=20).map(|minute| collect(&store, NOON + minute * MINUTE)).collect();
    println!("one collection: {:?} at most", collected.iter().max().unwrap());
    let now = NOON + 20 * MINUTE;
    println!("sums of an hour: {:?}, of a day: {:?}, of a week: {:?}", sums(&store, HOUR, now), sums(&store, DAY, now), sums(&store, 7 * DAY, now));
    println!("one usual value: {:?}", usual(&store, now));

    let (_, slowest) = beside(
        || sums(&store, HOUR, now),
        || {
            for minute in 21..=120 {
                collect(&store, NOON + minute * MINUTE);
            }
            true
        },
    );
    println!("all sums of an hour while collecting: {slowest:?} at most");
    assert!(slowest < ALLOWED);

    // The first time everything is worked through, afterwards only what a day brought.
    let now = NOON + 2 * HOUR;
    let (first, slowest) = beside(|| sums(&store, HOUR, now), || store.tidy(now).unwrap());
    println!("tidying for the first time: {first:?}, meanwhile all sums of an hour: {slowest:?} at most");
    assert!(slowest < ALLOWED);
    for hour in 1..=24 {
        a_whole_hour(&store, NOON + (hour + 1) * HOUR);
    }
    let now = NOON + 26 * HOUR;
    let (daily, slowest) = beside(|| sums(&store, HOUR, now), || store.tidy(now).unwrap());
    println!("tidying after a day: {daily:?}, meanwhile all sums of an hour: {slowest:?} at most");
    assert!(slowest < ALLOWED);
    let (daily, slowest) = beside(|| collect(&store, now), || store.tidy(now + DAY).unwrap());
    println!("tidying after a day without values: {daily:?}, meanwhile one collection: {slowest:?} at most");
    assert!(slowest < ALLOWED);
    println!("{} points at the end", super::take_in_tests::count(&store, "metric_point"));
}
