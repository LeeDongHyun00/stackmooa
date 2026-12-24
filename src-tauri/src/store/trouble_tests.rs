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
use super::take_in_tests::{NOON, SERVICE, add_service, batch, count, new_store, requests, sum};
use super::{Answer, Incoming, OffTime, Progress, SecretRefs, StartOverError, Store, TakeInError, Why};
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
    // A clock that was set back shortens nothing.
    store.alive(start).unwrap();
    assert_eq!(off(&store, 0, i64::MAX, start + 12 * MINUTE), [gap]);
}

// ── Stopped in the middle ────────────────────────────────

const KILLED: &str = "STACKMOOA_TEST_KILLED_STORE";
const PER_BATCH: usize = 400;

fn numbered(index: i64) -> Incoming {
    let progress = Progress { collector_id: "c".into(), target_id: "t".into(), next_ms: index, cursor: Value::Null, failures: 0 };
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
fn many(start: i64, value: f64) -> Incoming {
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

    make_room(&store);
    store.alive(NOON + MINUTE + 59_999).unwrap();
    assert!(store.waiting_since().is_some(), "tried once a minute");
    store.alive(NOON + 2 * MINUTE).unwrap();
    assert_eq!(store.waiting_since(), None);
    assert_eq!(count(&store, "metric_point"), 501);
    assert_eq!(sum(&store, 501 * MINUTE, NOON), expected);
    drop(store);
    let store = Store::open(&dir.path().join("stackmooa.db")).unwrap();
    assert_eq!(sum(&store, 501 * MINUTE, NOON), expected);
    assert_eq!(count(&store, "monitor_run"), 1);
    assert_eq!(off(&store, 0, i64::MAX, NOON + 2 * MINUTE), []);
}

#[test]
fn what_waits_longer_than_two_hours_is_given_up_and_counts_as_not_read() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    store.alive(NOON).unwrap();
    store.fill_up();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    let mut now = NOON;
    while now < NOON + 2 * HOUR {
        now += MINUTE;
        store.alive(now).unwrap();
    }
    assert_eq!(sum(&store, HOUR, NOON), Answer::Known(60.0));
    let later = many(NOON + 2 * HOUR + MINUTE + 500 * MINUTE, 2.0);
    store.take_in(later, NOON + 2 * HOUR + MINUTE).unwrap();
    assert_eq!(sum(&store, HOUR, NOON), Answer::Unknown(Why::NotCheckedYet));
    assert_eq!(off(&store, 0, i64::MAX, NOON + 2 * HOUR), [], "the app was on all the same");
    make_room(&store);
    store.alive(NOON + 2 * HOUR + 2 * MINUTE).unwrap();
    assert_eq!((store.waiting_since(), count(&store, "metric_point")), (None, 500));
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
    make_room(&store);
    add_service(&store, "service-3");
    assert!(store.take_in(Incoming { service_id: "service-3".into(), ..many(NOON, 1.0) }, NOON + 1).unwrap().is_waiting);
    store.alive(NOON + MINUTE).unwrap();
    assert_eq!((store.waiting_since(), count(&store, "metric_point")), (None, 1000));
}

// ── File broken ──────────────────────────────────────────

const FILLED: &str = "
    INSERT INTO connection (id, provider, auth_kind, secret_ref, status, created_ms) VALUES ('c1', 'vercel', 'token', 'secret-1', 'ok', 0);
    INSERT INTO resource (id, service_id, connection_id, alias, provider_id, name) VALUES ('r', 'service-1', 'c1', 'r1', 'p', 'Shop');
    INSERT INTO channel (id, kind, secret_ref) VALUES ('d', 'discord', 'secret-2'), ('o', 'os', NULL);
    INSERT INTO setting VALUES ('locale', '\"en\"'), ('records.other', '1');
    INSERT INTO intent_answer VALUES ('service-1', 'advisors.security', 'k', 'intended', 'WARN', 0);
    INSERT INTO rule_off VALUES ('service-1', 'SB-4', 0);
    INSERT INTO finding_ack VALUES ('service-1', 'f', 'warning', NULL, 0);";

/// A closed store with something in every table that is carried over, and an older shape of one of them.
fn filled(dir: &TempDir) -> PathBuf {
    let store = new_store(dir);
    store.with(|connection| Ok(connection.execute_batch(FILLED)?)).unwrap();
    store.with(|connection| Ok(connection.execute_batch("ALTER TABLE resource DROP COLUMN region")?)).unwrap();
    store.take_in(many(NOON, 1.0), NOON).unwrap();
    dir.path().join("stackmooa.db")
}

/// Overwrites the first page of a table.
fn damage(path: &Path, table: &str) {
    let connection = Connection::open(path).unwrap();
    let page: u32 = connection.query_row("SELECT rootpage FROM sqlite_schema WHERE name = ?1", [table], |row| row.get(0)).unwrap();
    let size: u32 = connection.query_row("PRAGMA page_size", [], |row| row.get(0)).unwrap();
    drop(connection);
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

#[test]
fn starting_over_keeps_what_the_user_set_up_and_puts_the_broken_file_aside() {
    let dir = TempDir::new();
    let path = filled(&dir);
    damage(&path, "metric_point");
    let broken = bytes(&path);

    let (store, report) = Store::start_over(None, &path, NOON).unwrap();

    assert_eq!(report.aside, format!("stackmooa.db.broken-{NOON}"));
    assert_eq!(bytes(&dir.path().join(&report.aside)), broken);
    assert!(report.tables.iter().all(|table| table.is_complete), "{report:?}");
    let kept: Vec<usize> = report.tables.iter().map(|table| table.rows).collect();
    assert_eq!(kept, [1, 1, 1, 2, 2, 1, 1, 1]);
    assert_eq!(store.setting::<String>("locale").unwrap().as_deref(), Some("en"));
    assert_eq!(store.setting::<i64>("records.other").unwrap(), None, "notes about the old data are gone");
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::Known(vec!["secret-1".into(), "secret-2".into()]));
    assert_eq!(sum(&store, HOUR, NOON), Answer::Unknown(Why::NotCheckedYet));
    store.take_in(many(NOON, 1.0), NOON).unwrap();
}

