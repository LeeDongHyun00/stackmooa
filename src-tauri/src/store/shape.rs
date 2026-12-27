//! Which tables a file has. The number of the version alone doesn't say it: builds before the first release wrote the same number for other tables.

use std::collections::BTreeSet;

use rusqlite::Connection;
use rusqlite_migration::Migrations;

use super::StoreError;

/// Every column with what decides whether a row fits, and the name of every index. Not the text of the definitions: another version of
/// SQLite may write it differently, and a sound file must not be put aside for that.
type Shape = BTreeSet<(String, String, String, bool, Option<String>, i64)>;

const SHAPE: &str = r#"SELECT t.name, c.name, c.type, c."notnull", c.dflt_value, c.pk FROM sqlite_schema t, pragma_table_xinfo(t.name) c
    WHERE t.type = 'table' AND t.name NOT LIKE 'sqlite\_%' ESCAPE '\'
    UNION ALL SELECT tbl_name, name, 'index', 0, NULL, 0 FROM sqlite_schema WHERE type = 'index' AND name NOT LIKE 'sqlite\_%' ESCAPE '\'"#;

fn shape(connection: &Connection) -> Result<Shape, StoreError> {
    let mut query = connection.prepare(SHAPE)?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Whether the tables are the ones that the migrations up to this version make.
pub(super) fn is_of_version(connection: &Connection, version: usize, migrations: &Migrations<'_>) -> Result<bool, StoreError> {
    let mut expected = Connection::open_in_memory()?;
    migrations.to_version(&mut expected, version)?;
    Ok(shape(connection)? == shape(&expected)?)
}
