//! SQLite 저장소. 다른 모듈은 여기 있는 함수로만 읽고 쓴다.

mod awake;
mod backup;
#[cfg(test)]
mod builds_tests;
mod cells;
mod condense;
#[cfg(test)]
mod condense_tests;
mod convert;
mod copy;
mod full;
mod map;
#[cfg(test)]
mod measure;
mod metrics;
#[cfg(test)]
mod model;
mod objects;
mod removal;
mod rescue;
mod samples;
mod settings;
mod setup;
#[cfg(test)]
mod setup_tests;
mod shape;
mod snapshot;
pub mod states;
#[cfg(test)]
mod states_tests;
mod take_in;
#[cfg(test)]
mod take_in_tests;
#[cfg(test)]
mod tests;
mod tidy;
mod topology;
#[cfg(test)]
mod trouble_tests;
mod vocabulary;

pub use awake::OffTime;
pub use cells::Labels;
pub use convert::{iso, millis, name_of};
pub use full::GivenUp;
pub use map::{FlowMap, roads};
pub use metrics::{Answer, KnownSum, MIN_KNOWN_RATIO, MetricQuery, ShareQuery, Span, Why};
pub use objects::{ObjectNow, ObjectsNow};
pub use removal::SecretRefs;
pub use rescue::{StartOverError, StartedOver, TableKept, Waited, Waiting};
pub use samples::LogSample;
pub use settings::Stored;
pub use setup::{NewProject, StoredConnection, StoredProject};
pub use snapshot::{CoverageNow, FactNow, Snapshot};
pub use states::{
    Ack, Acks, Entry, IntentAnswer, IntentAnswers, Judged, Lost, NotUnderstood, PastFinding, Remembered, States, Step, Steps, Told, Unread, id_of, parts_of,
    time,
};
pub use take_in::{Incoming, Progress, Skipped, TakeInError, TakenIn};

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::config::DbConfig;
use rusqlite::ffi::{SQLITE_IOERR_CORRUPTFS, SQLITE_IOERR_DATA, SQLITE_IOERR_READ, SQLITE_IOERR_SHMSIZE, SQLITE_IOERR_TRUNCATE};
use rusqlite::{Connection, ErrorCode, OpenFlags};
use rusqlite_migration::{M, Migrations, SchemaVersion};

const BUSY_WAIT: Duration = Duration::from_secs(5);
/// 준비해 둔 문장을 다시 쓴다. 기본값인 16개로는 한 번의 판단에서 쓰는 문장이 서로 밀려난다.
const STATEMENTS: usize = 64;

const STEPS: [&str; 5] = [
    include_str!("../../migrations/0001_init.sql"),
    include_str!("../../migrations/0002_disconnected_projects.sql"),
    include_str!("../../migrations/0003_map.sql"),
    include_str!("../../migrations/0004_judging.sql"),
    include_str!("../../migrations/0005_home.sql"),
];

/// 앞에서부터 차례로 적용한다. 배포한 줄은 고치거나 지우지 않고, 뒤에 더하기만 한다.
fn migrations() -> Migrations<'static> {
    Migrations::new(STEPS.iter().copied().map(step).collect())
}

