//! The app stopped, the disk full, the file broken: caused on purpose.

use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use rusqlite::Connection;
use serde_json::{Value, json};

use super::convert::{DAY, HOUR, MINUTE, iso};
use super::rescue::{self, Fresh};
use super::take_in_tests::{NOON, SERVICE, add_service, batch, count, new_store, query, requests, sum};
use super::{
    Answer, GivenUp, Incoming, MetricQuery, OffTime, Progress, SecretRefs, Span, StartOverError, Store, StoreError, TakeInError, Waited, Waiting, Why,
};
use crate::contracts::rules::Aggregation;
use crate::testing::TempDir;

// ── Switched off ─────────────────────────────────────────

fn off(store: &Store, from: i64, to: i64, now: i64) -> Vec<(i64, i64)> {
    let times = store.read(|view| view.off_times(from, to, now)).unwrap();
    times.into_iter().map(|OffTime { from, to }| (from, to)).collect()
}

#[test]
fn a_silence_of_more_than_three_minutes_is_time_switched_off() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    assert_eq!(off(&store, 0, NOON, NOON), [], "before its first start there is nothing to say");
    let start = NOON + HOUR;
    for minute in [0, 1, 4, 8, 9] {
        store.alive(start + minute * MINUTE).unwrap();
    }
    let gap = (start + 4 * MINUTE, start + 8 * MINUTE);
    assert_eq!(count(&store, "monitor_run"), 2);
    assert_eq!(off(&store, 0, i64::MAX, start + 12 * MINUTE), [gap]);
    assert_eq!(off(&store, 0, i64::MAX, start + 13 * MINUTE), [gap, (start + 9 * MINUTE, start + 13 * MINUTE)]);
    assert_eq!(off(&store, gap.0 + 1, gap.1 - 1, gap.1), [(gap.0 + 1, gap.1 - 1)]);
    // The clock was wrong and is set back: what came after that moment never happened.
    store.alive(start + 2 * MINUTE).unwrap();
    assert_eq!(off(&store, 0, i64::MAX, start + 12 * MINUTE), [(start + 2 * MINUTE, start + 12 * MINUTE)]);
}

/// The app was on, only nothing could be written.
#[test]
fn minutes_that_could_not_be_written_are_not_time_switched_off() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.alive(NOON).unwrap();
    // One trouble after the other: the disk is full, and once it has room writing fails for another reason.
    store.fill_up();
    store.alive(NOON + MINUTE).unwrap();
    make_room(&store);
    sql(&store, "CREATE TRIGGER trouble BEFORE UPDATE ON monitor_run BEGIN SELECT RAISE(ABORT, 'trouble'); END;");
    for minute in 2..=20 {
        assert!(store.alive(NOON + minute * MINUTE).is_err());
    }
    assert_eq!(off(&store, 0, i64::MAX, NOON + 21 * MINUTE), [], "also while it still fails");
    sql(&store, "DROP TRIGGER trouble;");
    store.alive(NOON + 21 * MINUTE).unwrap();
    assert_eq!(count(&store, "monitor_run"), 1);
    // The PC slept while writing failed: that is a gap all the same.
    sql(&store, "CREATE TRIGGER trouble BEFORE UPDATE ON monitor_run BEGIN SELECT RAISE(ABORT, 'trouble'); END;");
    assert!(store.alive(NOON + 22 * MINUTE).is_err());
    sql(&store, "DROP TRIGGER trouble;");
    store.alive(NOON + 40 * MINUTE).unwrap();
    let gap = (NOON + 22 * MINUTE, NOON + 40 * MINUTE);
    assert_eq!(off(&store, 0, i64::MAX, NOON + 40 * MINUTE), [gap]);
    drop(store);
    let store = Store::open(&dir.path().join("stackmooa.db")).unwrap();
    assert_eq!(off(&store, 0, i64::MAX, NOON + 41 * MINUTE), [gap], "the same after the next start");
}

/// Hours without writing, with sleeps and a clock that jumps in between: the store knows all of it and may forget nothing.
#[test]
fn what_was_on_between_two_pauses_is_kept_until_it_can_be_written() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let at = |minute: i64| NOON + minute * MINUTE;
    store.alive(at(0)).unwrap();
    sql(&store, "CREATE TRIGGER trouble BEFORE INSERT ON monitor_run BEGIN SELECT RAISE(ABORT, 'trouble'); END;");
    sql(&store, "CREATE TRIGGER more BEFORE UPDATE ON monitor_run BEGIN SELECT RAISE(ABORT, 'trouble'); END;");
    for minute in (1..=300).chain(310..=320).chain(400..=410) {
        assert!(store.alive(at(minute)).is_err());
    }
    let gaps = [(at(300), at(310)), (at(320), at(400))];
    assert_eq!(off(&store, 0, i64::MAX, at(411)), gaps, "while it still fails");
    // The first stretch can be written, the next one not: nothing may be there twice afterwards.
    sql(&store, "DROP TRIGGER more;");
    assert!(store.alive(at(411)).is_err());
    assert_eq!(off(&store, 0, i64::MAX, at(411)), gaps);
    sql(&store, "DROP TRIGGER trouble;");
    store.alive(at(412)).unwrap();
    store.alive(at(413)).unwrap();
    assert_eq!(count(&store, "monitor_run"), 3);
    drop(store);
    let store = Store::open(&dir.path().join("stackmooa.db")).unwrap();
    assert_eq!(off(&store, 0, i64::MAX, at(414)), gaps, "after the next start");
    // The clock was ahead and is set back while nothing can be written: the later clock counts, as always.
    sql(&store, "CREATE TRIGGER trouble BEFORE INSERT ON monitor_run BEGIN SELECT RAISE(ABORT, 'trouble'); END;");
    for minute in [500, 501, 430, 431] {
        assert!(store.alive(at(minute)).is_err());
    }
    let expected = [gaps[0], gaps[1], (at(413), at(430))];
    assert_eq!(off(&store, 0, i64::MAX, at(432)), expected);
    sql(&store, "DROP TRIGGER trouble;");
    store.alive(at(432)).unwrap();
    assert_eq!(off(&store, 0, i64::MAX, at(432)), expected);
}

#[test]
fn the_first_minutes_count_from_the_start_even_if_nothing_could_be_written_then() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.alive(NOON - HOUR).unwrap();
    drop(store);
    let store = Store::open(&dir.path().join("stackmooa.db")).unwrap();
    sql(&store, "CREATE TRIGGER trouble BEFORE INSERT ON monitor_run BEGIN SELECT RAISE(ABORT, 'trouble'); END;");
    for minute in 0..10 {
        assert!(store.alive(NOON + minute * MINUTE).is_err());
    }
    let gap = (NOON - HOUR, NOON);
    assert_eq!(off(&store, 0, i64::MAX, NOON + 10 * MINUTE), [gap]);
    sql(&store, "DROP TRIGGER trouble;");
    store.alive(NOON + 10 * MINUTE).unwrap();
    drop(store);
    let store = Store::open(&dir.path().join("stackmooa.db")).unwrap();
    assert_eq!(off(&store, 0, i64::MAX, NOON + 11 * MINUTE), [gap]);
}

// ── Stopped in the middle ────────────────────────────────

const KILLED: &str = "STACKMOOA_TEST_KILLED_STORE";
const PER_BATCH: usize = 400;

fn numbered(index: i64) -> Incoming {
    let progress = Progress { collector_id: "c".into(), target_id: "t".into(), next_ms: index, cursor: Value::Null, follows: Value::Null, failures: 0 };
    let start = NOON + index * PER_BATCH as i64 * MINUTE;
    Incoming { progress: Some(progress), ..batch(NOON, json!([requests(start, 60, &[Some(1.0); PER_BATCH])])) }
}

fn next_index(store: &Store) -> i64 {
    store.read(|view| view.progress(SERVICE, "c", "t")).unwrap().map_or(0, |progress| progress.next_ms + 1)
}

/// Not a test of its own: `nothing_is_lost_or_doubled…` starts it as a process and kills that.
#[test]
#[ignore = "runs until it is killed"]
fn takes_in_until_killed() {
    let Some(path) = std::env::var_os(KILLED) else { return };
    let store = Store::open(Path::new(&path)).unwrap();
    let mut index = next_index(&store);
    loop {
        store.take_in(numbered(index), NOON).unwrap();
        index += 1;
    }
}

