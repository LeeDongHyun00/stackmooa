//! Going on while the disk is full: new batches wait in memory and every reading sees them as if they were stored.
//!
//! Only a full disk makes a batch wait. Any other trouble goes to the caller as what it is, and what waits stays.
//! Writing locks `held` for moments only, never while a batch goes to the disk or the memory is built anew, so that readings go on.
//! A reading locks it to its end, so while the disk is full a long one holds up the taking in.

use std::collections::VecDeque;
use std::sync::Arc;

use rusqlite::{Connection, params};

use super::convert::{HOUR, MINUTE, millis};
use super::copy::copy_table;
use super::take_in::{Incoming, Skipped, TakeInError, TakenIn, needs_service, write};
use super::vocabulary::kind_of;
use super::{Store, StoreError, in_memory, locked};
use crate::contracts::ingest::{IngestBatch, IngestItem};

/// Older batches are given up if they still don't fit. That time then counts as not read.
const KEEP: i64 = 2 * HOUR;
/// The most values that wait. A normal collection brings about 15,000 in two hours.
pub(super) const MOST: usize = 200_000;
/// Giving up means building the memory anew, so it is done for several minutes, or for a part of the values, at once.
const GIVE_UP: i64 = 10 * MINUTE;
const GIVE_UP_PART: usize = 10;
const TRY_AGAIN: i64 = MINUTE;
/// What is read back except points: those are looked up on the disk and in memory. The services come first, the others point to them.
const FROM_DISK: [&str; 9] =
    ["service", "event", "object_set", "inventory_object", "coverage", "collector_state", "topology_group", "topology_seen", "topology_read"];
/// One row for each run and each fact. The memory knows the latest, also from batches that were given up.
const FROM_MEMORY: [&str; 8] = ["monitor_run", "fact", "rule_state", "unread_time", "finding", "finding_ack", "intent_answer", "rule_off"];
/// Those of them that go back whole. While the disk is full nobody else writes them, so the memory knows every change, also what was deleted.
const JUDGED: [&str; 6] = ["rule_state", "unread_time", "finding", "finding_ack", "intent_answer", "rule_off"];

/// What was thrown away for one service because the disk stayed full. That time counts as not read.
///
/// The collectors it came from find their earlier cursor in `progress` and fetch it again if the provider still has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GivenUp {
    pub service_id: String,
    pub batches: usize,
    /// Values of metrics, and everything else that was in the batches.
    pub values: usize,
    /// The time the lost data was about, in UTC milliseconds.
    pub from: i64,
    pub to: i64,
}

impl GivenUp {
    fn of(incoming: &Incoming, taken_at: i64) -> Self {
        let (from, to) = span_of(&incoming.batch).unwrap_or((taken_at, taken_at));
        Self { service_id: incoming.service_id.clone(), batches: 1, values: size_of(&incoming.batch), from, to }
    }

    pub(super) fn add_to(self, all: &mut Vec<Self>) {
        let Some(known) = all.iter_mut().find(|one| one.service_id == self.service_id) else { return all.push(self) };
        known.batches += self.batches;
        known.values += self.values;
        known.from = known.from.min(self.from);
        known.to = known.to.max(self.to);
    }
}

/// How much memory a batch needs, in values.
pub(super) fn size_of(batch: &IngestBatch) -> usize {
    let size = |item: &IngestItem| match item {
        IngestItem::Metric(series) => series.values.len(),
        IngestItem::Topology(map) => map.places.len() + map.calls.len(),
        IngestItem::Objects(list) => list.objects.len(),
        IngestItem::Fact(_) | IngestItem::Event(_) | IngestItem::Coverage(_) => 1,
    };
    batch.items.iter().map(|item| size(item).max(1)).sum()
}