/// 이전하는 동안에는 외래 키가 꺼져 있다. 그래서 단계마다 커밋하기 전에 어긋난 줄이 없는지 본다.
const fn step(sql: &str) -> M<'_> {
    M::up(sql).foreign_key_check()
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("DB 파일이 깨졌다: {0}")]
    Corrupt(String),
    #[error("디스크가 가득 찼다")]
    Full,
    #[error("더 새 판의 앱이 쓴 DB 파일이다(판 {found}, 이 앱은 {known}까지)")]
    Newer { found: usize, known: usize },
    #[error("이전하기 전의 백업이 원본과 다르다")]
    BackupMismatch,
    /// 파일의 크기를 바꾸지 못했다. 디스크가 가득 찼을 때도 이렇게 나와 `tell_full`이 가른다.
    #[error("DB 파일에 쓰지 못했다: {0}")]
    Io(String),
    /// 파일의 한 부분을 읽지 못했다. 디스크가 상했을 때와 잠깐 막혔을 때가 같아서 `tell_damaged`가 가른다.
    #[error("DB 파일을 읽지 못했다: {0}")]
    Unread(String),
    #[error("DB를 쓸 수 없다: {0}")]
    Other(String),
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        let extended = error.sqlite_error().map(|error| error.extended_code);
        if matches!(extended, Some(SQLITE_IOERR_SHMSIZE | SQLITE_IOERR_TRUNCATE)) {
            return Self::Io(text_of(&error));
        }
        match extended {
            Some(SQLITE_IOERR_READ) => return Self::Unread(text_of(&error)),
            Some(SQLITE_IOERR_CORRUPTFS | SQLITE_IOERR_DATA) => return Self::Corrupt(text_of(&error)),
            _ => {}
        }
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::Corrupt(text_of(&error)),
            Some(ErrorCode::DiskFull) => Self::Full,
            // 첫 쪽에서 표 모양의 판을 적은 칸이 깨지면 SQLite는 이 글만 준다.
            Some(ErrorCode::Unknown) if text_of(&error) == "unsupported file format" => Self::Corrupt(text_of(&error)),
            _ => Self::Other(text_of(&error)),
        }
    }
}

/// 파일을 열지 못했다는 글에는 이 PC의 경로가 들어 있다. 앱 로그에 적힐 수 있으므로 뺀다.
fn text_of(error: &rusqlite::Error) -> String {
    match error {
        rusqlite::Error::SqliteFailure(code, _) if code.code == ErrorCode::CannotOpen => code.to_string(),
        rusqlite::Error::InvalidPath(_) => "the path can't be used".to_owned(),
        other => other.to_string(),
    }
}

impl From<rusqlite_migration::Error> for StoreError {
    fn from(error: rusqlite_migration::Error) -> Self {
        match error {
            rusqlite_migration::Error::RusqliteError { err, .. } => err.into(),
            other => Self::Other(other.to_string()),
        }
    }
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        if error.kind() == ErrorKind::StorageFull { Self::Full } else { Self::Other(error.to_string()) }
    }
}

/// 쓰는 연결은 하나다. 읽는 연결은 따로 있어서 쓰는 동안에도 읽는다.
///
/// 잠그는 차례는 `reader`나 `writing`, 그다음 `held`, `connection`이다. 읽는 연결이 먼저 닫혀야 마지막에 닫는 쪽이 WAL을 정리한다.
#[derive(Debug)]
pub struct Store {
    folder: PathBuf,
    reader: Mutex<Connection>,
    /// 쓰는 차례. "디스크가 가득 찼나"를 보고 쓰기까지 다른 쓰기가 끼어들지 못하게 한다. 읽는 쪽은 기다리지 않는다.
    writing: Mutex<()>,
    /// 판단하는 차례. 읽고 판단하고 적는 동안 기억한 것이 바뀌지 않게 한다. 다른 모든 잠금보다 먼저 잡는다.
    judging: Mutex<()>,
    /// 디스크가 가득 찬 동안에만 있다.
    held: Mutex<Option<full::Held>>,
    /// 앱이 켜져 있던 동안들. 적지 못한 것은 적을 수 있을 때까지 들고 있다.
    awake: Mutex<Vec<awake::Awake>>,
    /// 버렸지만 아직 아무에게도 알리지 않은 것.
    given_up: Mutex<Vec<GivenUp>>,
    connection: Mutex<Connection>,
    /// 연결이 모두 닫힌 뒤에 지워지도록 맨 끝에 둔다.
    open: rescue::OpenMark,
}