#[test]
fn nothing_is_lost_or_doubled_when_the_app_is_killed_while_taking_in() {
    let dir = TempDir::new();
    let path = dir.path().join("stackmooa.db");
    drop(new_store(&dir));
    let mut done = 0;
    for round in 0..6 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "store::trouble_tests::takes_in_until_killed", "--ignored"])
            .env(KILLED, &path)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let reader = super::open_reader(&path).unwrap();
        let goes_on = || reader.query_row("SELECT count(*) FROM collector_state WHERE next_ms > ?1", [done], |row| row.get::<_, i64>(0)).unwrap() > 0;
        while !goes_on() {
            assert!(child.try_wait().unwrap().is_none(), "the child ended by itself");
            std::thread::sleep(Duration::from_millis(2));
        }
        std::thread::sleep(Duration::from_millis(round * 7));
        child.kill().unwrap();
        child.wait().unwrap();
        drop(reader);

        let store = Store::open(&path).unwrap();
        let batches = next_index(&store);
        assert!(batches > done);
        assert_eq!(count(&store, "metric_point"), batches * PER_BATCH as i64, "a batch is there whole, with its cursor, or not at all");
        done = batches;
    }
}

// ── Disk full ────────────────────────────────────────────

fn make_room(store: &Store) {
    store.with(|connection| Ok(connection.pragma_update(None, "max_page_count", 1_000_000)?)).unwrap();
}

/// Too much for the free space inside the pages the file already has.
pub fn many(start: i64, value: f64) -> Incoming {
    batch(start, json!([requests(start - 500 * MINUTE, 60, &[Some(value); 500])]))
}

#[test]
fn a_full_disk_is_bridged_in_memory_and_written_in_order_later() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.alive(NOON).unwrap();
    store.take_in(batch(NOON, json!([requests(NOON - 501 * MINUTE, 60, &[Some(7.0)])])), NOON).unwrap();
    store.fill_up();
    assert_eq!(store.waiting_since(), None);

    let taken = store.take_in(many(NOON, 1.0), NOON).unwrap();
    assert!(taken.is_waiting);
    assert_eq!(store.waiting_since(), Some(NOON));
    // The same cells again: the later value has to win on the disk too.
    let corrected = batch(NOON, json!([requests(NOON - 2 * MINUTE, 60, &[Some(10.0), Some(20.0)])]));
    assert!(store.take_in(corrected, NOON + 1).unwrap().is_waiting);
    store.alive(NOON + MINUTE).unwrap();
    let expected = Answer::Known(7.0 + 498.0 + 30.0);
    assert_eq!(sum(&store, 501 * MINUTE, NOON), expected, "answers as if it were stored");
    assert_eq!(count(&store, "metric_point"), 1);
    assert_eq!(off(&store, 0, i64::MAX, NOON + MINUTE), []);

    // Longer than the silence that means "switched off".
    for minute in 2..=8 {
        store.alive(NOON + minute * MINUTE).unwrap();
    }
    make_room(&store);
    store.alive(NOON + 8 * MINUTE + 59_999).unwrap();
    assert!(store.waiting_since().is_some(), "tried once a minute");
    store.alive(NOON + 9 * MINUTE).unwrap();
    assert_eq!(store.waiting_since(), None);
    assert_eq!(count(&store, "metric_point"), 501);
    assert_eq!(sum(&store, 501 * MINUTE, NOON), expected);
    drop(store);
    let store = Store::open(&dir.path().join("stackmooa.db")).unwrap();
    assert_eq!(sum(&store, 501 * MINUTE, NOON), expected);
    assert_eq!(count(&store, "monitor_run"), 1);
    assert_eq!(off(&store, 0, i64::MAX, NOON + 9 * MINUTE), []);
}

/// The number of rows on the disk itself.
fn on_disk(store: &Store) -> [i64; 5] {
    ["metric_point", "fact", "event", "coverage", "collector_state"].map(|table| count(store, table))
}

#[test]
fn everything_that_waits_is_read_and_wins_over_the_disk() {
    let mixed = |name: &str, at: i64| {
        let time = iso(at).unwrap();
        let items = json!([
            requests(NOON - 2 * MINUTE, 60, &[Some(at as f64 % 7.0), Some(1.0)]),
            { "type": "fact", "fact": "supabase.plan", "target": "supabase@r2", "value": name, "at": time },
            { "type": "event", "id": format!("deployment.live:{name}@1"), "kind": "deployment.live", "sourceId": name, "at": time, "endAt": null,
                "target": "site@r1", "itemId": null, "severity": "info", "confidence": "confirmed", "message": { "key": "event.deployment.live", "params": {} } },
            { "type": "coverage", "itemId": "SB-4", "target": "data_api@r2", "capability": "on", "reading": "ok", "reason": null,
                "lastSuccessAt": time, "lastAttemptAt": time, "staleAfter": iso(at + DAY).unwrap() },
        ]);
        let progress = Progress {
            collector_id: "c".into(),
            target_id: "t".into(),
            next_ms: at,
            cursor: json!(name),
            follows: if name == "old" { Value::Null } else { json!("old") },
            failures: 0,
        };
        Incoming { progress: Some(progress), ..batch(at, items) }
    };
    let look = |store: &Store| {
        let view = |view: &super::Snapshot<'_>| {
            Ok((
                view.fact(SERVICE, "supabase.plan", "supabase@r2", NOON + HOUR)?,
                view.events_between(SERVICE, 0, NOON + HOUR)?,
                view.coverage(SERVICE, NOON + HOUR)?,
                view.progress(SERVICE, "c", "t")?,
            ))
        };
        (store.read(view).unwrap(), sum(store, 2 * MINUTE, NOON))
    };
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.take_in(mixed("old", NOON), NOON).unwrap();
    let old = look(&store);
    store.fill_up();
    store.take_in(Incoming { service_id: SERVICE.into(), ..many(NOON - DAY, 1.0) }, NOON).unwrap();
    store.take_in(mixed("new", NOON + 1), NOON).unwrap();
    assert_eq!(on_disk(&store), [2, 1, 1, 1, 1]);
    let new = look(&store);
    assert_ne!(new.1, old.1);
    assert_eq!(new.0.1.len(), 2);
    assert_eq!(new.0.3.as_ref().unwrap().cursor, json!("new"));
    make_room(&store);
    store.alive(NOON + MINUTE).unwrap();
    assert_eq!(on_disk(&store), [502, 1, 2, 1, 1]);
    assert_eq!(look(&store), new);
}

fn sql(store: &Store, text: &str) {
    store.with(|connection| Ok(connection.execute_batch(text)?)).unwrap();
}

#[test]
fn other_trouble_is_told_as_what_it_is_and_what_waits_stays() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.fill_up();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    make_room(&store);
    sql(&store, "CREATE TRIGGER trouble BEFORE INSERT ON metric_point BEGIN SELECT RAISE(ABORT, 'trouble'); END;");
    let next = many(NOON + 500 * MINUTE, 1.0);
    // Every call is told, not only one a minute, also long after the two hours.
    for now in [NOON + MINUTE, NOON + MINUTE + 1, NOON + 9 * HOUR] {
        assert!(matches!(store.take_in(next.clone(), now), Err(TakeInError::Store(StoreError::Other(_)))));
        assert!(matches!(store.alive(now), Err(StoreError::Other(_))));
    }
    assert_eq!(store.waiting_since(), Some(NOON));
    assert_eq!(sum(&store, HOUR, NOON), Answer::Known(60.0));
    assert_eq!(count(&store, "metric_point"), 0);
    sql(&store, "DROP TRIGGER trouble;");
    // The clock is set back meanwhile. That must not stop the trying.
    let taken = store.take_in(next, NOON - HOUR).unwrap();
    assert!(!taken.is_waiting && taken.given_up.is_empty());
    assert_eq!((store.waiting_since(), count(&store, "metric_point")), (None, 1000));
}

#[test]
fn a_file_that_breaks_while_the_disk_is_full_is_told_as_broken() {
    // Before anything waits a small table is read, afterwards the points are written.
    for (table, waits_before) in [("event", false), ("metric_point", true)] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        store.take_in(many(NOON - DAY, 1.0), NOON).unwrap();
        store.with(|connection| Ok(connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?)).unwrap();
        store.fill_up();
        if waits_before {
            assert!(store.take_in(many(NOON, 1.0), NOON).unwrap().is_waiting);
            make_room(&store);
        }
        store.with(|connection| Ok(connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?)).unwrap();
        damage_open(&dir.path().join("stackmooa.db"), table);
        sql(&store, "PRAGMA shrink_memory");
        let taken = store.take_in(many(NOON, 1.0), NOON + MINUTE);
        assert!(matches!(taken, Err(TakeInError::Store(StoreError::Corrupt(_)))), "{table}: {taken:?}");
        assert_eq!(store.waiting_since().is_some(), waits_before, "{table}");
        assert_eq!(store.close().is_empty(), !waits_before, "{table}");
    }
}

