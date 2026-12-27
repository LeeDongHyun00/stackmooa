use std::fs;
use std::path::PathBuf;

use rusqlite::Connection;
use rusqlite_migration::Migrations;

use super::backup::{backup_path, row_counts};
use super::{Store, StoreError, Waiting, is_damage, is_full, migrations, step, tell_damaged, tell_full};
use crate::testing::{TempDir, logged};

const FIRST: &str = include_str!("../../migrations/0001_init.sql");
const SECOND: &str = include_str!("../../migrations/0002_disconnected_projects.sql");
const DESIGN: &str = include_str!("../../../docs/stage1/contracts/schema.sql");

fn database(dir: &TempDir) -> PathBuf {
    dir.path().join("data").join("stackmooa.db")
}

fn definitions(connection: &Connection) -> Vec<(String, String)> {
    let mut query = connection.prepare("SELECT name, coalesce(sql, '') FROM sqlite_schema ORDER BY name").unwrap();
    query.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).unwrap().map(Result::unwrap).collect()
}

#[test]
fn migrations_build_the_schema_in_the_contract() {
    let mut migrated = Connection::open_in_memory().unwrap();
    migrations().to_latest(&mut migrated).unwrap();
    let designed = Connection::open_in_memory().unwrap();
    designed.execute_batch(DESIGN).unwrap();

    let version = |connection: &Connection| connection.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0)).unwrap();
    assert_eq!(definitions(&migrated), definitions(&designed));
    assert_eq!(version(&migrated), version(&designed));
    assert!(definitions(&migrated).len() > 20);
}

#[test]
fn migrations_are_valid() {
    migrations().validate().unwrap();
}

#[test]
fn keeps_settings_after_closing_and_opening_again() {
    let dir = TempDir::new();
    let path = database(&dir);
    Store::open(&path).unwrap().save_setting("locale", &"en").unwrap();
    assert_eq!(Store::open(&path).unwrap().setting::<String>("locale").unwrap().as_deref(), Some("en"));
}

#[test]
fn missing_or_unreadable_settings_are_none() {
    let dir = TempDir::new();
    let store = Store::open(&database(&dir)).unwrap();
    store.save_setting("autostart", &"text").unwrap();
    assert_eq!(store.setting::<bool>("autostart").unwrap(), None);
    assert_eq!(store.setting::<bool>("nothing").unwrap(), None);
}

#[test]
fn backs_up_and_keeps_data_when_moving_to_a_newer_version() {
    let dir = TempDir::new();
    let path = database(&dir);
    Store::open(&path).unwrap().save_setting("locale", &"en").unwrap();
    let next = Migrations::new(vec![step(FIRST), step(SECOND), step("CREATE TABLE added (id INTEGER PRIMARY KEY) STRICT;")]);

    let store = Store::open_with(&path, &next).unwrap();

    assert_eq!(store.setting::<String>("locale").unwrap().as_deref(), Some("en"));
    let backup = Connection::open(backup_path(&path, 2)).unwrap();
    let counts = row_counts(&backup).unwrap();
    assert_eq!(counts.get("setting"), Some(&1));
    assert!(!counts.contains_key("added"));
}

/// 빈 DB에서는 되고, 저장한 값이 있으면 값을 바꾼 뒤에 실패한다.
const FAILS_WITH_DATA: &str = "UPDATE setting SET value_json = '1';
    CREATE TABLE copied (name TEXT CHECK (name <> 'locale')) STRICT;
    INSERT INTO copied SELECT name FROM setting;";

#[test]
fn a_failed_step_leaves_the_old_data_as_it_was() {
    let dir = TempDir::new();
    let path = database(&dir);
    Store::open(&path).unwrap().save_setting("locale", &"en").unwrap();
    let broken = Migrations::new(vec![step(FIRST), step(SECOND), step(FAILS_WITH_DATA)]);
    assert!(Store::open_with(&path, &broken).is_err());
    assert_eq!(Store::open(&path).unwrap().setting::<String>("locale").unwrap().as_deref(), Some("en"));
}

#[test]
fn refuses_a_file_written_by_a_newer_app_without_touching_it() {
    let dir = TempDir::new();
    let path = database(&dir);
    drop(Store::open(&path).unwrap());
    Connection::open(&path).unwrap().pragma_update(None, "user_version", 99).unwrap();
    assert!(matches!(Store::open(&path), Err(StoreError::Newer { found: 99, known: 2 })));
}

