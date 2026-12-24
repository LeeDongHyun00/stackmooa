//! Copying whole tables between two databases, also from a damaged or an older one.

use rusqlite::types::Value;
use rusqlite::{Connection, ErrorCode, params_from_iter};

use super::StoreError;

/// How the copying of one table went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Copied {
    pub rows: usize,
    /// False if something could not be read, or didn't fit into the new table.
    pub is_complete: bool,
}

/// Copies every row that can still be read. Only columns that both tables have are taken.
pub(super) fn copy_table(from: &Connection, to: &Connection, table: &str) -> Result<Copied, StoreError> {
    let known = columns(to, table)?;
    let Ok(found) = columns(from, table) else { return Ok(Copied::default()) };
    let shared: Vec<String> = known.into_iter().filter(|column| found.contains(column)).map(|column| format!("\"{column}\"")).collect();
    if shared.is_empty() {
        return Ok(Copied::default());
    }
    let names = shared.join(", ");
    let marks = vec!["?"; shared.len()].join(", ");
    let insert = format!("INSERT INTO \"{table}\" ({names}) VALUES ({marks}) ON CONFLICT DO NOTHING");
    // A damaged page ends the reading. Coming from the other end finds what lies behind it.
    let forward = copy_rows(from, to, &format!("SELECT {names} FROM \"{table}\" NOT INDEXED ORDER BY rowid"), &insert)?;
    if forward.is_complete {
        return Ok(forward);
    }
    let backward = copy_rows(from, to, &format!("SELECT {names} FROM \"{table}\" NOT INDEXED ORDER BY rowid DESC"), &insert)?;
    Ok(Copied { rows: forward.rows + backward.rows, is_complete: false })
}

fn columns(connection: &Connection, table: &str) -> Result<Vec<String>, StoreError> {
    let mut query = connection.prepare("SELECT name FROM pragma_table_info(?1)")?;
    let names = query.query_map([table], |row| row.get(0))?;
    Ok(names.collect::<Result<_, _>>()?)
}

fn copy_rows(from: &Connection, to: &Connection, select: &str, insert: &str) -> Result<Copied, StoreError> {
    let mut copied = Copied { rows: 0, is_complete: true };
    let Ok(mut query) = from.prepare(select) else { return Ok(Copied::default()) };
    let width = query.column_count();
    let mut insert = to.prepare(insert)?;
    let Ok(mut rows) = query.query([]) else { return Ok(Copied::default()) };
    loop {
        let row = match rows.next() {
            Ok(Some(row)) => row,
            Ok(None) => return Ok(copied),
            // Locked is not damaged.
            Err(error) if matches!(error.sqlite_error_code(), Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)) => return Err(error.into()),
            Err(_) => return Ok(Copied { is_complete: false, ..copied }),
        };
        let values: Result<Vec<Value>, _> = (0..width).map(|index| row.get(index)).collect();
        let Ok(values) = values else {
            copied.is_complete = false;
            continue;
        };
        match insert.execute(params_from_iter(values)) {
            Ok(added) => copied.rows += added,
            // A row that breaks a rule of the new table is lost, the others are not. Anything else is trouble with the new file.
            Err(error) if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) => copied.is_complete = false,
            Err(error) => return Err(error.into()),
        }
    }
}