impl Store {
    /// 파일을 열고 지금 판으로 이전한다. 이미 자료가 있으면 이전하기 전에 백업을 만든다.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::open_with(path, &migrations())
    }

    fn open_with(path: &Path, migrations: &Migrations<'_>) -> Result<Self, StoreError> {
        let folder = path.parent().unwrap_or(Path::new("")).to_owned();
        fs::create_dir_all(&folder)?;
        rescue::finish(path)?;
        let told = |error| tell_damaged(tell_full(error, || is_full(&folder)), path);
        create_if_missing(path, migrations).map_err(told)?;
        let connection = match connect(path, migrations).map_err(told)? {
            Some(connection) => connection,
            None => {
                rescue::put_other_tables_aside(path, clock_ms()).map_err(told)?;
                connect(path, migrations).map_err(told)?.ok_or_else(|| StoreError::Other("the new file has other tables as well".to_owned()))?
            }
        };
        let reader = open_reader(path).map_err(told)?;
        Ok(Self {
            folder,
            reader: Mutex::new(reader),
            writing: Mutex::new(()),
            judging: Mutex::new(()),
            held: Mutex::new(None),
            awake: Mutex::default(),
            given_up: Mutex::default(),
            connection: Mutex::new(connection),
            open: rescue::OpenMark::new(path),
        })
    }

    /// 디스크에 내려갈 때까지 기다리지 않는다. 견주기만 하고 버리는 파일을 위한 것이다. 다시 열면 원래대로다.
    #[cfg(test)]
    pub fn without_waiting_for_the_disk(self) -> Self {
        self.with(|connection| Ok(connection.pragma_update(None, "synchronous", "OFF")?)).unwrap();
        self
    }

    /// 디스크가 가득 찬 것처럼 만든다. 더 쓰면 `Full`이 난다.
    #[cfg(test)]
    pub fn fill_up(&self) {
        self.with(|connection| Ok(connection.pragma_update(None, "max_page_count", 1)?)).unwrap();
        while self.save_settings(&[(&format!("fill-{}", self.used()), "x".repeat(200).into())]).is_ok() {}
        while self.save_settings(&[(&format!("f{}", self.used()), 1.into())]).is_ok() {}
    }

    #[cfg(test)]
    fn used(&self) -> i64 {
        self.with(|connection| Ok(connection.query_row("SELECT count(*) FROM setting", [], |row| row.get(0))?)).unwrap()
    }

    fn with<T>(&self, work: impl FnOnce(&mut Connection) -> Result<T, StoreError>) -> Result<T, StoreError> {
        // 다른 스레드가 쓰다가 멈췄어도 SQLite의 트랜잭션은 되돌려져 있어 이어서 써도 된다.
        let mut connection = locked(&self.connection);
        work(&mut connection).map_err(|error| tell_damaged(tell_full(error, || is_full(&self.folder)), self.open.path()))
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 가득 찬 디스크에서는 WAL의 공유 메모리 파일(32KB)을 늘리지 못해 먼저 실패한다. SQLite는 그것을 디스크 부족이라고 하지 않는다.
fn tell_full(error: StoreError, is_full: impl FnOnce() -> bool) -> StoreError {
    match error {
        StoreError::Io(_) if is_full() => StoreError::Full,
        other => other,
    }
}

/// 읽지 못한 까닭이 상한 디스크면 깨진 파일이다. 잠깐 막힌 것이면 그대로 둔다. 멀쩡한 파일을 깨졌다고 하면 안 된다.
fn tell_damaged(error: StoreError, path: &Path) -> StoreError {
    let StoreError::Unread(text) = error else { return error };
    let cannot_read = |part: &&str| {
        let read = fs::File::open(rescue::beside(path, part)).and_then(|mut file| std::io::copy(&mut file, &mut std::io::sink()));
        read.is_err_and(|error| error.raw_os_error().is_some_and(is_damage))
    };
    if ["", "-wal"].iter().any(cannot_read) { StoreError::Corrupt(text) } else { StoreError::Unread(text) }
}

/// 운영체제가 디스크의 그 자리를 읽을 수 없다고 할 때의 번호
fn is_damage(code: i32) -> bool {
    // CRC, SECTOR_NOT_FOUND, READ_FAULT, DEVICE_HARDWARE_ERROR, IO_DEVICE, FILE_CORRUPT, DISK_CORRUPT
    const WINDOWS: [i32; 7] = [23, 27, 30, 483, 1117, 1392, 1393];
    const EIO: i32 = 5;
    if cfg!(windows) { WINDOWS.contains(&code) } else { code == EIO }
}

fn is_full(folder: &Path) -> bool {
    const ENOUGH: usize = 64 * 1024;
    let probe = folder.join(format!("space-{}.tmp", std::process::id()));
    let written = fs::write(&probe, vec![1; ENOUGH]);
    // 지우지 못해도 다음에 같은 이름으로 덮어쓴다.
    let _ = fs::remove_file(&probe);
    written.is_err_and(|error| error.kind() == ErrorKind::StorageFull)
}

/// 새 파일은 다른 이름으로 다 만든 다음에 옮긴다. 만들다 죽어도 빈 파일이 남지 않아, 0바이트인 파일은 언제나 깨진 것이다.
fn create_if_missing(path: &Path, migrations: &Migrations<'_>) -> Result<(), StoreError> {
    if path.try_exists()? {
        return if is_empty(path)? { Err(StoreError::Corrupt("the file is empty".to_owned())) } else { Ok(()) };
    }
    // 파일 없이 남은 WAL은 읽을 수 없지만 지우지도 않는다.
    if rescue::put_leftovers_aside(path, clock_ms())? {
        return Ok(());
    }
    let unfinished = rescue::beside(path, ".new");
    let remove = |file: &Path| ["-wal", "-journal", "-shm", ""].iter().try_for_each(|part| rescue::remove_if_there(&rescue::beside(file, part)));
    remove(&unfinished)?;
    let mut new = Connection::open(&unfinished)?;
    migrations.to_latest(&mut new)?;
    new.close().map_err(|(_, error)| error)?;
    // 사라진 파일이 남긴 WAL을 SQLite가 새 파일에 섞지 못하게 한다. 파일 없이는 읽을 수도 없다.
    remove(path)?;
    rescue::move_file(&unfinished, path)
}

/// 옆으로 치운 파일의 이름에만 쓴다. 이 PC의 시계가 틀려도 된다.
fn clock_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

fn is_empty(path: &Path) -> Result<bool, StoreError> {
    let file = fs::metadata(path)?;
    Ok(file.is_file() && file.len() == 0)
}

/// 멀쩡하지만 적힌 판과 표가 맞지 않는 파일이면 아무것도 쓰지 않고 None. 배포하기 전의 판들이 같은 번호로 다른 표를 만들었다.
fn connect(path: &Path, migrations: &Migrations<'_>) -> Result<Option<Connection>, StoreError> {
    let mut connection = Connection::open(path)?;
    keep_wal(&connection, true)?;
    connection.busy_timeout(BUSY_WAIT)?;
    keep_statements(&connection)?;
    let found = usize::try_from(connection.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))?).unwrap_or(usize::MAX);
    let known = latest_version(migrations)?;
    if found > known {
        return Err(StoreError::Newer { found, known });
    }
    check(&connection)?;
    check_head(&connection, path)?;
    if found > 0 && !shape::is_of_version(&connection, found, migrations)? {
        return Ok(None);
    }
    keep_wal(&connection, false)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    if found > 0 && found < known {
        backup::create(&connection, path, found)?;
    }
    // 켜진 채로 부모 표를 다시 만들면 딸린 줄이 말없이 지워진다. 트랜잭션 안에서는 바꿀 수 없어 밖에서 끈다.
    connection.pragma_update(None, "foreign_keys", "OFF")?;
    migrations.to_latest(&mut connection)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    Ok(Some(connection))
}