#[test]
fn a_file_of_the_first_version_keeps_its_projects_and_who_they_belong_to() {
    let dir = TempDir::new();
    let path = database(&dir);
    let first = Store::open_with(&path, &Migrations::new(vec![step(FIRST)])).unwrap();
    let rows = "INSERT INTO service (id, name, created_ms) VALUES ('s', 'Shop', 0);
        INSERT INTO connection (id, provider, auth_kind, secret_ref, status, created_ms) VALUES ('c', 'vercel', 'token', 'x', 'ok', 0);
        INSERT INTO resource (id, service_id, connection_id, alias, provider_id, name, region) VALUES ('r', 's', 'c', 'r1', 'p', 'Shop', 'fra1');";
    first.with(|connection| Ok(connection.execute_batch(rows)?)).unwrap();
    drop(first);
    let store = Store::open(&path).unwrap();
    let kept = |sql: &str| store.with(|connection| Ok(connection.query_row(sql, [], |row| row.get::<_, String>(0))?)).unwrap();
    let all = "SELECT id || service_id || coalesce(connection_id, '-') || provider || alias || provider_id || name || region FROM resource";
    assert_eq!(kept(all), "rscvercelr1pShopfra1");
    store.with(|connection| Ok(connection.execute_batch("DELETE FROM connection")?)).unwrap();
    assert_eq!(kept(all), "rs-vercelr1pShopfra1");
}

#[test]
fn refuses_a_broken_file_without_overwriting_it() {
    let dir = TempDir::new();
    let path = database(&dir);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = "이것은 DB가 아니다. ".repeat(400);
    fs::write(&path, &text).unwrap();
    assert!(matches!(Store::open(&path), Err(StoreError::Corrupt(_))));
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

const FAMILY: &str = "CREATE TABLE parent (id INTEGER PRIMARY KEY) STRICT;
    CREATE TABLE child (id INTEGER PRIMARY KEY, parent_id INTEGER NOT NULL REFERENCES parent (id) ON DELETE CASCADE) STRICT;
    INSERT INTO parent VALUES (1), (2); INSERT INTO child VALUES (10, 1), (20, 2);";

fn count(path: &PathBuf, table: &str) -> i64 {
    Connection::open(path).unwrap().query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row.get(0)).unwrap()
}

#[test]
fn rebuilding_a_parent_table_keeps_the_rows_that_belong_to_it() {
    let dir = TempDir::new();
    let path = database(&dir);
    let rebuild = "CREATE TABLE new_parent (id INTEGER PRIMARY KEY, name TEXT) STRICT;
        INSERT INTO new_parent (id) SELECT id FROM parent; DROP TABLE parent; ALTER TABLE new_parent RENAME TO parent;";
    drop(Store::open_with(&path, &Migrations::new(vec![step(FIRST), step(FAMILY)])).unwrap());

    let store = Store::open_with(&path, &Migrations::new(vec![step(FIRST), step(FAMILY), step(rebuild)])).unwrap();

    assert_eq!(count(&path, "child"), 2);
    store.with(|connection| Ok(connection.execute("DELETE FROM parent WHERE id = 1", [])?)).unwrap();
    assert_eq!(count(&path, "child"), 1, "이전이 끝나면 외래 키가 다시 켜진다");
}

#[test]
fn a_step_that_leaves_orphans_is_not_committed() {
    let dir = TempDir::new();
    let path = database(&dir);
    drop(Store::open_with(&path, &Migrations::new(vec![step(FIRST), step(FAMILY)])).unwrap());
    let careless = Migrations::new(vec![step(FIRST), step(FAMILY), step("DELETE FROM parent WHERE id = (SELECT max(id) FROM parent);")]);
    assert!(Store::open_with(&path, &careless).is_err());
    assert_eq!((count(&path, "parent"), count(&path, "child")), (2, 2));
}

