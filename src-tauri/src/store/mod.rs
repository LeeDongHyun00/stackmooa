//! SQLite 저장소. 다른 모듈은 여기 있는 함수로만 읽고 쓴다.

mod backup;
mod settings;
#[cfg(test)]
mod tests;

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use rusqlite::ffi::{SQLITE_IOERR_SHMSIZE, SQLITE_IOERR_TRUNCATE};
use rusqlite::{Connection, ErrorCode};
use rusqlite_migration::{M, Migrations, SchemaVersion};

const BUSY_WAIT: Duration = Duration::from_secs(5);

/// 앞에서부터 차례로 적용한다. 배포한 줄은 고치거나 지우지 않고, 뒤에 더하기만 한다.
fn migrations() -> Migrations<'static> {
    Migrations::new(vec![step(include_str!("../../migrations/0001_init.sql"))])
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
    #[error("DB를 쓸 수 없다: {0}")]
    Other(String),
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        let extended = error.sqlite_error().map(|error| error.extended_code);
        if matches!(extended, Some(SQLITE_IOERR_SHMSIZE | SQLITE_IOERR_TRUNCATE)) {
            return Self::Io(error.to_string());
        }
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::Corrupt(error.to_string()),
            Some(ErrorCode::DiskFull) => Self::Full,
            _ => Self::Other(error.to_string()),
        }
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

/// 쓰는 연결은 하나다.
#[derive(Debug)]
pub struct Store {
    folder: PathBuf,
    connection: Mutex<Connection>,
}

impl Store {
    /// 파일을 열고 지금 판으로 이전한다. 이미 자료가 있으면 이전하기 전에 백업을 만든다.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::open_with(path, &migrations())
    }

    fn open_with(path: &Path, migrations: &Migrations<'_>) -> Result<Self, StoreError> {
        let folder = path.parent().unwrap_or(Path::new("")).to_owned();
        fs::create_dir_all(&folder)?;
        let connection = connect(path, migrations).map_err(|error| tell_full(error, || is_full(&folder)))?;
        Ok(Self { folder, connection: Mutex::new(connection) })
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
        let mut connection = self.connection.lock().unwrap_or_else(PoisonError::into_inner);
        work(&mut connection).map_err(|error| tell_full(error, || is_full(&self.folder)))
    }
}

/// 가득 찬 디스크에서는 WAL의 공유 메모리 파일(32KB)을 늘리지 못해 먼저 실패한다. SQLite는 그것을 디스크 부족이라고 하지 않는다.
fn tell_full(error: StoreError, is_full: impl FnOnce() -> bool) -> StoreError {
    match error {
        StoreError::Io(_) if is_full() => StoreError::Full,
        other => other,
    }
}

fn is_full(folder: &Path) -> bool {
    const ENOUGH: usize = 64 * 1024;
    let probe = folder.join(format!("space-{}.tmp", std::process::id()));
    let written = fs::write(&probe, vec![1; ENOUGH]);
    // 지우지 못해도 다음에 같은 이름으로 덮어쓴다.
    let _ = fs::remove_file(&probe);
    written.is_err_and(|error| error.kind() == ErrorKind::StorageFull)
}

fn connect(path: &Path, migrations: &Migrations<'_>) -> Result<Connection, StoreError> {
    let mut connection = Connection::open(path)?;
    connection.busy_timeout(BUSY_WAIT)?;
    let found = usize::try_from(connection.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))?).unwrap_or(usize::MAX);
    let known = latest_version(migrations)?;
    if found > known {
        return Err(StoreError::Newer { found, known });
    }
    check(&connection)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    if found > 0 && found < known {
        backup::create(&connection, path, found)?;
    }
    // 켜진 채로 부모 표를 다시 만들면 딸린 줄이 말없이 지워진다. 트랜잭션 안에서는 바꿀 수 없어 밖에서 끈다.
    connection.pragma_update(None, "foreign_keys", "OFF")?;
    migrations.to_latest(&mut connection)?;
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

/// 깨진 파일에 덮어쓰지 않도록 쓰기 전에 본다.
fn check(connection: &Connection) -> Result<(), StoreError> {
    let result: String = connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if result == "ok" { Ok(()) } else { Err(StoreError::Corrupt(result)) }
}