#[test]
fn room_for_a_part_of_what_waits_is_used_and_the_rest_waits_on() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.fill_up();
    for part in 0..10 {
        store.take_in(many(NOON + part * 500 * MINUTE, 1.0), NOON).unwrap();
    }
    let pages: i64 = store.with(|connection| Ok(connection.query_row("PRAGMA page_count", [], |row| row.get(0))?)).unwrap();
    store.with(|connection| Ok(connection.pragma_update(None, "max_page_count", pages + 20)?)).unwrap();
    store.alive(NOON + MINUTE).unwrap();
    let written = count(&store, "metric_point");
    assert!(written > 0 && written < 5000 && written % 500 == 0, "{written}");
    assert_eq!(sum(&store, 5000 * MINUTE, NOON + 4500 * MINUTE), Answer::Known(5000.0));
    make_room(&store);
    store.alive(NOON + 2 * MINUTE).unwrap();
    assert_eq!((store.waiting_since(), count(&store, "metric_point")), (None, 5000));
}

#[test]
fn several_threads_lose_nothing_while_the_disk_fills_up_and_empties() {
    const EACH: i64 = 60;
    let dir = TempDir::new();
    let store = new_store(&dir);
    std::thread::scope(|scope| {
        for writer in 0..4 {
            let store = &store;
            scope.spawn(move || {
                for index in 0..EACH {
                    let start = NOON + (writer * EACH + index) * 500 * MINUTE;
                    let place = format!("writer-{writer}");
                    let progress =
                        Progress { collector_id: "c".into(), target_id: place.clone(), next_ms: index, cursor: Value::Null, follows: Value::Null, failures: 0 };
                    store.take_in(Incoming { progress: Some(progress), ..many(start, 1.0) }, NOON + index * MINUTE).unwrap();
                    let last = store.read(|view| view.progress(SERVICE, "c", &place)).unwrap();
                    assert_eq!(last.map(|progress| progress.next_ms), Some(index), "the cursor is never behind");
                    let known = store.read(|view| view.known_sum(SERVICE, &query(), start - 500 * MINUTE, start)).unwrap();
                    assert_eq!(known.sum, 500.0, "what was taken in is there at once");
                }
            });
        }
        for _ in 0..6 {
            store.with(|connection| Ok(connection.pragma_update(None, "max_page_count", 1)?)).unwrap();
            std::thread::sleep(Duration::from_millis(15));
            make_room(&store);
            std::thread::sleep(Duration::from_millis(15));
        }
    });
    store.alive(NOON + HOUR).unwrap();
    assert_eq!((store.waiting_since(), count(&store, "metric_point")), (None, 4 * EACH * 500));
}

#[test]
fn what_waits_longer_than_two_hours_is_given_up_and_counts_as_not_read() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.alive(NOON).unwrap();
    store.fill_up();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    let given_up = |store: &Store| {
        let known = |from, to| store.read(|view| view.known_sum(SERVICE, &query(), from, to)).unwrap().sum;
        assert_eq!(known(NOON - 3 * DAY, NOON - 2 * DAY), 1500.0);
        500 - known(NOON - DAY, NOON) as i64
    };
    let mut now = NOON;
    while now < NOON + 2 * HOUR {
        now += MINUTE;
        store.alive(now).unwrap();
        if now == NOON + HOUR {
            store.take_in(many(NOON - 2 * DAY, 3.0), now).unwrap();
        }
    }
    assert_eq!(sum(&store, HOUR, NOON), Answer::Known(60.0));
    assert_eq!(given_up(&store), 0);
    let later = many(NOON + 2 * HOUR + MINUTE + 500 * MINUTE, 2.0);
    store.take_in(later, NOON + 2 * HOUR + MINUTE).unwrap();
    assert_eq!(given_up(&store), 500, "what came an hour later is kept");
    assert_eq!(sum(&store, HOUR, NOON), Answer::Unknown(Why::NoNewData));
    assert_eq!(off(&store, 0, i64::MAX, NOON + 2 * HOUR), [], "the app was on all the same");
    make_room(&store);
    store.alive(NOON + 2 * HOUR + 2 * MINUTE).unwrap();
    assert_eq!((store.waiting_since(), count(&store, "metric_point")), (None, 1000));
}

#[test]
fn what_fits_after_a_long_sleep_is_written_and_not_given_up() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.fill_up();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    make_room(&store);
    assert_eq!(store.alive(NOON + 10 * HOUR).unwrap(), []);
    assert_eq!((store.waiting_since(), count(&store, "metric_point")), (None, 500));
}

#[test]
fn after_the_clock_was_set_back_the_two_hours_count_from_then() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.fill_up();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    let earlier = NOON - DAY;
    assert_eq!(store.alive(earlier).unwrap(), []);
    assert_eq!(store.alive(earlier + 2 * HOUR).unwrap(), []);
    assert_eq!(store.alive(earlier + 2 * HOUR + MINUTE).unwrap().len(), 1);
}

/// One step of a collector: 500 values, an event and a fact.
fn step(progress: Progress, start: i64, name: &str) -> Incoming {
    let time = iso(start).unwrap();
    let mut incoming = batch(
        start,
        json!([
            requests(start, 60, &[Some(1.0); 500]),
            { "type": "event", "id": format!("deployment.live:{name}@1"), "kind": "deployment.live", "sourceId": name, "at": time, "endAt": null,
                "target": "site@r1", "itemId": null, "severity": "info", "confidence": "confirmed", "message": { "key": "event.deployment.live", "params": {} } },
            { "type": "fact", "fact": "supabase.plan", "target": format!("supabase@{}", progress.collector_id), "value": name, "at": time },
        ]),
    );
    incoming.progress = Some(progress);
    incoming
}

#[test]
fn a_collector_that_lost_a_batch_goes_back_to_the_cursor_on_the_disk() {
    let begin = |name: &str| Progress { collector_id: name.into(), target_id: "t".into(), next_ms: 0, cursor: Value::Null, follows: Value::Null, failures: 0 };
    let dir = TempDir::new();
    let store = new_store(&dir);
    let cursor = |name: &str| store.read(|view| view.progress(SERVICE, name, "t")).unwrap().map(|progress| progress.cursor);
    let events = || store.read(|view| view.events_between(SERVICE, 0, i64::MAX)).unwrap().into_iter().map(|event| event.source_id).collect::<Vec<_>>();
    let plan = |name: &str| store.read(|view| view.fact(SERVICE, "supabase.plan", &format!("supabase@{name}"), i64::MAX)).unwrap().unwrap().value;
    let known = |from| store.read(|view| view.known_sum(SERVICE, &query(), from, from + 500 * MINUTE)).unwrap().sum;
    let [day_1, day_2, day_3, day_4] = [4, 3, 2, 1].map(|back| NOON - back * DAY);

    let stored = begin("a").on_to(json!(1), 0, 0);
    store.take_in(step(stored.clone(), day_1, "stored"), NOON).unwrap();
    store.fill_up();
    let lost = stored.on_to(json!(2), 0, 0);
    assert!(store.take_in(step(lost.clone(), day_2, "lost"), NOON).unwrap().is_waiting);
    let after = lost.on_to(json!(3), 0, 0);
    store.take_in(step(after.clone(), day_3, "after"), NOON + HOUR).unwrap();
    store.take_in(step(begin("b").on_to(json!(7), 0, 0), day_4, "other"), NOON + HOUR).unwrap();
    assert_eq!((cursor("a"), cursor("b")), (Some(json!(3)), Some(json!(7))));

    let told = store.alive(NOON + 2 * HOUR + MINUTE).unwrap();
    assert_eq!(told, [GivenUp { service_id: SERVICE.into(), batches: 1, values: 502, from: day_2, to: day_2 + 500 * MINUTE }]);
    assert_eq!(store.alive(NOON + 2 * HOUR + 2 * MINUTE).unwrap(), [], "told once");
    assert_eq!((cursor("a"), cursor("b")), (Some(json!(1)), Some(json!(7))));
    assert_eq!(events(), ["stored", "after", "other"]);
    assert_eq!((known(day_2), known(day_3)), (0.0, 500.0));
    assert_eq!(serde_json::to_value(plan("a")).unwrap(), json!("after"));

    // A step that was under way doesn't know of it. Its data is taken, its cursor isn't.
    let taken = store.take_in(step(after.on_to(json!(4), 0, 0), day_4, "under way"), NOON + 2 * HOUR + 3 * MINUTE).unwrap();
    assert!(taken.is_waiting && taken.skipped.progress);
    assert_eq!(cursor("a"), Some(json!(1)));

    make_room(&store);
    store.alive(NOON + 2 * HOUR + 4 * MINUTE).unwrap();
    assert_eq!((store.waiting_since(), cursor("a"), cursor("b")), (None, Some(json!(1)), Some(json!(7))));
    let again = store.read(|view| view.progress(SERVICE, "a", "t")).unwrap().unwrap().on_to(json!(4), 0, 0);
    let taken = store.take_in(step(again, day_2, "lost"), NOON + 3 * HOUR).unwrap();
    assert!(!taken.is_waiting && !taken.skipped.progress);
    assert_eq!((cursor("a"), events().len(), known(day_2)), (Some(json!(4)), 5, 500.0));
}