/// 보통은 마지막 연결이 닫힐 때 WAL을 본 파일에 옮기고 지운다. 깨진 파일에는 아무것도 쓰면 안 되므로 그것을 끈다.
fn keep_wal(connection: &Connection, keep: bool) -> Result<(), StoreError> {
    connection.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, keep)?;
    Ok(())
}

/// SQLite would prepare a question about a range of times again for every new time, because it looks at the time to choose the
/// way. All questions here have one good way, so it must not look.
fn keep_statements(connection: &Connection) -> Result<(), StoreError> {
    connection.set_prepared_statement_cache_capacity(STATEMENTS);
    connection.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG, true)?;
    Ok(())
}

fn open_reader(path: &Path) -> Result<Connection, StoreError> {
    let reader = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    reader.busy_timeout(BUSY_WAIT)?;
    keep_statements(&reader)?;
    Ok(reader)
}

/// 지금 판의 빈 DB. 디스크를 쓰지 않는다.
fn in_memory() -> Result<Connection, StoreError> {
    let mut connection = Connection::open_in_memory()?;
    keep_statements(&connection)?;
    migrations().to_latest(&mut connection)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    Ok(connection)
}

fn latest_version(migrations: &Migrations<'_>) -> Result<usize, StoreError> {
    let mut empty = Connection::open_in_memory()?;
    migrations.to_latest(&mut empty)?;
    match migrations.current_version(&empty)? {
        SchemaVersion::Inside(version) | SchemaVersion::Outside(version) => Ok(version.get()),
        SchemaVersion::NoneSet => Ok(0),
    }
}

