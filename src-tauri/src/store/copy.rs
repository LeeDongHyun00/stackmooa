//! Copying whole tables between two databases, also from a damaged or an older one.

use rusqlite::types::Value;
use rusqlite::{Connection, ErrorCode, params_from_iter};

use super::StoreError;

/// How the copying of one table went.
#[derive(Debug, Default)]
pub(super) struct Copied {
    pub rows: usize,
    /// Set if something could not be read, or didn't fit into the new table.
    pub trouble: Option<StoreError>,
}

impl Copied {
    /// Locked is not damaged: that is trouble with the copying, not with the table. A part of the disk that can't be read counts as damage,
    /// otherwise a file on a failing disk could never be started over.
    fn failed(error: rusqlite::Error) -> Result<Self, StoreError> {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked | ErrorCode::OutOfMemory | ErrorCode::DiskFull) => Err(error.into()),
            _ => Ok(Self { rows: 0, trouble: Some(error.into()) }),
        }
    }
}

/// Copies every row that can still be read. Only columns that both tables have are taken.
pub(super) fn copy_table(from: &Connection, to: &Connection, table: &str) -> Result<Copied, StoreError> {
    let known = columns(to, table)?;
    let found = match columns(from, table) {
        Ok(found) => found,
        Err(error) => return Copied::failed(error),
    };
    let shared: Vec<String> = known.into_iter().filter(|column| found.contains(column)).map(|column| format!("\"{column}\"")).collect();
    if shared.is_empty() {
        return Ok(Copied { rows: 0, trouble: Some(StoreError::Other(format!("the table {table} is missing"))) });
    }
    let names = shared.join(", ");
    let marks = vec!["?"; shared.len()].join(", ");
    let insert = format!("INSERT INTO \"{table}\" ({names}) VALUES ({marks}) ON CONFLICT DO NOTHING");
    // A damaged page ends the reading. Coming from the other end finds what lies behind it.
    let forward = copy_rows(from, to, &format!("SELECT {names} FROM \"{table}\" NOT INDEXED ORDER BY rowid"), &insert)?;
    if forward.trouble.is_none() {
        return Ok(forward);
    }
    let backward = copy_rows(from, to, &format!("SELECT {names} FROM \"{table}\" NOT INDEXED ORDER BY rowid DESC"), &insert)?;
    Ok(Copied { rows: forward.rows + backward.rows, trouble: forward.trouble })
}

fn columns(connection: &Connection, table: &str) -> rusqlite::Result<Vec<String>> {
    let mut query = connection.prepare("SELECT name FROM pragma_table_info(?1)")?;
    let names = query.query_map([table], |row| row.get(0))?;
    names.collect()
}

fn copy_rows(from: &Connection, to: &Connection, select: &str, insert: &str) -> Result<Copied, StoreError> {
    let mut copied = Copied::default();
    let mut query = match from.prepare(select) {
        Ok(query) => query,
        Err(error) => return Copied::failed(error),
    };
    let width = query.column_count();
    let mut insert = to.prepare(insert)?;
    let mut rows = match query.query([]) {
        Ok(rows) => rows,
        Err(error) => return Copied::failed(error),
    };
    loop {
        let row = match rows.next() {
            Ok(Some(row)) => row,
            Ok(None) => return Ok(copied),
            Err(error) => return Ok(Copied { rows: copied.rows, ..Copied::failed(error)? }),
        };
        let values: Result<Vec<Value>, _> = (0..width).map(|index| row.get(index)).collect();
        let values = match values {
            Ok(values) => values,
            Err(error) => {
                copied.trouble = Some(error.into());
                continue;
            }
        };
        match insert.execute(params_from_iter(values)) {
            Ok(added) => copied.rows += added,
            // A row that breaks a rule of the new table is lost, the others are not. Anything else is trouble with the new file.
            Err(error) if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) => copied.trouble = Some(error.into()),
            Err(error) => return Err(error.into()),
        }
    }
}
