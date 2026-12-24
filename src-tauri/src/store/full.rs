//! Going on while the disk is full: new batches wait in memory and every reading sees them as if they were stored.

use std::collections::VecDeque;

use rusqlite::Connection;

use super::convert::{HOUR, MINUTE};
use super::copy::copy_table;
use super::take_in::{Incoming, Skipped, TakeInError, TakenIn, write};
use super::{Store, StoreError, in_memory, locked};

/// Older batches are given up. That time then counts as not read.
const KEEP: i64 = 2 * HOUR;
/// Giving up means building the memory anew, so it is done for several minutes at once.
const GIVE_UP: i64 = 10 * MINUTE;
const TRY_AGAIN: i64 = MINUTE;
/// Everything that is read back, except points: those are looked up on the disk and in memory.
const SMALL_TABLES: [&str; 8] = ["service", "fact", "event", "object_set", "inventory_object", "coverage", "collector_state", "monitor_run"];

#[derive(Debug)]
pub(super) struct Held {
    /// The small tables as they would be, and the points that wait.
    memory: Connection,
    queue: VecDeque<(i64, Incoming)>,
    since: i64,
    tried: i64,
}

impl Held {
    fn new(disk: &Connection, now: i64) -> Result<Self, StoreError> {
        Ok(Self { memory: copy_of(disk, disk)?, queue: VecDeque::new(), since: now, tried: now })
    }

    pub(super) fn memory(&self) -> &Connection {
        &self.memory
    }

    fn add(&mut self, incoming: Incoming, now: i64) -> Result<Skipped, TakeInError> {
        let skipped = write_whole(&mut self.memory, &incoming)?;
        self.queue.push_back((now, incoming));
        Ok(skipped)
    }

    /// A service that was added since then is known to the disk only.
    fn catch_up(&mut self, disk: &Connection, now: i64) -> Result<(), StoreError> {
        copy_table(disk, &self.memory, "service")?;
        self.give_up_old(disk, now)
    }

    fn give_up_old(&mut self, disk: &Connection, now: i64) -> Result<(), StoreError> {
        // After the clock was set back the two hours count from now.
        for (at, _) in &mut self.queue {
            *at = now.min(*at);
        }
        if self.queue.front().is_none_or(|(at, _)| now - at <= KEEP) {
            return Ok(());
        }
        let count = self.queue.iter().take_while(|(at, _)| now - at > KEEP - GIVE_UP).count();
        // The app was on all the same, so its runs come from the old memory.
        let mut memory = copy_of(disk, &self.memory)?;
        for (_, incoming) in self.queue.iter().skip(count) {
            // Any other error means that the service was removed meanwhile.
            if let Err(TakeInError::Store(error)) = write_whole(&mut memory, incoming) {
                return Err(error);
            }
        }
        self.memory = memory;
        self.queue.drain(..count);
        log::warn!("the disk is full: {count} batches older than two hours were given up");
        Ok(())
    }
}

fn copy_of(disk: &Connection, runs: &Connection) -> Result<Connection, StoreError> {
    let memory = in_memory()?;
    for table in SMALL_TABLES {
        let from = if table == "monitor_run" { runs } else { disk };
        if !copy_table(from, &memory, table)?.is_complete {
            return Err(StoreError::Other(format!("the table {table} can't be read")));
        }
    }
    Ok(memory)
}

/// All of a batch or nothing.
fn write_whole(connection: &mut Connection, incoming: &Incoming) -> Result<Skipped, TakeInError> {
    let transaction = connection.transaction()?;
    let skipped = write(&transaction, incoming)?;
    transaction.commit()?;
    Ok(skipped)
}

impl Store {
    /// Since when batches wait for room on the disk. None if everything is stored.
    pub fn waiting_since(&self) -> Option<i64> {
        locked(&self.held).as_ref().map(|held| held.since)
    }