/// 첫 쪽의 머리가 깨졌는데 `quick_check`가 알아채지 못하는 두 가지. 그대로 두면 쓰지도 열지도 못하면서 깨지지 않았다고 한다.
///
/// 읽기 전용이 아닌 연결로 한 번 읽은 다음에 부른다.
fn check_head(connection: &Connection, path: &Path) -> Result<(), StoreError> {
    // 쓰는 방식의 판이 모르는 것이면 SQLite는 말없이 읽기만 한다. 사용자가 읽기 전용으로 만든 파일은 깨진 것이 아니다.
    if connection.is_readonly("main")? && fs::OpenOptions::new().write(true).open(path).is_ok() {
        return Err(StoreError::Corrupt("the head says that nobody can write to the file".to_owned()));
    }
    // 이 앱은 표와 판을 한 번에 적는다. 표가 있는데 판이 0이면 판이 깨진 것이다.
    const TABLES_WITHOUT_VERSION: &str = "SELECT (SELECT user_version FROM pragma_user_version) = 0 AND EXISTS (SELECT 1 FROM sqlite_schema)";
    if connection.query_row(TABLES_WITHOUT_VERSION, [], |row| row.get(0))? {
        return Err(StoreError::Corrupt("the version of the tables is missing".to_owned()));
    }
    Ok(())
}

/// 깨진 파일에 덮어쓰지 않도록 쓰기 전에 본다.
fn check(connection: &Connection) -> Result<(), StoreError> {
    let result: String = connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if result == "ok" { Ok(()) } else { Err(StoreError::Corrupt(result)) }
}

#[cfg(test)]
pub fn add_test_service(store: &Store, id: &str) {
    take_in_tests::add_service(store, id);
}

/// To see what is in the file without a question of the app in between.
#[cfg(test)]
pub fn read_test_sql(store: &Store, sql: &str, mut each: impl FnMut(&rusqlite::Row<'_>)) {
    let read = store.with(|connection| {
        let mut query = connection.prepare(sql)?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            each(row);
        }
        Ok(())
    });
    read.unwrap();
}

/// Connects a project such as `supabase@r2`. Nothing is read of it.
#[cfg(test)]
pub fn connect_test_project(store: &Store, service: &str, id: &str) {
    let (provider, alias) = id.split_once('@').unwrap();
    run_test_sql(
        store,
        &format!(
            "INSERT OR IGNORE INTO connection (id, provider, auth_kind, secret_ref, status, created_ms) VALUES ('c-{id}', '{provider}', 'token', 'made-up-{id}', 'ok', 0);
             INSERT OR IGNORE INTO resource (id, service_id, connection_id, provider, alias, provider_id, name)
             VALUES ('p-{id}', '{service}', 'c-{id}', '{provider}', '{alias}', 'made-up-{id}', 'made up')"
        ),
    );
}

/// To put something into the file that no code writes, or not yet.
#[cfg(test)]
pub fn run_test_sql(store: &Store, sql: &str) {
    store.with(|connection| Ok(connection.execute_batch(sql)?)).unwrap();
}

/// More than fits into the pages that a file already has.
#[cfg(test)]
pub fn large_test_batch(service: &str) -> Incoming {
    Incoming { service_id: service.to_owned(), ..trouble_tests::many(0, 1.0) }
}