/// From the first to the last moment the batch says something about.
fn span_of(batch: &IngestBatch) -> Option<(i64, i64)> {
    let mut times: Vec<i64> = Vec::new();
    for item in &batch.items {
        match item {
            IngestItem::Metric(series) => {
                let length = i64::try_from(series.values.len()).unwrap_or(i64::MAX).saturating_mul(i64::from(series.step_sec) * 1000);
                // A count says when its cell begins, a gauge when it ends.
                let is_gauge = kind_of(&series.metric).ok().flatten().is_some_and(|kind| !kind.is_count);
                let shift = if is_gauge { i64::from(series.step_sec) * 1000 } else { 0 };
                times.extend(millis(&series.start).into_iter().map(|start| start - shift).flat_map(|start| [start, start.saturating_add(length)]));
            }
            IngestItem::Fact(fact) => times.extend(millis(&fact.at)),
            IngestItem::Event(event) => times.extend(millis(&event.at)),
            IngestItem::Coverage(update) => times.extend(update.last_attempt_at.as_ref().and_then(millis)),
            IngestItem::Topology(_) | IngestItem::Objects(_) => times.extend(millis(&batch.sent_at)),
        }
    }
    Some((times.iter().copied().min()?, times.iter().copied().max()?))
}

#[derive(Debug, Clone)]
struct Batch {
    taken_at: i64,
    incoming: Arc<Incoming>,
}

#[derive(Debug)]
pub(super) struct Held {
    /// The small tables as they would be, and the points that wait.
    memory: Connection,
    queue: VecDeque<Batch>,
    since: i64,
    /// When the disk was last found full. None if the last try met another trouble: then every call tries, and is told.
    tried: Option<i64>,
}

impl Held {
    pub(super) fn memory(&self) -> &Connection {
        &self.memory
    }

    fn values(&self) -> usize {
        self.queue.iter().map(|batch| size_of(&batch.incoming.batch)).sum()
    }

    /// After the clock was set back the last try lies in the future.
    fn is_due(&self, now: i64) -> bool {
        self.tried.is_none_or(|tried| !(0..TRY_AGAIN).contains(&(now - tried)))
    }

    /// How many of the oldest batches have to go: those that waited too long, and as many as it takes for `more` values to fit.
    fn too_many(&mut self, now: i64, more: usize) -> usize {
        // After the clock was set back the two hours count from now.
        for batch in &mut self.queue {
            batch.taken_at = batch.taken_at.min(now);
        }
        let is_late = self.queue.front().is_some_and(|batch| now - batch.taken_at > KEEP);
        let late = if is_late { self.queue.iter().take_while(|batch| now - batch.taken_at > KEEP - GIVE_UP).count() } else { 0 };
        // Nothing goes for a batch that could never wait.
        let mut values = self.values() + if more > MOST { 0 } else { more };
        if values <= MOST {
            return late;
        }
        let mut count = 0;
        for batch in &self.queue {
            if values <= MOST - MOST / GIVE_UP_PART {
                break;
            }
            values -= size_of(&batch.incoming.batch);
            count += 1;
        }
        late.max(count)
    }
}

