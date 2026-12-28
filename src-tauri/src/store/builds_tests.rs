//! Files that earlier builds left on somebody's PC. `builds/` holds the first migration as each of them had it.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use rusqlite_migration::Migrations;

use super::backup::row_counts;
use super::trouble_tests::damage;
use super::{STEPS, SecretRefs, Store, Waiting, latest_version, migrations, rescue, step};
use crate::testing::TempDir;

const NOW: &str = include_str!("../../migrations/0001_init.sql");
const BUILD_OF_12_25: &str = include_str!("builds/2026-12-25.sql");
const OTHER_BUILDS: [(&str, &str); 2] = [("first of 12-24", rescue::BUILDS_WITHOUT_AI[0]), ("second of 12-24", rescue::BUILDS_WITHOUT_AI[1])];

/// What every build could store.
const SET_UP: &str = "
    INSERT INTO service (id, name, created_ms) VALUES ('s', 'Shop', 0);
    INSERT INTO connection (id, provider, auth_kind, secret_ref, status, created_ms) VALUES ('c', 'vercel', 'token', 'secret-1', 'ok', 0);
    INSERT INTO resource (id, service_id, connection_id, alias, provider_id, name) VALUES ('r', 's', 'c', 'r1', 'p', 'Shop');
    INSERT INTO channel (id, kind, secret_ref) VALUES ('d', 'discord', 'secret-2');
    INSERT INTO setting VALUES ('locale', '\"en\"'), ('theme', '\"dark\"');
    INSERT INTO intent_answer VALUES ('s', 'advisors.security', 'k', 'intended', 'WARN', 0);
    INSERT INTO rule_off VALUES ('s', 'SB-4', 0);
    INSERT INTO finding_ack VALUES ('s', 'f', 'warning', NULL, 0);";

/// The rest of the tables of 12-25.
const RECORDED: &str = "
    INSERT INTO node VALUES ('s', 'site@r1', 'site', NULL, '{}', 'present', 1, 2, 3, 4, 5);
    INSERT INTO edge VALUES ('s', 'client>site@r1', 'client', 'site@r1', 'observed', 1, 1, 2, 3);
    INSERT INTO topology_seen VALUES ('s', 'vercel@r1', 'site', '', 1, 2);
    INSERT INTO topology_read VALUES ('s', 'vercel@r1', 'vercel.project', 1, NULL);
    INSERT INTO metric_series VALUES (1, 's', 'requests.count', 'site@r1', '{}', 'measured');
    INSERT INTO metric_point VALUES (1, 60, 0, 5, NULL, 60), (1, 300, 0, 25, NULL, 240);
    INSERT INTO usual VALUES (1, -1, 5, 3, 0);
    INSERT INTO fact VALUES ('s', 'supabase.plan', 'supabase@r2', '', '1', 0, 0);
    INSERT INTO event VALUES ('s', 'e', 'deploy', 'source', 'vercel@r1', NULL, 'info', 'confirmed', '{}', 0, NULL);
    INSERT INTO object_set VALUES ('s', 'advisors.security', 'supabase@r2', 1, NULL);
    INSERT INTO inventory_object VALUES ('s', 'advisors.security', 'supabase@r2', 'k', NULL, 'g', 'WARN', 'l', '{}', 0, 0, NULL);
    INSERT INTO finding VALUES ('s', 'f', 0, 'rule', 'SB-4', 'incident', 'warning', 'confirmed', 'open', '{}', 0, NULL, 0, NULL, NULL);
    INSERT INTO rule_state VALUES ('s', 'rule', 'site@r1', '', 'clear', NULL, 0, NULL, '{}', NULL, '[]');
    INSERT INTO coverage VALUES ('s', 'SB-4', 'site@r1', 'on', NULL, NULL, '[]', NULL, NULL, NULL, NULL);
    INSERT INTO monitor_run VALUES (1, 0, 60000);
    INSERT INTO collector_state VALUES ('s', 'vercel.project', 'vercel@r1', 0, '{}', 0);
    INSERT INTO ai_setup VALUES (1, 'openai', 'm', NULL, 'secret-3', 0);
    INSERT INTO notice_state VALUES ('s', 'f', 0, 0, 'opened', 'warning', '[]', 0);
    INSERT INTO notification VALUES (1, 'x', 's', 'f', 0, 'd', 'opened', 'k', 0, 0, NULL, NULL, 'sent');
    INSERT INTO log_sample VALUES (1, 's', 'f', 0, 'site@r1', 0, 'a line');";

