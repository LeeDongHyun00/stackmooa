//! 이전하기 전의 백업. WAL을 쓰는 동안 파일만 복사하면 자료가 빠지므로 `VACUUM INTO`를 쓴다.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use super::StoreError;

/// 예: stackmooa.db → stackmooa.db.v1.backup
pub fn backup_path(database: &Path, version: usize) -> PathBuf {
    let mut name = database.as_os_str().to_owned();
    name.push(format!(".v{version}.backup"));
    PathBuf::from(name)
}

/// 백업을 만들고, 다시 열어 표마다 행 수가 같은지 본 뒤에만 성공한다.
pub fn create(connection: &Connection, database: &Path, version: usize) -> Result<PathBuf, StoreError> {
    let target = backup_path(database, version);
    let unfinished = target.with_extension("unfinished");
    if unfinished.exists() {
        fs::remove_file(&unfinished)?;
    }
    connection.execute("VACUUM INTO ?1", [unfinished.to_string_lossy()])?;
    let copy = Connection::open_with_flags(&unfinished, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    if row_counts(&copy)? != row_counts(connection)? {
        return Err(StoreError::BackupMismatch);
    }
    copy.close().map_err(|(_, error)| error)?;
    fs::rename(&unfinished, &target)?;
    Ok(target)
}

pub fn row_counts(connection: &Connection) -> Result<BTreeMap<String, i64>, StoreError> {
    let mut tables = connection.prepare("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")?;
    let names = tables.query_map([], |row| row.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
    names
        .into_iter()
        .map(|name| {
            let quoted = name.replace('"', "\"\"");
            let count = connection.query_row(&format!("SELECT count(*) FROM \"{quoted}\""), [], |row| row.get(0))?;
            Ok((name, count))
        })
        .collect()
}
