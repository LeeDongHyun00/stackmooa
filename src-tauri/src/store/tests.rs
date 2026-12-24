use std::fs;
use std::path::PathBuf;

use rusqlite::Connection;
use rusqlite_migration::Migrations;

use super::backup::{backup_path, row_counts};
use super::{Store, StoreError, is_full, migrations, step, tell_full};
use crate::testing::TempDir;

const FIRST: &str = include_str!("../../migrations/0001_init.sql");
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
    let next = Migrations::new(vec![step(FIRST), step("CREATE TABLE added (id INTEGER PRIMARY KEY) STRICT;")]);

    let store = Store::open_with(&path, &next).unwrap();

    assert_eq!(store.setting::<String>("locale").unwrap().as_deref(), Some("en"));
    let backup = Connection::open(backup_path(&path, 1)).unwrap();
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
    let broken = Migrations::new(vec![step(FIRST), step(FAILS_WITH_DATA)]);
    assert!(Store::open_with(&path, &broken).is_err());
    assert_eq!(Store::open(&path).unwrap().setting::<String>("locale").unwrap().as_deref(), Some("en"));
}

#[test]
fn refuses_a_file_written_by_a_newer_app_without_touching_it() {
    let dir = TempDir::new();
    let path = database(&dir);
    drop(Store::open(&path).unwrap());
    Connection::open(&path).unwrap().pragma_update(None, "user_version", 99).unwrap();
    assert!(matches!(Store::open(&path), Err(StoreError::Newer { found: 99, known: 1 })));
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
    assert!(matches!(tell_full(failed(SQLITE_IOERR_READ), || true), StoreError::Other(_)));
    let dir = TempDir::new();
    assert!(!is_full(dir.path()));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