/// A closed file as that build wrote it.
fn file_of(dir: &TempDir, build: &str, rows: &[&str]) -> PathBuf {
    let path = dir.path().join("stackmooa.db");
    let mut connection = Connection::open(&path).unwrap();
    connection.pragma_update(None, "journal_mode", "WAL").unwrap();
    Migrations::new(vec![step(build)]).to_latest(&mut connection).unwrap();
    rows.iter().for_each(|rows| connection.execute_batch(rows).unwrap());
    path
}

/// The files that were put aside, without the journals that went with them.
fn aside(path: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(path.parent().unwrap()).unwrap().map(|entry| entry.unwrap().path());
    let is_file = |name: &str| name.contains(".broken-") && !name.ends_with("-wal") && !name.ends_with("-shm");
    files.filter(|file| is_file(&file.to_string_lossy())).collect()
}

/// Everything in all tables, as text.
fn contents(path: &Path) -> Vec<String> {
    let connection = Connection::open(path).unwrap();
    let tables = row_counts(&connection).unwrap();
    let rows = |table: &String| {
        let mut query = connection.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let width = query.column_count();
        let read = query.query_map([], |row| (0..width).map(|index| row.get::<_, rusqlite::types::Value>(index)).collect::<Result<Vec<_>, _>>()).unwrap();
        read.map(|row| format!("{table}: {:?}", row.unwrap())).collect::<Vec<_>>()
    };
    tables.keys().flat_map(rows).collect()
}

/// What the project of `SET_UP` is now. The provider comes from its connection.
fn has_its_project(path: &Path) -> bool {
    let of = "SELECT count(*) FROM resource WHERE (id, service_id, connection_id, provider, alias, provider_id, name) = ('r', 's', 'c', 'vercel', 'r1', 'p', 'Shop')";
    Connection::open(path).unwrap().query_row(of, [], |row| row.get::<_, i64>(0)).unwrap() == 1
}

/// People have files with exactly these tables. A change is a new migration.
#[test]
fn the_first_migration_is_never_changed_again() {
    assert_eq!(NOW, BUILD_OF_12_25);
}