    pub(super) fn write_or_hold(&self, incoming: Incoming, now: i64) -> Result<TakenIn, TakeInError> {
        let _turn = locked(&self.writing);
        self.try_again(now);
        if locked(&self.held).is_none() {
            match self.write_to_disk(&incoming) {
                Err(TakeInError::Store(StoreError::Full)) => {}
                result => return result.map(|skipped| TakenIn { skipped, is_waiting: false }),
            }
        }
        let skipped = self.hold(now, |held| held.add(incoming, now))?;
        Ok(TakenIn { skipped, is_waiting: true })
    }

    /// For small notes of the store itself: they go to memory too while the disk is full.
    pub(super) fn write_or_note(&self, now: i64, note: impl Fn(&Connection) -> Result<(), StoreError>) -> Result<(), StoreError> {
        let _turn = locked(&self.writing);
        self.try_again(now);
        if locked(&self.held).is_none() {
            match self.with(|connection| note(connection)) {
                Err(StoreError::Full) => {}
                result => return result,
            }
        }
        self.hold(now, |held| note(&held.memory))
    }

    fn hold<T, E: From<StoreError>>(&self, now: i64, work: impl FnOnce(&mut Held) -> Result<T, E>) -> Result<T, E> {
        let mut held = locked(&self.held);
        let mut waiting = match held.take() {
            Some(waiting) => waiting,
            None => {
                log::warn!("the disk is full: new data waits in memory");
                self.with(|disk| Held::new(disk, now))?
            }
        };
        let result = self.with(|disk| waiting.catch_up(disk, now)).map_err(E::from).and_then(|()| work(&mut waiting));
        *held = Some(waiting);
        result
    }

    fn write_to_disk(&self, incoming: &Incoming) -> Result<Skipped, TakeInError> {
        let written = self.with(|connection| match write_whole(connection, incoming) {
            // Only errors of the disk go through `with`: it knows how to tell a full one.
            Err(TakeInError::Store(error)) => Err(error),
            other => Ok(other),
        });
        written?
    }

    /// Writes what waits, in order, one batch at a time so that readings get their turn in between.
    ///
    /// Trouble with what waits is no trouble of the batch that comes now: that one can still wait too.
    fn try_again(&self, now: i64) {
        match &mut *locked(&self.held) {
            // After the clock was set back the last try lies in the future.
            Some(held) if !(0..TRY_AGAIN).contains(&(now - held.tried)) => held.tried = now,
            _ => return,
        }
        loop {
            match self.write_next(now) {
                Ok(true) => {}
                Ok(false) => return,
                Err(error) => return log::warn!("what waits in memory can't be stored yet: {error}"),
            }
        }
    }

    /// Whether there is more to write.
    fn write_next(&self, now: i64) -> Result<bool, StoreError> {
        let mut slot = locked(&self.held);
        let Some(held) = &mut *slot else { return Ok(false) };
        self.with(|disk| held.give_up_old(disk, now))?;
        let Some((_, incoming)) = held.queue.front() else {
            match self.with(|disk| write_runs(disk, &held.memory)) {
                Err(StoreError::Full) => return Ok(false),
                result => result?,
            }
            log::info!("the disk has room again: everything that waited is stored");
            *slot = None;
            return Ok(false);
        };
        match self.write_to_disk(incoming) {
            Err(TakeInError::Store(StoreError::Full)) => return Ok(false),
            Err(TakeInError::Store(error)) => return Err(error),
            // It was fine when it came, so its service was removed meanwhile.
            Err(_) | Ok(_) => {}
        }
        held.queue.pop_front();
        Ok(true)
    }
}

/// Nothing else wrote runs meanwhile, so the numbers of the rows are the same in both.
fn write_runs(disk: &mut Connection, memory: &Connection) -> Result<(), StoreError> {
    let mut query = memory.prepare("SELECT id, started_ms, alive_ms FROM monitor_run")?;
    let runs = query.query_map([], |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?]))?.collect::<Result<Vec<[i64; 3]>, _>>()?;
    let transaction = disk.transaction()?;
    for run in runs {
        transaction.execute(
            "INSERT INTO monitor_run (id, started_ms, alive_ms) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET alive_ms = excluded.alive_ms",
            run,
        )?;
    }
    Ok(transaction.commit()?)
}