#[test]
fn secrets_stay_unknown_for_good_once_their_rows_were_lost() {
    for (table, is_known) in [("connection", false), ("channel", false), ("setting", false), ("rule_off", true)] {
        let dir = TempDir::new();
        let path = filled(&dir);
        damage(&path, table);
        let (store, report) = Store::start_over(None, &path, NOON).unwrap();
        let lost: Vec<&str> = report.tables.iter().filter(|kept| !kept.is_complete).map(|kept| kept.table.as_str()).collect();
        // A project without its connection has no place in the new file either.
        assert_eq!(lost, if table == "connection" { vec!["connection", "resource"] } else { vec![table] });
        assert_eq!(store.secret_refs().unwrap() != SecretRefs::NotKnown, is_known, "{table}");
        drop(store);
        damage(&path, "metric_point");
        let (store, _) = Store::start_over(None, &path, NOON).unwrap();
        assert_eq!(store.secret_refs().unwrap() != SecretRefs::NotKnown, is_known, "{table}, after a second time");
        assert!(dir.path().join(format!("stackmooa.db.broken-{}", NOON + 1)).exists(), "the first one is not overwritten");
    }
}

#[test]
fn a_file_that_is_no_database_goes_aside_with_everything_beside_it() {
    let dir = TempDir::new();
    let path = dir.path().join("stackmooa.db");
    let parts = ["", "-wal", "-shm"].map(|part| (part, format!("not a database {part} ").repeat(400)));
    for (part, text) in &parts {
        fs::write(dir.path().join(format!("stackmooa.db{part}")), text).unwrap();
    }
    let (store, report) = Store::start_over(None, &path, NOON).unwrap();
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
        let fresh: Fresh = rescue::prepare(&source, &path, NOON).unwrap();
        drop(source);
        // The app dies after this many of the old files were moved.
        for part in ["-wal", "-shm", ""].into_iter().take(moved) {
            fs::rename(dir.path().join(format!("stackmooa.db{part}")), fresh.aside_part(&path, part)).unwrap();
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
    let (store, _) = Store::start_over(None, &path, NOON).unwrap();
    assert_eq!(count(&store, "channel"), 2);
}

#[test]
fn a_sound_or_a_newer_file_is_not_started_over() {
    let dir = TempDir::new();
    let path = filled(&dir);
    assert!(matches!(Store::start_over(None, &path, NOON), Err(StartOverError::NotBroken)));
    damage(&path, "metric_point");
    let newer = Connection::open(&path).unwrap();
    newer.pragma_update(None, "user_version", 99).unwrap();
    drop(newer);
    let before = bytes(&path);
    assert!(matches!(Store::start_over(None, &path, NOON), Err(StartOverError::Newer)));
    assert_eq!(bytes(&path), before);
}

/// Only Windows refuses to rename a file that is open.
#[cfg(windows)]
#[test]
fn a_file_in_use_is_left_as_it_was() {
    let dir = TempDir::new();
    let path = filled(&dir);
    damage(&path, "metric_point");
    let user = Store::open_with(&dir.path().join("other.db"), &super::migrations()).unwrap();
    let open = Connection::open(&path).unwrap();
    let before = bytes(&path);
    assert!(matches!(Store::start_over(Some(user), &path, NOON), Err(StartOverError::Store(_))));
    assert_eq!(bytes(&path), before);
    assert!(!names(&dir).iter().any(|name| name.contains("fresh") || name.contains("broken")));
    drop(open);
    Store::start_over(None, &path, NOON).unwrap();
}

// ── Removing ─────────────────────────────────────────────

#[test]
fn removing_takes_everything_that_belongs_to_it() {
    let dir = TempDir::new();
    let store = Store::open(&filled(&dir)).unwrap();
    assert_eq!(store.remove_connection("c1").unwrap().as_deref(), Some("secret-1"));
    assert_eq!(store.remove_connection("c1").unwrap(), None);
    assert_eq!(count(&store, "resource"), 0);
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::Known(vec!["secret-2".into()]));
    assert!(store.remove_service(SERVICE).unwrap());
    assert!(!store.remove_service(SERVICE).unwrap());
    for table in ["metric_series", "metric_point", "intent_answer", "rule_off", "finding_ack"] {
        assert_eq!(count(&store, table), 0, "{table}");
    }
    assert_eq!(count(&store, "channel"), 2);
    let event = json!({ "type": "fact", "fact": "supabase.plan", "target": "supabase@r2", "value": 1, "at": iso(NOON - DAY).unwrap() });
    assert!(matches!(store.take_in(batch(NOON, json!([event])), NOON), Err(TakeInError::UnknownService)));
}