#[test]
fn the_latest_fact_outlives_the_batch_it_came_with() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let fact = |value: &str, at: i64| json!({ "type": "fact", "fact": "supabase.plan", "target": "supabase@r2", "value": value, "at": iso(at).unwrap() });
    let read = || {
        let found = store.read(|view| view.fact(SERVICE, "supabase.plan", "supabase@r2", NOON + DAY)).unwrap().unwrap();
        (serde_json::to_value(found.value).unwrap(), found.changed_ms, found.seen_ms)
    };
    store.take_in(batch(NOON, json!([fact("pro", NOON - 9), fact("pro", NOON - 7)])), NOON).unwrap();
    store.fill_up();
    let large = many(NOON, 1.0);
    store.take_in(large, NOON).unwrap();
    store.take_in(batch(NOON, json!([fact("free", NOON - 5), fact("free", NOON - 3)])), NOON).unwrap();
    assert_eq!(store.alive(NOON + 3 * HOUR).unwrap().len(), 1);
    assert_eq!(read(), (json!("free"), NOON - 5, NOON - 3));
    make_room(&store);
    store.alive(NOON + 4 * HOUR).unwrap();
    assert_eq!(store.waiting_since(), None);
    assert_eq!(read(), (json!("free"), NOON - 5, NOON - 3));
}

#[test]
fn a_fact_that_went_back_to_its_old_value_keeps_the_time_of_that() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let fact = |value: &str, at: i64| json!({ "type": "fact", "fact": "supabase.plan", "target": "supabase@r2", "value": value, "at": iso(at).unwrap() });
    let changed = || store.read(|view| view.fact(SERVICE, "supabase.plan", "supabase@r2", NOON + DAY)).unwrap().unwrap().changed_ms;
    store.take_in(batch(NOON, json!([fact("pro", NOON)])), NOON).unwrap();
    store.fill_up();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    // Too large for the little room that is left, so its fact is given up with it.
    let mut large = many(NOON, 2.0);
    large.batch.items.push(serde_json::from_value(fact("free", NOON + MINUTE)).unwrap());
    store.take_in(large, NOON + MINUTE).unwrap();
    store.take_in(batch(NOON, json!([fact("pro", NOON + HOUR)])), NOON + HOUR).unwrap();
    assert_eq!(store.alive(NOON + 2 * HOUR + MINUTE).unwrap()[0].batches, 2);
    make_room(&store);
    store.alive(NOON + 3 * HOUR).unwrap();
    assert_eq!((store.waiting_since(), changed()), (None, NOON + HOUR));
}

#[test]
fn a_small_batch_behind_a_large_one_is_written_if_it_fits() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.take_in(batch(NOON, json!([requests(NOON - DAY, 60, &[Some(1.0)])])), NOON).unwrap();
    store.fill_up();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    // Only replaces a value that is there.
    assert!(store.take_in(batch(NOON, json!([requests(NOON - DAY, 60, &[Some(5.0)])])), NOON).unwrap().is_waiting);
    let told = store.alive(NOON + 3 * HOUR).unwrap();
    assert_eq!(told.iter().map(|one| (one.batches, one.values)).collect::<Vec<_>>(), [(1, 500)]);
    assert_eq!(sum(&store, MINUTE, NOON - DAY + MINUTE), Answer::Known(5.0));
}

#[test]
fn what_was_given_up_is_added_up_for_each_service() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    add_service(&store, "service-2");
    store.fill_up();
    // Each covers the 500 minutes before its time.
    for (service, end) in [(SERVICE, NOON), ("service-2", NOON - DAY), (SERVICE, NOON - 2 * DAY), (SERVICE, NOON + DAY)] {
        store.take_in(Incoming { service_id: service.into(), ..many(end, 1.0) }, NOON).unwrap();
    }
    let lost = |service: &str, batches: usize, from: i64, to: i64| GivenUp { service_id: service.into(), batches, values: batches * 500, from, to };
    let expected = [lost(SERVICE, 3, NOON - 2 * DAY - 500 * MINUTE, NOON + DAY), lost("service-2", 1, NOON - DAY - 500 * MINUTE, NOON - DAY)];
    assert_eq!(store.alive(NOON + 3 * HOUR).unwrap(), expected);
}

#[test]
fn what_was_given_up_is_told_even_if_the_store_is_closed_first() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.fill_up();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    // The call that gives up fails itself and so can't tell.
    let bad = batch(NOON, json!([requests(NOON, 61, &[Some(1.0)])]));
    assert!(store.take_in(bad, NOON + 3 * HOUR).is_err());
    let waiting = store.close();
    let store = Store::open(&dir.path().join("stackmooa.db")).unwrap();
    store.take_back(&waiting, NOON + 3 * HOUR);
    let told = store.alive(NOON + 3 * HOUR).unwrap();
    assert_eq!(told.iter().map(|one| (one.batches, one.values)).collect::<Vec<_>>(), [(1, 500)]);
}

#[test]
fn too_many_values_are_given_up_before_the_two_hours_unless_they_fit() {
    const LARGE: usize = 45_000;
    let large = |index: i64| batch(NOON, json!([requests(NOON + index * LARGE as i64 * MINUTE, 60, &vec![Some(1.0); LARGE])]));
    for has_room in [false, true] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        store.fill_up();
        for index in 0..4 {
            let taken = store.take_in(large(index), NOON).unwrap();
            assert!(taken.is_waiting && taken.given_up.is_empty());
        }
        if has_room {
            make_room(&store);
        }
        // Not a minute since the last try, but too many.
        let taken = store.take_in(large(4), NOON + 1).unwrap();
        assert_eq!(taken.is_waiting, !has_room);
        let first = GivenUp { service_id: SERVICE.into(), batches: 1, values: LARGE, from: NOON, to: NOON + LARGE as i64 * MINUTE };
        assert_eq!(taken.given_up, if has_room { vec![] } else { vec![first] });
        assert_eq!(count(&store, "metric_point"), if has_room { 5 * LARGE as i64 } else { 0 });
    }
}

/// It could never wait, so nothing that waits has to go for it. The caller learns that it is lost.
#[test]
fn a_batch_that_is_too_large_to_wait_is_given_up_alone() {
    const LARGE: usize = super::full::MOST + 1;
    let progress =
        |cursor: i64, follows: Value| Progress { collector_id: "c".into(), target_id: "t".into(), next_ms: 0, cursor: json!(cursor), follows, failures: 0 };
    let large = || Incoming { progress: Some(progress(1, Value::Null)), ..batch(NOON, json!([requests(NOON, 60, &vec![Some(1.0); LARGE])])) };
    let lost = GivenUp { service_id: SERVICE.into(), batches: 1, values: LARGE, from: NOON, to: NOON + LARGE as i64 * MINUTE };
    for has_waiting in [false, true] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        store.fill_up();
        if has_waiting {
            assert!(store.take_in(many(NOON, 1.0), NOON).unwrap().is_waiting);
        }
        let taken = store.take_in(large(), NOON + 1).unwrap();
        assert_eq!((taken.is_waiting, taken.skipped.progress, taken.given_up), (false, true, vec![lost.clone()]));
        assert_eq!(store.waiting().len(), usize::from(has_waiting));
        assert!(store.read(|view| view.progress(SERVICE, "c", "t")).unwrap().is_none());
        let unknown = Incoming { service_id: "service-2".into(), ..large() };
        assert!(matches!(store.take_in(unknown, NOON + 2), Err(TakeInError::UnknownService)));

        // With room it goes in as it is, behind what waited.
        make_room(&store);
        let taken = store.take_in(large(), NOON + 3).unwrap();
        assert_eq!((taken.is_waiting, taken.skipped.progress, taken.given_up), (false, false, vec![]));
        assert_eq!(count(&store, "metric_point"), LARGE as i64 + if has_waiting { 500 } else { 0 });
    }
}