/// Every row, or the reason why not.
fn copy_all(from: &Connection, to: &Connection, tables: &[&str]) -> Result<(), StoreError> {
    tables.iter().try_for_each(|table| copy_table(from, to, table)?.trouble.map_or(Ok(()), Err))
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

    /// The batches that wait, oldest first.
    pub(super) fn waiting(&self) -> Vec<Arc<Incoming>> {
        locked(&self.held).iter().flat_map(|held| &held.queue).map(|batch| Arc::clone(&batch.incoming)).collect()
    }

    pub(super) fn write_or_hold(&self, incoming: Arc<Incoming>, now: i64) -> Result<TakenIn, TakeInError> {
        let _turn = locked(&self.writing);
        let size = size_of(&incoming.batch);
        self.try_again(now, size)?;
        if self.waiting_since().is_none() {
            match self.write_to_disk(&incoming) {
                Err(TakeInError::Store(StoreError::Full)) if size > MOST => return Ok(self.give_up_new(&incoming, now)),
                Err(TakeInError::Store(StoreError::Full)) => self.start_holding(now)?,
                result => return result.map(|skipped| TakenIn { skipped, is_waiting: false, given_up: self.told() }),
            }
        }
        if size > MOST {
            self.with(|disk| Ok(needs_service(disk, &incoming.service_id)))??;
            return Ok(self.give_up_new(&incoming, now));
        }
        let skipped = self.in_held(|held| {
            // A service that was added since then is known to the disk only.
            self.with(|disk| copy_all(disk, &held.memory, &["service"]))?;
            let skipped = write_whole(&mut held.memory, &incoming)?;
            held.queue.push_back(Batch { taken_at: now, incoming });
            Ok::<_, TakeInError>(skipped)
        })?;
        Ok(TakenIn { skipped, is_waiting: true, given_up: self.told() })
    }

    /// A batch that is too large to wait. Its cursor isn't stored either, so its collector can fetch it again.
    fn give_up_new(&self, incoming: &Incoming, now: i64) -> TakenIn {
        log::warn!("the disk is full: a batch that is too large to wait was given up");
        GivenUp::of(incoming, now).add_to(&mut locked(&self.given_up));
        TakenIn { skipped: Skipped { progress: incoming.progress.is_some() }, is_waiting: false, given_up: self.told() }
    }

    /// For small notes of the store itself: they go to memory too while the disk is full.
    pub(super) fn write_or_note(&self, now: i64, note: impl Fn(&Connection) -> Result<(), StoreError>) -> Result<Vec<GivenUp>, StoreError> {
        let _turn = locked(&self.writing);
        self.try_again(now, 0)?;
        if self.waiting_since().is_none() {
            match self.with(|connection| note(connection)) {
                Err(StoreError::Full) => self.start_holding(now)?,
                result => return result.map(|()| self.told()),
            }
        }
        self.in_held(|held| note(&held.memory))?;
        Ok(self.told())
    }

    /// What was given up and nobody was told yet. A call that fails leaves it for the next one.
    fn told(&self) -> Vec<GivenUp> {
        std::mem::take(&mut *locked(&self.given_up))
    }

    fn start_holding(&self, now: i64) -> Result<(), StoreError> {
        let memory = in_memory()?;
        self.with(|disk| copy_all(disk, &memory, &FROM_DISK).and_then(|()| copy_all(disk, &memory, &FROM_MEMORY)))?;
        log::warn!("the disk is full: new data waits in memory");
        *locked(&self.held) = Some(Held { memory, queue: VecDeque::new(), since: now, tried: Some(now) });
        Ok(())
    }

    fn in_held<T, E: From<StoreError>>(&self, work: impl FnOnce(&mut Held) -> Result<T, E>) -> Result<T, E> {
        match &mut *locked(&self.held) {
            Some(held) => work(held),
            None => Err(StoreError::Other("nothing waits in memory".to_owned()).into()),
        }
    }

    fn write_to_disk(&self, incoming: &Incoming) -> Result<Skipped, TakeInError> {
        let written = self.with(|connection| match write_whole(connection, incoming) {
            // Only errors of the disk go through `with`: it knows how to tell a full one.
            Err(TakeInError::Store(error)) => Err(error),
            other => Ok(other),
        });
        written?
    }

    /// Tries to write what waits, once a minute or if `more` values would be too many. Only what still doesn't fit then can be given up.
    fn try_again(&self, now: i64, more: usize) -> Result<(), StoreError> {
        let is_due = locked(&self.held).as_ref().is_some_and(|held| held.is_due(now) || held.values() + more > MOST);
        if !is_due {
            return Ok(());
        }
        let written = self.write_waiting();
        if let Some(held) = &mut *locked(&self.held) {
            held.tried = written.is_ok().then_some(now);
        }
        if written? { Ok(()) } else { self.give_up(now, more) }
    }

    /// Writes what waits, in order, one batch at a time. False if the disk is still full.
    fn write_waiting(&self) -> Result<bool, StoreError> {
        while let Some(next) = self.waiting_first() {
            match self.write_to_disk(&next) {
                Err(TakeInError::Store(StoreError::Full)) => return Ok(false),
                Err(TakeInError::Store(error)) => return Err(error),
                // It was fine when it came, so its service was removed meanwhile.
                Err(_) | Ok(_) => {}
            }
            self.in_held(|held| Ok::<_, StoreError>(held.queue.pop_front()))?;
        }
        let latest = self.in_held(|held| Latest::of(&held.memory))?;
        // Small tables, so what waits may stay locked meanwhile.
        match self.in_held(|held| self.with(|disk| latest.write(disk, &held.memory))) {
            Err(StoreError::Full) => return Ok(false),
            result => result?,
        }
        log::info!("the disk has room again: everything that waited is stored");
        *locked(&self.held) = None;
        Ok(true)
    }

    fn waiting_first(&self) -> Option<Arc<Incoming>> {
        locked(&self.held).as_ref()?.queue.front().map(|batch| Arc::clone(&batch.incoming))
    }

    /// Throws the oldest batches away if they waited too long or `more` values don't fit any more.
    fn give_up(&self, now: i64, more: usize) -> Result<(), StoreError> {
        let count = self.in_held(|held| Ok::<_, StoreError>(held.too_many(now, more)))?;
        if count == 0 {
            return Ok(());
        }
        // The first of them didn't fit, but smaller ones behind it can.
        let mut lost: Vec<GivenUp> = Vec::new();
        for (incoming, taken_at) in self.oldest(count) {
            match self.write_to_disk(&incoming) {
                Err(TakeInError::Store(StoreError::Full)) => GivenUp::of(&incoming, taken_at).add_to(&mut lost),
                Err(TakeInError::Store(error)) => return Err(error),
                // Either it is stored now, or its service was removed meanwhile.
                Err(_) | Ok(_) => {}
            }
        }
        let mut memory = in_memory()?;
        self.with(|disk| copy_all(disk, &memory, &FROM_DISK))?;
        self.in_held(|held| copy_all(&held.memory, &memory, &FROM_MEMORY))?;
        for incoming in self.waiting().iter().skip(count) {
            // Any other error means that the service was removed meanwhile.
            if let Err(TakeInError::Store(error)) = write_whole(&mut memory, incoming) {
                return Err(error);
            }
        }
        self.in_held(|held| {
            held.memory = memory;
            held.queue.drain(..count);
            Ok::<_, StoreError>(())
        })?;
        log::warn!("the disk is still full: {} batches were given up", lost.iter().map(|one| one.batches).sum::<usize>());
        let mut given_up = locked(&self.given_up);
        lost.into_iter().for_each(|one| one.add_to(&mut given_up));
        Ok(())
    }

    fn oldest(&self, count: usize) -> Vec<(Arc<Incoming>, i64)> {
        let held = locked(&self.held);
        held.iter().flat_map(|held| &held.queue).take(count).map(|batch| (Arc::clone(&batch.incoming), batch.taken_at)).collect()
    }
}