#[test]
fn a_full_disk_is_called_full_even_when_sqlite_only_says_io_error() {
    use rusqlite::ffi::{Error, SQLITE_IOERR_READ, SQLITE_IOERR_SHMSIZE, SQLITE_IOERR_TRUNCATE};
    let failed = |code| StoreError::from(rusqlite::Error::SqliteFailure(Error::new(code), None));
    for code in [SQLITE_IOERR_SHMSIZE, SQLITE_IOERR_TRUNCATE] {
        assert!(matches!(tell_full(failed(code), || true), StoreError::Full));
        assert!(matches!(tell_full(failed(code), || false), StoreError::Io(_)));
    }
    assert!(matches!(tell_full(failed(SQLITE_IOERR_READ), || true), StoreError::Unread(_)));
    let dir = TempDir::new();
    assert!(!is_full(dir.path()));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// A virus scanner that holds the file for a moment must not make the person start over.
#[test]
fn a_part_that_cannot_be_read_is_only_damage_if_the_system_says_so() {
    use rusqlite::ffi::{Error, SQLITE_IOERR_CORRUPTFS, SQLITE_IOERR_DATA, SQLITE_IOERR_READ};
    let failed = |code| StoreError::from(rusqlite::Error::SqliteFailure(Error::new(code), None));
    let dir = TempDir::new();
    let path = dir.path().join("a.db");
    assert!(matches!(tell_damaged(failed(SQLITE_IOERR_READ), &path), StoreError::Unread(_)), "a file that is gone");
    fs::write(&path, "sound").unwrap();
    assert!(matches!(tell_damaged(failed(SQLITE_IOERR_READ), &path), StoreError::Unread(_)));
    for code in [SQLITE_IOERR_CORRUPTFS, SQLITE_IOERR_DATA] {
        assert!(matches!(failed(code), StoreError::Corrupt(_)));
    }
    let (damage, held): (&[i32], &[i32]) = if cfg!(windows) { (&[23, 1117, 1393], &[5, 32, 33]) } else { (&[5], &[11, 13]) };
    assert!(damage.iter().all(|code| is_damage(*code)) && !held.iter().any(|code| is_damage(*code)));
}

#[test]
fn says_which_setting_it_cannot_understand_but_not_what_it_holds() {
    let dir = TempDir::new();
    let store = Store::open(&database(&dir)).unwrap();
    store.save_setting("autostart", &"private words").unwrap();
    let lines = logged(|| assert_eq!(store.setting::<bool>("autostart").unwrap(), None));
    assert!(lines.len() == 1 && lines[0].contains("autostart") && !lines[0].contains("private"), "{lines:?}");
    assert!(logged(|| assert_eq!(store.setting::<bool>("nothing").unwrap(), None)).is_empty(), "never stored is nothing odd");
}

/// Only a crash of the system or a broken disk leaves such a file. An empty database would look as if there never was any data.
#[test]
fn a_file_of_no_bytes_is_refused_and_can_be_started_over() {
    for has_backup in [false, true] {
        let dir = TempDir::new();
        let path = database(&dir);
        drop(Store::open(&path).unwrap());
        if has_backup {
            fs::copy(&path, backup_path(&path, 1)).unwrap();
        }
        fs::write(&path, "").unwrap();
        let backup = || fs::read(backup_path(&path, 1)).ok();
        let before = backup();
        for _ in 0..2 {
            assert!(matches!(Store::open(&path), Err(StoreError::Corrupt(_))), "with a backup: {has_backup}");
            assert_eq!(fs::metadata(&path).unwrap().len(), 0);
        }
        let (store, report) = Store::start_over(&Waiting::default(), &path, 7).unwrap();
        assert!(report.tables.iter().all(|table| !table.is_complete));
        store.save_setting("locale", &"en").unwrap();
        drop(store);
        assert_eq!(fs::metadata(path.with_file_name(&report.aside)).unwrap().len(), 0);
        assert_eq!(backup(), before);
        assert!(Store::open(&path).is_ok());
    }
}

#[test]
fn dying_while_the_first_file_is_made_leaves_no_half_one() {
    let dir = TempDir::new();
    let path = database(&dir);
    let names = || {
        let mut names: Vec<_> = fs::read_dir(path.parent().unwrap()).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    };
    let stops_halfway = Migrations::new(vec![step(FIRST), step("CREATE TABLE half (id INTEGER) STRICT; INSERT INTO nowhere VALUES (1);")]);
    assert!(Store::open_with(&path, &stops_halfway).is_err());
    assert!(!path.exists(), "{:?}", names());
    // What a dead process left of its try, at any moment of it.
    for (part, text) in [("", ""), ("", "half a file"), ("-journal", "half a change")] {
        fs::write(path.with_file_name(format!("stackmooa.db.new{part}")), text).unwrap();
        let store = Store::open(&path).unwrap();
        store.save_setting("locale", &"en").unwrap();
        drop(store);
        assert_eq!(names(), ["stackmooa.db"]);
        fs::remove_file(&path).unwrap();
    }
}

/// SQLite would mix them.
#[test]
fn a_new_file_takes_nothing_from_journals_of_a_file_that_is_gone() {
    let (dir, other) = (TempDir::new(), TempDir::new());
    let path = database(&dir);
    let store = Store::open(&database(&other)).unwrap();
    store.save_setting("locale", &"en").unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::copy(database(&other).with_file_name("stackmooa.db-wal"), path.with_file_name("stackmooa.db-wal")).unwrap();
    let new = Store::open(&path).unwrap();
    assert_eq!(new.setting::<String>("locale").unwrap(), None);
}