/// A gauge was measured at the end of its cell.
#[test]
fn a_lost_gauge_is_reported_for_the_time_before_it_was_measured() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.fill_up();
    let cpu = json!({ "type": "metric", "metric": "host.cpu_ratio", "target": "database@r2", "start": iso(NOON).unwrap(), "stepSec": 3600,
        "values": vec![0.5; 500], "quality": "measured" });
    assert!(store.take_in(batch(NOON, json!([cpu])), NOON).unwrap().is_waiting);
    let lost = GivenUp { service_id: SERVICE.into(), batches: 1, values: 500, from: NOON - HOUR, to: NOON + 499 * HOUR };
    assert_eq!(store.alive(NOON + 3 * HOUR).unwrap(), [lost]);
}

#[test]
fn while_the_disk_is_full_bad_batches_are_refused_and_services_can_change() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    add_service(&store, "service-2");
    store.fill_up();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    store.take_in(Incoming { service_id: "service-2".into(), ..many(NOON, 1.0) }, NOON).unwrap();
    let bad = batch(NOON, json!([requests(NOON, 61, &[Some(1.0)])]));
    assert!(matches!(store.take_in(bad, NOON), Err(TakeInError::Invalid(_))));
    assert!(store.remove_service("service-2").unwrap());
    assert!(matches!(store.take_in(Incoming { service_id: "service-2".into(), ..many(NOON, 1.0) }, NOON), Err(TakeInError::UnknownService)));
    assert!(store.waiting_since().is_some());
    make_room(&store);
    add_service(&store, "service-3");
    assert!(store.take_in(Incoming { service_id: "service-3".into(), ..many(NOON, 1.0) }, NOON + 1).unwrap().is_waiting);
    store.alive(NOON + MINUTE).unwrap();
    assert_eq!((store.waiting_since(), count(&store, "metric_point")), (None, 1000));
}

// ── File broken ──────────────────────────────────────────

const FILLED: &str = "
    INSERT INTO connection (id, provider, auth_kind, secret_ref, status, created_ms) VALUES ('c1', 'vercel', 'token', 'secret-1', 'ok', 0);
    INSERT INTO resource (id, service_id, connection_id, provider, alias, provider_id, name) VALUES ('r', 'service-1', 'c1', 'vercel', 'r1', 'p', 'Shop');
    INSERT INTO channel (id, kind, secret_ref) VALUES ('d', 'discord', 'secret-2'), ('o', 'os', NULL);
    INSERT INTO setting VALUES ('locale', '\"en\"'), ('records.other', '1');
    INSERT INTO intent_answer VALUES ('service-1', 'advisors.security', 'k', 'intended', 'WARN', 0);
    INSERT INTO rule_off VALUES ('service-1', 'SB-4', 0);
    INSERT INTO finding_ack VALUES ('service-1', 'f', 'warning', NULL, 0);
    INSERT INTO ai_setup (id, provider, model, secret_ref, updated_ms) VALUES (1, 'openai', 'm', 'secret-3', 0);";

/// A closed store with something in every table that is carried over, and an older shape of one of them.
fn filled(dir: &TempDir) -> PathBuf {
    let store = new_store(dir);
    store.with(|connection| Ok(connection.execute_batch(FILLED)?)).unwrap();
    store.with(|connection| Ok(connection.execute_batch("ALTER TABLE resource DROP COLUMN region")?)).unwrap();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    dir.path().join("stackmooa.db")
}

/// Overwrites the first page of a table in a closed file.
fn damage(path: &Path, table: &str) {
    damage_with(&Connection::open(path).unwrap(), path, table);
}

/// The same while a store has it open. A reading connection leaves the `-wal` as it is.
fn damage_open(path: &Path, table: &str) {
    damage_with(&super::open_reader(path).unwrap(), path, table);
}

fn damage_with(connection: &Connection, path: &Path, table: &str) {
    let page: u32 = connection.query_row("SELECT rootpage FROM sqlite_schema WHERE name = ?1", [table], |row| row.get(0)).unwrap();
    let size: u32 = connection.query_row("PRAGMA page_size", [], |row| row.get(0)).unwrap();
    overwrite(path, page, size);
}

fn overwrite(path: &Path, page: u32, size: u32) {
    let mut file = fs::OpenOptions::new().write(true).open(path).unwrap();
    file.seek(SeekFrom::Start(u64::from(page - 1) * u64::from(size))).unwrap();
    file.write_all(&vec![0xAB; size as usize]).unwrap();
}

fn names(dir: &TempDir) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir.path()).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

fn bytes(path: &Path) -> Vec<u8> {
    let mut all = Vec::new();
    fs::File::open(path).unwrap().read_to_end(&mut all).unwrap();
    all
}

/// The files as they are after a crash: what was written last is only in the `-wal`.
fn crashed(from: &Store, dir: &TempDir) -> PathBuf {
    let path = dir.path().join("crashed.db");
    for part in ["", "-wal"] {
        fs::copy(from.folder.join(format!("stackmooa.db{part}")), dir.path().join(format!("crashed.db{part}"))).unwrap();
    }
    path
}

#[test]
fn a_file_that_is_refused_keeps_every_byte_and_its_wal() {
    let dir = TempDir::new();
    let store = Store::open(&filled(&dir)).unwrap();
    store.save_setting("late", &true).unwrap();
    let path = crashed(&store, &dir);
    let wal = dir.path().join("crashed.db-wal");
    let connection = Connection::open(dir.path().join("stackmooa.db")).unwrap();
    let page: u32 = connection.query_row("SELECT rootpage FROM sqlite_schema WHERE name = 'notification'", [], |row| row.get(0)).unwrap();
    overwrite(&path, page, 4096);
    let before = (bytes(&path), bytes(&wal));
    assert!(before.1.len() > 4096);
    assert!(matches!(Store::open(&path), Err(StoreError::Corrupt(_))));
    assert_eq!((bytes(&path), bytes(&wal)), before);
    let (new, report) = Store::start_over(&Waiting::default(), &path, NOON).unwrap();
    assert_eq!(new.setting::<bool>("late").unwrap(), Some(true), "what is only in the -wal is carried over");
    let aside = dir.path().join(&report.aside);
    assert_eq!((bytes(&aside), bytes(&dir.path().join(format!("{}-wal", report.aside)))), before);

    // A newer version left its last writes in the -wal.
    connection.pragma_update(None, "user_version", 99).unwrap();
    let other = TempDir::new();
    let path = crashed(&store, &other);
    let wal = other.path().join("crashed.db-wal");
    let before = (bytes(&path), bytes(&wal));
    assert!(matches!(Store::open(&path), Err(StoreError::Newer { found: 99, .. })));
    assert_eq!((bytes(&path), bytes(&wal)), before);
}

#[test]
fn a_store_that_breaks_while_it_runs_goes_aside_as_it_is() {
    let dir = TempDir::new();
    let path = filled(&dir);
    let store = Store::open(&path).unwrap();
    store.save_setting("late", &true).unwrap();
    damage_open(&path, "notification");
    let before = (bytes(&path), bytes(&dir.path().join("stackmooa.db-wal")));
    let (new, report) = Store::start_over(&store.close(), &path, NOON).unwrap();
    assert_eq!(new.setting::<bool>("late").unwrap(), Some(true));
    assert_eq!(new.started_over().unwrap().as_ref(), Some(&report));
    let aside = |part: &str| bytes(&dir.path().join(format!("{}{part}", report.aside)));
    assert_eq!((aside(""), aside("-wal")), before);
}

