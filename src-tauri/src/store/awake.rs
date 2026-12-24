//! When the app was running. Whatever lies between two runs was not watched.

use rusqlite::{Connection, OptionalExtension, params};

use super::convert::MINUTE;
use super::snapshot::Snapshot;
use super::{Store, StoreError};

/// The app says every minute that it is there. A longer silence than this means it was switched off.
const SILENCE: i64 = 3 * MINUTE;

/// A stretch of time in which the app was switched off, in UTC milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffTime {
    pub from: i64,
    pub to: i64,
}

impl Store {
    /// To be called at the start and then every minute. This is also when a full disk is tried again.
    pub fn alive(&self, now: i64) -> Result<(), StoreError> {
        self.write_or_note(now, |connection| mark(connection, now))
    }
}

fn mark(connection: &Connection, now: i64) -> Result<(), StoreError> {
    let last: Option<(i64, i64)> = connection
        .prepare_cached("SELECT id, alive_ms FROM monitor_run ORDER BY alive_ms DESC, id DESC LIMIT 1")?
        .query_row([], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    match last {
        Some((id, alive)) if now - alive <= SILENCE => {
            connection.prepare_cached("UPDATE monitor_run SET alive_ms = max(alive_ms, ?2) WHERE id = ?1")?.execute([id, now])?
        }
        _ => connection.prepare_cached("INSERT INTO monitor_run (started_ms, alive_ms) VALUES (?1, ?1)")?.execute([now])?,
    };
    Ok(())
}

impl Snapshot<'_> {
    /// When the app was off between two moments, oldest first. Before its first start there is nothing to say.
    pub fn off_times(&self, from: i64, to: i64, now: i64) -> Result<Vec<OffTime>, StoreError> {
        let mut query = self.small().prepare_cached("SELECT started_ms, alive_ms FROM monitor_run WHERE started_ms <= ?1 ORDER BY started_ms, id")?;
        let runs = query.query_map(params![now], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<Vec<(i64, i64)>, _>>()?;
        let mut off = Vec::new();
        let mut on_until = None;
        for (started, alive) in runs.into_iter().chain([(now, now)]) {
            if let Some(until) = on_until.filter(|until| started - until > SILENCE) {
                off.push(OffTime { from: until, to: started });
            }
            // Runs can overlap after the clock was corrected.
            on_until = on_until.max(Some(alive));
        }
        let inside = off.into_iter().map(|gap| OffTime { from: gap.from.max(from), to: gap.to.min(to) });
        Ok(inside.filter(|gap| gap.from < gap.to).collect())
    }
}
