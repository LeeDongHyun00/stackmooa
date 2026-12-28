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

/// A stretch in which the app was here without a break, whether that could be written or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Awake {
    since: i64,
    last: i64,
}

impl Awake {
    /// None if a new stretch begins at `now`: after a silence, and after the clock was set back by more than that.
    fn on_to(self, now: i64) -> Option<Self> {
        ((now - self.last).abs() <= SILENCE).then(|| Self { since: self.since.min(now), last: self.last.max(now) })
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
            match awake.last().and_then(|last| last.on_to(now)) {
                Some(longer) => {
                    awake.pop();
                    awake.push(longer);
                }
                None => awake.push(Awake { since: now, last: now }),
            }
            awake.clone()
        };
        let given_up = self.write_or_note(now, |connection| mark(connection, &awake))?;
        // Only the latest stretch can still grow.
        if let Some((_, written)) = awake.split_last() {
            locked(&self.awake).retain(|one| !written.contains(one));
        }
        Ok(given_up)
    }
}

/// Writes all stretches or none: half of them would be written a second time.
fn mark(connection: &Connection, awake: &[Awake]) -> Result<(), StoreError> {
    let transaction = connection.unchecked_transaction()?;
    for Awake { since, last } in awake {
        let latest: Option<(i64, i64)> = transaction
            .prepare_cached("SELECT id, alive_ms FROM monitor_run ORDER BY id DESC LIMIT 1")?
            .query_row([], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        match latest {
            Some((id, alive)) if (since - SILENCE..=last + SILENCE).contains(&alive) => {
                transaction.prepare_cached("UPDATE monitor_run SET alive_ms = max(alive_ms, ?2) WHERE id = ?1")?.execute([id, *last])?
            }
            // Also after the clock was set back: what the last run says about later never happened.
            _ => transaction.prepare_cached("INSERT INTO monitor_run (started_ms, alive_ms) VALUES (?1, ?2)")?.execute([since, last])?,
        };
    }
    Ok(transaction.commit()?)
}

impl Snapshot<'_> {
    /// Since when the app has been running without a break. A short restart is none.
    pub fn running_since(&self, now: i64) -> Result<Option<i64>, StoreError> {
        let mut query = self.small().prepare_cached("SELECT started_ms, alive_ms FROM monitor_run WHERE started_ms <= ?1 ORDER BY id DESC LIMIT 100")?;
        let stored = query.query_map(params![now], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<Vec<(i64, i64)>, _>>()?;
        let awake = self.awake.iter().rev().filter(|awake| awake.since <= now).map(|awake| (awake.since, awake.last));
        let mut runs = awake.chain(stored);
        let Some((first, _)) = runs.next() else { return Ok(None) };
        Ok(Some(
            runs.take_while({
                let mut since = first;
                move |(started, alive)| {
                    let is_joined = since - alive <= SILENCE;
                    since = since.min(*started);
                    is_joined
                }
            })
            .map(|(started, _)| started)
            .fold(first, i64::min),
        ))
    }

    /// When the app was off between two moments, oldest first. Before its first start there is nothing to say.
    pub fn off_times(&self, from: i64, to: i64, now: i64) -> Result<Vec<OffTime>, StoreError> {
        let mut query = self.small().prepare_cached("SELECT started_ms, alive_ms FROM monitor_run WHERE started_ms <= ?1 ORDER BY id DESC")?;
        let stored = query.query_map(params![now], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<Vec<(i64, i64)>, _>>()?;
        // What is only in memory counts too. It is the latest.
        let awake = self.awake.iter().rev().filter(|awake| awake.since <= now).map(|awake| (awake.since, awake.last));
        let runs = awake.chain(stored);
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