#[test]
fn starting_over_takes_along_what_waits_and_says_how_much() {
    let dir = TempDir::new();
    let path = filled(&dir);
    let later = NOON + 500 * MINUTE;
    let store = Store::open(&path).unwrap();
    add_service(&store, "gone");
    store.fill_up();
    store.take_in(many(later, 1.0), NOON).unwrap();
    store.take_in(Incoming { service_id: "gone".into(), ..many(NOON, 1.0) }, NOON).unwrap();
    make_room(&store);
    sql(&store, "DELETE FROM service WHERE id = 'gone'");
    let waiting = store.close();
    assert!(matches!(Store::start_over(&waiting, &path, NOON), Err(StartOverError::NotBroken)));
    // Nothing is lost by the refusal.
    let store = Store::open(&path).unwrap();
    let waited = Waited { batches: 2, values: 1000, lost_batches: 1 };
    assert_eq!(store.take_back(&waiting, NOON), waited);
    assert_eq!(sum(&store, HOUR, later), Answer::Known(60.0));
    drop(store);
    damage(&path, "metric_point");
    let (store, report) = Store::start_over(&waiting, &path, NOON).unwrap();
    assert_eq!(report.waited, waited);
    assert_eq!(store.started_over().unwrap(), Some(report));
    assert_eq!(sum(&store, HOUR, later), Answer::Known(60.0));
}

#[test]
fn nothing_is_started_over_while_a_store_has_the_file_open() {
    let dir = TempDir::new();
    let path = filled(&dir);
    let stores = [Store::open(&path).unwrap(), Store::open(&path).unwrap()];
    damage_open(&path, "metric_point");
    let [first, second] = stores;
    let waiting = first.close();
    assert!(matches!(Store::start_over(&waiting, &path, NOON), Err(StartOverError::StillOpen)));
    assert!(!names(&dir).iter().any(|name| name.contains("fresh") || name.contains("broken")));
    second.close();
    Store::start_over(&waiting, &path, NOON).unwrap();
}

/// Reads and changes a page of a closed file.
fn change_page(path: &Path, page: u32, change: impl FnOnce(&mut [u8])) {
    let mut all = bytes(path);
    let start = (page as usize - 1) * 4096;
    change(&mut all[start..start + 4096]);
    fs::write(path, all).unwrap();
}

fn root_page(path: &Path, table: &str) -> u32 {
    let connection = Connection::open(path).unwrap();
    connection.query_row("SELECT rootpage FROM sqlite_schema WHERE name = ?1", [table], |row| row.get(0)).unwrap()
}

#[test]
fn rows_behind_a_damaged_page_are_found_from_the_other_end() {
    const ROWS: usize = 400;
    let dir = TempDir::new();
    let path = filled(&dir);
    let store = Store::open(&path).unwrap();
    let settings: Vec<(String, Value)> = (0..ROWS).map(|index| (format!("k{index:03}"), "x".repeat(200).into())).collect();
    store.save_settings(&settings.iter().map(|(name, value)| (name.as_str(), value.clone())).collect::<Vec<_>>()).unwrap();
    drop(store);
    // The root holds the numbers of the pages with the rows. One in the middle is destroyed.
    let root = root_page(&path, "setting");
    let mut middle = 0;
    change_page(&path, root, |page| {
        assert_eq!(page[0], 5, "a root with pages below it");
        let cells = u16::from_be_bytes([page[3], page[4]]) as usize;
        let at = 12 + 2 * (cells / 2);
        let cell = u16::from_be_bytes([page[at], page[at + 1]]) as usize;
        middle = u32::from_be_bytes(page[cell..cell + 4].try_into().unwrap());
    });
    change_page(&path, middle, |page| page.fill(0xAB));
    let (store, report) = Store::start_over(&Waiting::default(), &path, NOON).unwrap();
    let kept = report.tables.iter().find(|kept| kept.table == "setting").unwrap();
    assert!(!kept.is_complete && kept.rows > ROWS / 2 && kept.rows < ROWS, "{kept:?}");
    for name in ["k000", "k399"] {
        assert!(store.setting::<String>(name).unwrap().is_some(), "{name}");
    }
}

#[test]
fn damage_that_hides_rows_without_an_error_is_noticed() {
    let dir = TempDir::new();
    let path = filled(&dir);
    let root = root_page(&path, "channel");
    // The page says it has one row less than it has.
    change_page(&path, root, |page| page[4] -= 1);
    let (store, report) = Store::start_over(&Waiting::default(), &path, NOON).unwrap();
    let kept = report.tables.iter().find(|kept| kept.table == "channel").unwrap();
    assert_eq!((kept.rows, kept.is_complete), (1, false));
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::NotKnown);
}

#[test]
fn a_locked_table_is_not_taken_for_a_damaged_one() {
    let dir = TempDir::new();
    let path = dir.path().join("locked.db");
    let locker = Connection::open(&path).unwrap();
    locker.execute_batch("CREATE TABLE service (id TEXT PRIMARY KEY, name TEXT, created_ms INTEGER); INSERT INTO service VALUES ('s', 'Shop', 0);").unwrap();
    let to = super::in_memory().unwrap();
    // Once the table is known only the reading of the rows meets the lock.
    for knows_table in [false, true] {
        let from = Connection::open(&path).unwrap();
        from.busy_timeout(Duration::ZERO).unwrap();
        if knows_table {
            from.query_row("SELECT count(*) FROM service", [], |_| Ok(())).unwrap();
        }
        locker.execute_batch("BEGIN EXCLUSIVE").unwrap();
        assert!(super::copy::copy_table(&from, &to, "service").is_err(), "{knows_table}");
        locker.execute_batch("ROLLBACK").unwrap();
        assert!(super::copy::copy_table(&from, &to, "service").unwrap().trouble.is_none());
    }
}

/// The files as they are if the app dies in the middle of a change without a `-wal`.
fn died_with_a_journal(dir: &TempDir) -> PathBuf {
    let path = filled(dir);
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA cache_size = 1; BEGIN; UPDATE metric_point SET value = 2; DELETE FROM channel;").unwrap();
    let died = dir.path().join("died.db");
    for part in ["", "-journal"] {
        fs::copy(dir.path().join(format!("stackmooa.db{part}")), dir.path().join(format!("died.db{part}"))).unwrap();
    }
    died
}

#[test]
fn a_broken_file_with_an_unfinished_journal_can_be_started_over() {
    let dir = TempDir::new();
    let path = died_with_a_journal(&dir);
    let root = root_page(&dir.path().join("stackmooa.db"), "notification");
    change_page(&path, root, |page| page.fill(0xAB));
    let journal = dir.path().join("died.db-journal");
    let before = (bytes(&path), bytes(&journal));
    let raw = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert!(raw.query_row("SELECT count(*) FROM channel", [], |_| Ok(())).is_err(), "SQLite can't read it without writing");
    drop(raw);
    let (store, report) = Store::start_over(&Waiting::default(), &path, NOON).unwrap();
    assert_eq!(count(&store, "channel"), 2, "the unfinished change is undone");
    assert!(report.tables.iter().all(|table| table.is_complete), "{report:?}");
    let aside = dir.path().join(&report.aside);
    assert_eq!((bytes(&aside), bytes(&dir.path().join(format!("{}-journal", report.aside)))), before);
    assert!(!names(&dir).iter().any(|name| name.contains("reading") || name.contains("unfinished")));
}

#[test]
fn a_file_that_was_put_aside_before_is_never_overwritten() {
    let dir = TempDir::new();
    let path = filled(&dir);
    damage(&path, "metric_point");
    let source = rescue::open_broken(&path).unwrap();
    let fresh = rescue::prepare(&source.connection, &path, NOON).unwrap();
    drop(source);
    let aside = fresh.aside_part(&path, "");
    fs::write(&aside, "an older one").unwrap();
    let before = bytes(&path);
    assert!(Store::open(&path).is_err());
    assert_eq!((bytes(&path), bytes(&aside)), (before, b"an older one".to_vec()));
}

#[test]
fn an_error_never_tells_a_path_of_this_pc() {
    let dir = TempDir::new();
    let folder = dir.path().file_name().unwrap().to_string_lossy().into_owned();
    // A folder can't be opened as a file.
    let errors = [Store::open(dir.path()).unwrap_err().to_string(), super::open_reader(&dir.path().join("missing.db")).unwrap_err().to_string()];
    for error in errors {
        assert!(!error.contains(&folder) && !error.contains("missing"), "{error}");
    }
}