#[test]
fn a_file_of_the_build_of_12_25_is_opened_with_everything_in_it() {
    let dir = TempDir::new();
    let path = file_of(&dir, BUILD_OF_12_25, &[SET_UP, RECORDED]);
    let empty: Vec<_> = row_counts(&Connection::open(&path).unwrap()).unwrap().into_iter().filter(|(_, rows)| *rows == 0).collect();
    assert!(empty.is_empty(), "nothing would notice if these were lost: {empty:?}");
    let before = contents(&path);

    drop(Store::open(&path).unwrap());

    let after = contents(&path);
    // Of the map only what the user set stays. The rest is made anew from what was read, and so are the states of the rules.
    let is_map = |row: &&String| row.starts_with("node: ") || row.starts_with("edge: ");
    // A problem also got a list of its steps, which is empty, and whether it was on the screen, which nobody knows.
    let before: Vec<String> =
        before.into_iter().map(|row| if row.starts_with("finding: ") { row.replace("Null]", "Null, Text(\"[]\"), Integer(0)]") } else { row }).collect();
    let lost: Vec<_> =
        before.iter().filter(|row| !is_map(row) && !row.starts_with("resource:") && !row.starts_with("rule_state:") && !after.contains(row)).collect();
    assert!(lost.is_empty(), "{lost:?}");
    let map: Vec<_> = after.iter().filter(is_map).collect();
    assert_eq!(map, [r#"edge: [Text("s"), Text("client>site@r1"), Integer(1)]"#, r#"node: [Text("s"), Text("site@r1"), Real(1.0), Real(2.0)]"#]);
    assert!(has_its_project(&path), "{after:?}");
    assert!(aside(&path).is_empty());
}

#[test]
fn a_file_with_the_tables_of_an_earlier_build_goes_aside_and_what_the_user_set_up_is_carried_over() {
    for (name, build) in OTHER_BUILDS {
        let dir = TempDir::new();
        let path = file_of(&dir, build, &[SET_UP]);
        let before = contents(&path);

        let store = Store::open(&path).unwrap();

        assert_eq!(store.setting::<String>("locale").unwrap().as_deref(), Some("en"), "{name}");
        assert_eq!(store.setting::<String>("theme").unwrap().as_deref(), Some("dark"), "{name}");
        // That build could store no key for an AI, so none was lost and the vault can still be tidied.
        assert_eq!(store.secret_refs().unwrap(), SecretRefs::Known(vec!["secret-1".into(), "secret-2".into()]), "{name}");
        let report = store.started_over().unwrap().unwrap();
        assert!(report.tables.iter().all(|table| table.is_complete), "{name}: {report:?}");
        assert!(has_its_project(&path), "{name}");
        store.with(|connection| Ok(connection.execute("INSERT INTO fact VALUES ('s', 'supabase.plan', 'supabase@r2', '', '1', 0, 0)", [])?)).unwrap();
        drop(store);

        let old = aside(&path);
        assert_eq!(old, [path.with_file_name(&report.aside)], "{name}");
        assert_eq!(contents(&old[0]), before, "{name}: the old file still has everything");
        let store = Store::open(&path).unwrap();
        assert_eq!(store.setting::<String>("locale").unwrap().as_deref(), Some("en"), "{name}");
        drop(store);
        assert_eq!(aside(&path).len(), 1, "{name}: the next start changes nothing");
    }
}

/// The last writes of an app that was killed are only in the `-wal`.
/// The map as an earlier build wrote it: one place was moved, one road hidden, and the user touched nothing else.
const MAP_OF_12_24: &str = "
    INSERT INTO node (service_id, id, kind, label_json, presence, moved_x, moved_y, updated_ms)
        VALUES ('s', 'site@r1', 'site', '{}', 'present', 1, 2, 5), ('s', 'client', 'client', '{}', 'present', NULL, NULL, 5);
    INSERT INTO edge (service_id, id, from_node, to_node, evidence, hidden, updated_ms)
        VALUES ('s', 'client>site@r1', 'client', 'site@r1', 'assumed', 1, 5), ('s', 'client>data_api@r2', 'client', 'data_api@r2', 'assumed', 0, 5);";

fn what_the_user_set_on_the_map(path: &Path) -> Vec<String> {
    contents(path).into_iter().filter(|row| row.starts_with("node: ") || row.starts_with("edge: ")).collect()
}

#[test]
fn moved_places_and_hidden_roads_go_along_when_a_file_goes_aside() {
    let expected = [r#"edge: [Text("s"), Text("client>site@r1"), Integer(1)]"#, r#"node: [Text("s"), Text("site@r1"), Real(1.0), Real(2.0)]"#];
    for (name, build) in OTHER_BUILDS {
        let dir = TempDir::new();
        let path = file_of(&dir, build, &[SET_UP, MAP_OF_12_24]);
        let store = Store::open(&path).unwrap();
        let report = store.started_over().unwrap().unwrap();
        let kept = |table: &str| report.tables.iter().find(|kept| kept.table == table).map(|kept| (kept.rows, kept.is_complete));
        assert_eq!((kept("node"), kept("edge")), (Some((1, true)), Some((1, true))), "{name}");
        drop(store);
        assert_eq!(what_the_user_set_on_the_map(&path), expected, "{name}");
    }
}

#[test]
fn moved_places_and_hidden_roads_go_along_when_the_user_starts_over() {
    let dir = TempDir::new();
    let path = file_of(&dir, BUILD_OF_12_25, &[SET_UP, RECORDED]);
    drop(Store::open(&path).unwrap());
    let set = what_the_user_set_on_the_map(&path);
    assert_eq!(set.len(), 2);
    damage(&path, "log_sample");
    assert!(Store::open(&path).is_err());

    let (store, _) = Store::start_over(&Waiting::default(), &path, 1).unwrap();

    drop(store);
    assert_eq!(what_the_user_set_on_the_map(&path), set);
}

#[test]
fn what_an_earlier_build_wrote_last_is_carried_over_too() {
    let (dir, other) = (TempDir::new(), TempDir::new());
    let old = file_of(&other, OTHER_BUILDS[0].1, &[SET_UP]);
    let running = Connection::open(&old).unwrap();
    running.execute("INSERT INTO setting VALUES ('late', 'true')", []).unwrap();
    let path = dir.path().join("stackmooa.db");
    for part in ["", "-wal"] {
        fs::copy(rescue::beside(&old, part), rescue::beside(&path, part)).unwrap();
    }
    assert!(fs::metadata(rescue::beside(&path, "-wal")).unwrap().len() > 0);
    assert_eq!(Store::open(&path).unwrap().setting::<bool>("late").unwrap(), Some(true));
}

#[test]
fn a_file_whose_version_is_lower_than_its_tables_goes_aside() {
    for added in ["CREATE TABLE added (id INTEGER PRIMARY KEY) STRICT;", "ALTER TABLE event ADD COLUMN added TEXT;", "CREATE INDEX added ON event (kind);"] {
        let next = Migrations::new(STEPS.iter().copied().chain([added]).map(step).collect());
        let dir = TempDir::new();
        let path = dir.path().join("stackmooa.db");
        Store::open_with(&path, &next).unwrap().save_setting("locale", &"en").unwrap();
        drop(Store::open_with(&path, &next).unwrap());
        assert!(aside(&path).is_empty(), "{added}: with the right number it stays");
        Connection::open(&path).unwrap().pragma_update(None, "user_version", i64::try_from(STEPS.len()).unwrap()).unwrap();

        let store = Store::open_with(&path, &next).unwrap();

        assert_eq!(store.setting::<String>("locale").unwrap().as_deref(), Some("en"), "{added}");
        assert_eq!(aside(&path).len(), 1, "{added}");
    }
}

/// If the table is gone although the others are there, the file may be damaged: then the names of secrets may be lost.
#[test]
fn a_missing_table_of_every_build_counts_as_lost() {
    let dir = TempDir::new();
    let path = file_of(&dir, OTHER_BUILDS[0].1, &[SET_UP, "DROP TABLE channel;"]);
    let store = Store::open(&path).unwrap();
    assert_eq!(store.secret_refs().unwrap(), SecretRefs::NotKnown);
    assert_eq!(store.setting::<String>("locale").unwrap().as_deref(), Some("en"));
}

/// Only the builds of 12-24 had no table for the AI. In any other file it was there, and with it the name of a key.
#[test]
fn a_missing_table_for_the_ai_counts_as_lost_unless_the_build_never_had_it() {
    let changed = "ALTER TABLE event ADD COLUMN added TEXT;";
    let files = [
        ("12-25", BUILD_OF_12_25, vec![SET_UP, RECORDED, "DROP TABLE ai_setup;"]),
        ("12-25, empty", BUILD_OF_12_25, vec!["DROP TABLE ai_setup;"]),
        ("a build nobody knows", OTHER_BUILDS[1].1, vec![SET_UP, changed]),
    ];
    for (name, build, rows) in files {
        let dir = TempDir::new();
        let store = Store::open(&file_of(&dir, build, &rows)).unwrap();
        assert_eq!(store.secret_refs().unwrap(), SecretRefs::NotKnown, "{name}");
        let report = store.started_over().unwrap().unwrap();
        let incomplete: Vec<_> = report.tables.iter().filter(|table| !table.is_complete).map(|table| table.table.as_str()).collect();
        assert_eq!(incomplete, ["ai_setup"], "{name}");
    }
}

/// Only Windows refuses to rename a file that is open.
#[cfg(windows)]
#[test]
fn an_earlier_file_that_is_in_use_stays_until_the_next_start() {
    let dir = TempDir::new();
    let path = file_of(&dir, OTHER_BUILDS[1].1, &[SET_UP]);
    let open = Connection::open(&path).unwrap();
    open.query_row("SELECT count(*) FROM setting", [], |row| row.get::<_, i64>(0)).unwrap();
    assert!(Store::open(&path).is_err());
    assert!(aside(&path).is_empty());
    drop(open);
    assert_eq!(Store::open(&path).unwrap().setting::<String>("locale").unwrap().as_deref(), Some("en"));
}

#[test]
fn a_new_file_has_the_tables_of_its_version() {
    let mut connection = Connection::open_in_memory().unwrap();
    migrations().to_latest(&mut connection).unwrap();
    assert!(super::shape::is_of_version(&connection, latest_version(&migrations()).unwrap(), &migrations()).unwrap());
}

/// Whose it is can't be told without its connection. It is not guessed, and the report says that something is missing.
#[test]
fn a_project_whose_connection_was_lost_is_reported() {
    let dir = TempDir::new();
    let lost = "PRAGMA foreign_keys = OFF; DELETE FROM connection;";
    let store = Store::open(&file_of(&dir, OTHER_BUILDS[1].1, &[SET_UP, lost])).unwrap();
    let report = store.started_over().unwrap().unwrap();
    let kept = report.tables.iter().find(|table| table.table == "resource").unwrap();
    assert_eq!((kept.rows, kept.is_complete), (0, false));
}
