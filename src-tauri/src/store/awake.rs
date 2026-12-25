//! When the app was running. Whatever lies between two runs was not watched.

use rusqlite::{Connection, OptionalExtension, params};

use super::convert::MINUTE;
use super::full::GivenUp;
use super::snapshot::Snapshot;
use super::{Store, StoreError, locked};

/// The app says every minute that it is there. A longer silence than this means it was switched off.
const SILENCE: i64 = 3 * MINUTE;

/// A stretch of time in which the app was switched off, in UTC milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffTime {
    pub from: i64,
    pub to: i64,
}

/// How long the app has been here without a break, as far as this store knows, whether that could be written or not.
#[derive(Debug, Clone, Copy)]
pub(super) struct Awake {
    since: i64,
    last: i64,
}

impl Awake {
    fn after(before: Option<Self>, now: i64) -> Self {
        // Also after the clock was set back by more than that: a new stretch begins.
        let goes_on = before.filter(|awake| (now - awake.last).abs() <= SILENCE);
        goes_on.map_or(Self { since: now, last: now }, |awake| Self { since: awake.since.min(now), last: awake.last.max(now) })
    }
}

impl Store {
    /// To be called at the start and then every minute. This is also when a full disk is tried again.
    ///
    /// Returns what had to be given up meanwhile, once.
    pub fn alive(&self, now: i64) -> Result<Vec<GivenUp>, StoreError> {
        // Before the writing, which can fail: the app is on all the same, and the next call that works makes up for it.
        let awake = {
            let mut awake = locked(&self.awake);
            let next = Awake::after(*awake, now);
            *awake = Some(next);
            next
        };
        self.write_or_note(now, |connection| mark(connection, awake, now))
    }
}

fn mark(connection: &Connection, awake: Awake, now: i64) -> Result<(), StoreError> {
    let last: Option<(i64, i64)> = connection
        .prepare_cached("SELECT id, alive_ms FROM monitor_run ORDER BY id DESC LIMIT 1")?
        .query_row([], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    match last {
        Some((id, alive)) if (awake.since - SILENCE..=now + SILENCE).contains(&alive) => {
            connection.prepare_cached("UPDATE monitor_run SET alive_ms = max(alive_ms, ?2) WHERE id = ?1")?.execute([id, now])?
        }
        // Also after the clock was set back: what the last run says about later never happened.
        _ => connection.prepare_cached("INSERT INTO monitor_run (started_ms, alive_ms) VALUES (?1, ?2)")?.execute([awake.since, now])?,
    };
    Ok(())
}

impl Snapshot<'_> {
    /// When the app was off between two moments, oldest first. Before its first start there is nothing to say.
    pub fn off_times(&self, from: i64, to: i64, now: i64) -> Result<Vec<OffTime>, StoreError> {
        let mut query = self.small().prepare_cached("SELECT started_ms, alive_ms FROM monitor_run WHERE started_ms <= ?1 ORDER BY id DESC")?;
        let stored = query.query_map(params![now], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<Vec<(i64, i64)>, _>>()?;
        // The latest stretch counts even where it could not be written.
        let runs = self.awake.filter(|awake| awake.since <= now).map(|awake| (awake.since, awake.last)).into_iter().chain(stored);
        // A run that began before the end of an earlier one means that the clock was set back. The later clock counts.
        let mut limit = i64::MAX;
        let mut valid = Vec::new();
        for (started, alive) in runs {
            valid.push((started.min(limit), alive));
            limit = limit.min(started);
        }
        let mut off = Vec::new();
        let mut on_until = None;
        for (started, alive) in valid.into_iter().rev().chain([(now, now)]) {
            if let Some(until) = on_until.filter(|until| started - until > SILENCE) {
                off.push(OffTime { from: until, to: started });
            }
            on_until = Some(alive);
        }
        let inside = off.into_iter().map(|gap| OffTime { from: gap.from.max(from), to: gap.to.min(to) });
        Ok(inside.filter(|gap| gap.from < gap.to).collect())
    }
}