#[test]
fn starting_over_keeps_what_the_user_set_up_and_puts_the_broken_file_aside() {
    let dir = TempDir::new();
    let path = filled(&dir);
    damage(&path, "metric_point");
    let broken = bytes(&path);

    let (store, report) = Store::start_over(&Waiting::default(), &path, NOON).unwrap();

    assert_eq!(report.aside, format!("stackmooa.db.broken-{NOON}"));
    assert_eq!(bytes(&dir.path().join(&report.aside)), broken);
    assert!(report.tables.iter().all(|table| table.is_complete), "{report:?}");
    let kept: Vec<usize> = report.tables.iter().map(|table| table.rows).collect();
    assert_eq!(kept, [1, 1, 1, 2, 1, 2, 1, 1, 1]);
    assert_eq!(store.setting::<String>("locale").unwrap().as_deref(), Some("en"));
    assert_eq!(store.setting::<i64>("records.other").unwrap(), None, "notes about the old data are gone");
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::Known(vec!["secret-1".into(), "secret-2".into(), "secret-3".into()]));
    assert_eq!(sum(&store, HOUR, NOON), Answer::Unknown(Why::NotCheckedYet));
    store.take_in(many(NOON, 1.0), NOON).unwrap();
}

#[test]
fn secrets_stay_unknown_for_good_once_their_rows_were_lost() {
    for (table, is_known) in [("connection", false), ("channel", false), ("ai_setup", false), ("setting", false), ("rule_off", true)] {
        let dir = TempDir::new();
        let path = filled(&dir);
        damage(&path, table);
        let (store, report) = Store::start_over(&Waiting::default(), &path, NOON).unwrap();
        let lost: Vec<&str> = report.tables.iter().filter(|kept| !kept.is_complete).map(|kept| kept.table.as_str()).collect();
        // A project without its connection has no place in the new file either.
        assert_eq!(lost, if table == "connection" { vec!["connection", "resource"] } else { vec![table] });
        assert_eq!(store.secret_refs().unwrap() != SecretRefs::NotKnown, is_known, "{table}");
        drop(store);
        damage(&path, "metric_point");
        let (store, _) = Store::start_over(&Waiting::default(), &path, NOON).unwrap();
        assert_eq!(store.secret_refs().unwrap() != SecretRefs::NotKnown, is_known, "{table}, after a second time");
        assert!(dir.path().join(format!("stackmooa.db.broken-{}", NOON + 1)).exists(), "the first one is not overwritten");
    }
}

/// An AI without a key has no name, and that is no name that got lost.
#[test]
fn the_key_of_the_chosen_ai_counts_among_the_secrets_in_use() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::Known(vec![]));
    sql(&store, "INSERT INTO ai_setup (id, provider, model, secret_ref, updated_ms) VALUES (1, 'gemini', 'm', NULL, 0)");
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::Known(vec![]));
    sql(&store, "UPDATE ai_setup SET secret_ref = 'key-1'");
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::Known(vec!["key-1".into()]));
}

/// The names of the secrets were in the lost file, and the `-wal` may hold the last writes.
#[test]
fn what_a_lost_file_left_goes_aside_and_its_secrets_count_as_unknown() {
    for part in ["-wal", "-journal"] {
        let dir = TempDir::new();
        let path = dir.path().join("stackmooa.db");
        fs::write(dir.path().join(format!("stackmooa.db{part}")), "the last writes").unwrap();
        let store = Store::open(&path).unwrap();
        assert_eq!(store.secret_refs().unwrap(), SecretRefs::NotKnown, "{part}");
        let report = store.started_over().unwrap().expect("the start without the old file is told");
        assert!(report.tables.iter().all(|table| table.rows == 0 && !table.is_complete));
        assert_eq!(fs::read_to_string(dir.path().join(format!("{}{part}", report.aside))).unwrap(), "the last writes");
        store.save_setting("locale", &"en").unwrap();
        drop(store);
        let store = Store::open(&path).unwrap();
        assert_eq!(store.setting::<String>("locale").unwrap().as_deref(), Some("en"));
        assert_eq!(store.secret_refs().unwrap(), SecretRefs::NotKnown, "{part}, at the next start");
    }
}

/// The app died after some of the leftovers were moved.
#[test]
fn dying_while_the_leftovers_go_aside_forgets_nothing() {
    for moved in 0..=2 {
        let dir = TempDir::new();
        let path = dir.path().join("stackmooa.db");
        for part in ["-wal", "-shm"] {
            fs::write(dir.path().join(format!("stackmooa.db{part}")), "left").unwrap();
        }
        let fresh = rescue::prepare(&Connection::open_in_memory().unwrap(), &path, NOON).unwrap();
        for part in ["-wal", "-shm"].into_iter().take(moved) {
            rescue::move_file(&dir.path().join(format!("stackmooa.db{part}")), &fresh.aside_part(&path, part)).unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(store.secret_refs().unwrap(), SecretRefs::NotKnown, "{moved}");
        assert!(dir.path().join(format!("stackmooa.db.broken-{NOON}-wal")).exists(), "{moved}");
    }
}

#[test]
fn leftovers_without_a_byte_are_nothing_lost() {
    let dir = TempDir::new();
    for part in ["-wal", "-shm"] {
        fs::write(dir.path().join(format!("stackmooa.db{part}")), "").unwrap();
    }
    let store = new_store(&dir);
    assert_eq!((store.secret_refs().unwrap(), store.started_over().unwrap()), (SecretRefs::Known(vec![]), None));
}

/// Whatever bit is wrong in the head of the file: either the app goes on with it and can write, or it is called broken and can be started over.
#[test]
fn a_file_whose_first_page_is_damaged_can_always_be_started_over() {
    const THREADS: usize = 4;
    const HEAD: usize = 112;
    let source = TempDir::new();
    let sound = bytes(&filled(&source));
    let sound = &sound;
    let try_bit = |byte: usize, bit: usize| {
        let place = format!("byte {byte}, bit {bit}");
        let dir = TempDir::new();
        let path = dir.path().join("stackmooa.db");
        let mut damaged = sound.clone();
        damaged[byte] ^= 1 << bit;
        fs::write(&path, damaged).unwrap();
        let works = |store: &Store| {
            store.save_setting("late", &true).unwrap_or_else(|error| panic!("{place}: {error:?}"));
            store.alive(NOON).unwrap_or_else(|error| panic!("{place}: {error:?}"));
        };
        match Store::open(&path) {
            Ok(store) => {
                works(&store);
                drop(store);
                Store::open(&path).unwrap_or_else(|error| panic!("{place}, the next start: {error:?}"));
            }
            Err(StoreError::Newer { .. }) => {}
            Err(StoreError::Corrupt(_)) => {
                let (store, report) = Store::start_over(&Waiting::default(), &path, NOON).unwrap_or_else(|error| panic!("{place}: {error:?}"));
                works(&store);
                assert!(dir.path().join(report.aside).exists(), "{place}");
            }
            Err(error) => panic!("{place}: {error:?}"),
        }
    };
    std::thread::scope(|scope| {
        for thread in 0..THREADS {
            scope.spawn(move || (thread..HEAD * 8).step_by(THREADS).for_each(|index| try_bit(index / 8, index % 8)));
        }
    });
}

/// Somebody made the file read-only. That is no damage, and nobody has to start over for it.
#[test]
fn a_file_that_may_not_be_written_is_not_called_broken() {
    let dir = TempDir::new();
    let path = filled(&dir);
    let set = |is_readonly| {
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(is_readonly);
        fs::set_permissions(&path, permissions).unwrap();
    };
    set(true);
    let opened = Store::open(&path);
    assert!(!matches!(opened, Err(StoreError::Corrupt(_))), "{opened:?}");
    drop(opened);
    assert!(matches!(Store::start_over(&Waiting::default(), &path, NOON), Err(StartOverError::NotBroken)));
    set(false);
}

/// Otherwise a cleaning could remove tokens that are still needed.
#[test]
fn a_mark_about_lost_secrets_that_cannot_be_understood_counts_as_set() {
    let dir = TempDir::new();
    let path = filled(&dir);
    let store = Store::open(&path).unwrap();
    assert_ne!(store.secret_refs().unwrap(), SecretRefs::NotKnown);
    for odd in [json!("yes"), json!(1), json!(null)] {
        store.save_setting(super::removal::SECRETS_LOST, &odd).unwrap();
        assert_eq!(store.secret_refs().unwrap(), SecretRefs::NotKnown, "{odd}");
    }
    drop(store);
    damage(&path, "metric_point");
    let (store, _) = Store::start_over(&Waiting::default(), &path, NOON).unwrap();
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::NotKnown, "also after starting over");
}