/// The rows of `FROM_MEMORY`. They can be newer than everything that was written.
struct Latest {
    runs: Vec<[i64; 3]>,
    facts: Vec<([String; 5], [i64; 2])>,
}

impl Latest {
    fn of(memory: &Connection) -> Result<Self, StoreError> {
        let mut query = memory.prepare("SELECT id, started_ms, alive_ms FROM monitor_run")?;
        let runs = query.query_map([], |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?]))?.collect::<Result<_, _>>()?;
        let mut query = memory.prepare("SELECT service_id, fact, target_id, domain, value_json, changed_ms, seen_ms FROM fact")?;
        let facts = query
            .query_map([], |row| Ok(([row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?], [row.get(5)?, row.get(6)?])))?
            .collect::<Result<_, _>>()?;
        Ok(Self { runs, facts })
    }

    fn write(&self, disk: &mut Connection, memory: &Connection) -> Result<(), StoreError> {
        let transaction = disk.transaction()?;
        for run in &self.runs {
            // Nothing else wrote runs meanwhile, so the numbers of the rows are the same in both.
            transaction
                .prepare_cached(
                    "INSERT INTO monitor_run (id, started_ms, alive_ms) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET alive_ms = excluded.alive_ms",
                )?
                .execute(*run)?;
        }
        for ([service, fact, target, domain, value], [changed, seen]) in &self.facts {
            transaction
                .prepare_cached(
                    "INSERT INTO fact (service_id, fact, target_id, domain, value_json, changed_ms, seen_ms)
                     SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7 WHERE EXISTS (SELECT 1 FROM service WHERE id = ?1)
                     ON CONFLICT (service_id, fact, target_id, domain) DO UPDATE SET
                         value_json = excluded.value_json, changed_ms = excluded.changed_ms, seen_ms = excluded.seen_ms
                     WHERE excluded.seen_ms >= seen_ms",
                )?
                .execute(params![service, fact, target, domain, value, changed, seen])?;
        }
        for table in JUDGED {
            transaction.execute(&format!("DELETE FROM {table}"), [])?;
            // A row that doesn't fit belongs to a service that was removed meanwhile.
            copy_table(memory, &transaction, table)?;
        }
        Ok(transaction.commit()?)
    }
}