#[test]
fn a_file_that_is_no_database_goes_aside_with_everything_beside_it() {
    let dir = TempDir::new();
    let path = dir.path().join("stackmooa.db");
    let parts = ["", "-wal", "-shm"].map(|part| (part, format!("not a database {part} ").repeat(400)));
    for (part, text) in &parts {
        fs::write(dir.path().join(format!("stackmooa.db{part}")), text).unwrap();
    }
    let (store, report) = Store::start_over(&Waiting::default(), &path, NOON).unwrap();
    assert!(report.tables.iter().all(|table| !table.is_complete && table.rows == 0));
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::NotKnown);
    drop(store);
    assert!(dir.path().join(format!("stackmooa.db.broken-{NOON}-shm")).exists());
    for (part, text) in &parts[..2] {
        assert_eq!(&fs::read_to_string(dir.path().join(format!("stackmooa.db.broken-{NOON}{part}"))).unwrap(), text);
    }
}

#[test]
fn dying_while_starting_over_never_leaves_a_new_file_beside_an_old_wal() {
    for moved in 0..=3 {
        let dir = TempDir::new();
        let path = filled(&dir);
        damage(&path, "metric_point");
        for part in ["-wal", "-shm"] {
            fs::write(dir.path().join(format!("stackmooa.db{part}")), "").unwrap();
        }
        let source = rescue::open_broken(&path).unwrap();
        let fresh: Fresh = rescue::prepare(&source.connection, &path, NOON).unwrap();
        drop(source);
        // The app dies after this many of the old files were moved.
        for part in ["-wal", "-shm", ""].into_iter().take(moved) {
            rescue::move_file(&dir.path().join(format!("stackmooa.db{part}")), &fresh.aside_part(&path, part)).unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(count(&store, "channel"), 2);
        assert_eq!(count(&store, "metric_point"), 0);
        drop(store);
        let aside = format!("stackmooa.db.broken-{NOON}");
        assert_eq!(names(&dir), ["stackmooa.db".to_owned(), aside.clone(), format!("{aside}-shm"), format!("{aside}-wal")]);
    }
}

#[test]
fn dying_before_the_new_file_is_complete_changes_nothing() {
    let dir = TempDir::new();
    let path = filled(&dir);
    fs::write(dir.path().join("stackmooa.db.unfinished"), "half a file").unwrap();
    let store = Store::open(&path).unwrap();
    assert_eq!(count(&store, "metric_point"), 500);
    drop(store);
    damage(&path, "metric_point");
    let (store, _) = Store::start_over(&Waiting::default(), &path, NOON).unwrap();
    assert_eq!(count(&store, "channel"), 2);
}

#[test]
fn a_sound_or_a_newer_file_is_not_started_over() {
    let dir = TempDir::new();
    let path = filled(&dir);
    assert!(matches!(Store::start_over(&Waiting::default(), &path, NOON), Err(StartOverError::NotBroken)));
    damage(&path, "metric_point");
    let newer = Connection::open(&path).unwrap();
    newer.pragma_update(None, "user_version", 99).unwrap();
    drop(newer);
    let before = bytes(&path);
    assert!(matches!(Store::start_over(&Waiting::default(), &path, NOON), Err(StartOverError::Newer)));
    assert_eq!(bytes(&path), before);
}

/// Only Windows refuses to rename a file that is open.
#[cfg(windows)]
#[test]
fn a_file_in_use_is_left_as_it_was() {
    let dir = TempDir::new();
    let path = filled(&dir);
    damage(&path, "metric_point");
    let open = Connection::open(&path).unwrap();
    let before = bytes(&path);
    assert!(matches!(Store::start_over(&Waiting::default(), &path, NOON), Err(StartOverError::Store(_))));
    assert_eq!(bytes(&path), before);
    assert!(!names(&dir).iter().any(|name| name.contains("fresh") || name.contains("broken")));
    drop(open);
    Store::start_over(&Waiting::default(), &path, NOON).unwrap();
}

// ── Removing ─────────────────────────────────────────────

#[test]
fn a_removal_that_stopped_halfway_never_answers_zero_for_a_label() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let mut labelled = requests(NOON, 60, &[Some(5.0)]);
    labelled["dims"] = json!({ "route": "/orders" });
    store.take_in(batch(NOON, json!([requests(NOON, 60, &[Some(9.0)]), labelled])), NOON).unwrap();
    let ask = || {
        let query = MetricQuery { dims: [("route".to_owned(), "/orders".to_owned())].into(), ..query() };
        let span = Span { agg: Aggregation::Sum, window: MINUTE, offset: 0, now: NOON + MINUTE, min_known: 0.8, split: None };
        store.read(|view| view.metric(SERVICE, &query, &span)).unwrap()
    };
    assert_eq!(ask(), Answer::Known(5.0));
    // The second of the two fails.
    sql(&store, "CREATE TRIGGER stop BEFORE DELETE ON metric_series WHEN (SELECT count(*) FROM metric_series) < 2 BEGIN SELECT RAISE(ABORT, 'stop'); END;");
    assert!(store.remove_service(SERVICE).is_err());
    assert_eq!(count(&store, "metric_series"), 1);
    assert_eq!(ask(), Answer::Unknown(Why::NotCheckedYet));
    sql(&store, "DROP TRIGGER stop;");
    assert!(store.remove_service(SERVICE).unwrap());
}

/// The collectors go on while a service is removed, and what they bring makes the time look read again.
#[test]
fn a_batch_in_the_middle_of_a_removal_leaves_no_zero_for_a_label() {
    for is_full in [false, true] {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let labelled = |value: f64| {
            let mut one = requests(NOON, 60, &[Some(value)]);
            one["dims"] = json!({ "route": "/orders" });
            one
        };
        store.take_in(batch(NOON, json!([requests(NOON, 60, &[Some(9.0)]), labelled(5.0)])), NOON).unwrap();
        assert!(store.remove_next_series(SERVICE).unwrap());
        if is_full {
            store.fill_up();
            assert!(store.take_in(many(NOON - DAY, 1.0), NOON).unwrap().is_waiting);
        }
        // The time comes again, but not the label: it is known already.
        let taken = store.take_in(batch(NOON, json!([requests(NOON, 60, &[Some(9.0)])])), NOON).unwrap();
        assert_eq!(taken.is_waiting, is_full);
        let query = MetricQuery { dims: [("route".to_owned(), "/orders".to_owned())].into(), ..query() };
        let span = Span { agg: Aggregation::Sum, window: MINUTE, offset: 0, now: NOON + MINUTE, min_known: 0.8, split: None };
        // Stopped after any step, it says 5 or nothing.
        loop {
            let answer = store.read(|view| view.metric(SERVICE, &query, &span)).unwrap();
            assert!([Answer::Known(5.0), Answer::Unknown(Why::NotCheckedYet)].contains(&answer), "{is_full}: {answer:?}");
            if !store.remove_next_series(SERVICE).unwrap() {
                break;
            }
        }
        assert!(store.remove_service(SERVICE).unwrap());
    }
}

#[test]
fn removing_takes_everything_that_belongs_to_it() {
    let dir = TempDir::new();
    let store = Store::open(&filled(&dir)).unwrap();
    assert_eq!(store.connection_secret("c1").unwrap().as_deref(), Some("secret-1"));
    assert!(store.remove_connection("c1").unwrap());
    assert!(!store.remove_connection("c1").unwrap());
    assert_eq!(store.connection_secret("c1").unwrap(), None);
    assert_eq!(count(&store, "resource"), 1, "the project keeps its alias until the service goes");
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::Known(vec!["secret-2".into(), "secret-3".into()]));
    assert!(store.remove_service(SERVICE).unwrap());
    assert!(!store.remove_service(SERVICE).unwrap());
    for table in ["resource", "metric_series", "metric_point", "intent_answer", "rule_off", "finding_ack"] {
        assert_eq!(count(&store, table), 0, "{table}");
    }
    assert_eq!(count(&store, "channel"), 2);
    let event = json!({ "type": "fact", "fact": "supabase.plan", "target": "supabase@r2", "value": 1, "at": iso(NOON - DAY).unwrap() });
    assert!(matches!(store.take_in(batch(NOON, json!([event])), NOON), Err(TakeInError::UnknownService)));
}
