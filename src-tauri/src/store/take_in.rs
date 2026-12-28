//! Taking in one batch of a collector, whole or not at all.

use std::collections::HashMap;
use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension, params};

use super::condense::Condensing;
use super::convert::{DAY, MINUTE, from_json, json_of, millis, name_of};
use super::full::GivenUp;
use super::objects::write_objects;
use super::topology::write_topology;
use super::vocabulary::{is_fact, kind_of};
use super::{Store, StoreError};
use crate::contracts::common::{Capability, IsoTime, Reading};
use crate::contracts::ingest::{CoverageUpdate, FactUpdate, IngestBatch, IngestItem, MetricSeries, MonitorEvent, SourceKind, TopologyUpdate};

/// The lengths of a cell the table knows, in seconds.
const STEPS: [u32; 5] = [60, 300, 1800, 3600, 86400];
/// The clock of a provider may run ahead by this much, and ours may be set back by it.
const AHEAD: i64 = 10 * MINUTE;
/// The longest a reading may count without a new one: three times the longest pause between two regular runs, which is a day.
const LONGEST_READING: i64 = 3 * DAY;

/// One batch and where the collector goes on. Both are stored together: a cursor ahead of its data would lose the data.
#[derive(Debug, Clone, PartialEq)]
pub struct Incoming {
    pub service_id: String,
    pub batch: IngestBatch,
    pub progress: Option<Progress>,
}

/// The state of one collector for one target.
///
/// To go on, take what `Snapshot::progress` gave, or what was sent last, and use `on_to`: a cursor is only stored if it follows the stored one.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub collector_id: String,
    pub target_id: String,
    pub next_ms: i64,
    /// Up to where it has read, earlier counter values.
    pub cursor: serde_json::Value,
    /// The cursor this one follows; null at the start. If batches in between were given up it no longer fits,
    /// and the stored cursor stays so that the lost part is fetched again.
    pub follows: serde_json::Value,
    pub failures: u32,
}

impl Progress {
    /// The state after another step that ended at `cursor`.
    #[must_use]
    pub fn on_to(self, cursor: serde_json::Value, next_ms: i64, failures: u32) -> Self {
        Self { follows: self.cursor, cursor, next_ms, failures, ..self }
    }
}

/// What became of a batch that was not refused.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TakenIn {
    pub skipped: Skipped,
    /// The disk is full: the batch is only in memory for now.
    pub is_waiting: bool,
    /// Earlier batches that were thrown away because the disk stayed full, or this one if it is too large to wait. Told once, by whichever call comes next.
    pub given_up: Vec<GivenUp>,
}

/// Parts of a batch that were not stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Skipped {
    /// The progress was not stored because it doesn't follow the stored one: read `Snapshot::progress` again.
    pub progress: bool,
}

/// Why nothing of a batch was stored.
#[derive(Debug, thiserror::Error)]
pub enum TakeInError {
    #[error("demo data is never stored")]
    Demo,
    #[error("the service of the batch doesn't exist")]
    UnknownService,
    /// Says which part, never its value.
    #[error("the batch breaks the contract: {0}")]
    Invalid(&'static str),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<rusqlite::Error> for TakeInError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Store(error.into())
    }
}

impl Store {
    /// Stores a batch in one transaction. `now` is the corrected time in UTC milliseconds.
    ///
    /// While the disk is full the batch is held in memory and counts as stored for every reading.
    pub fn take_in(&self, incoming: Incoming, now: i64) -> Result<TakenIn, TakeInError> {
        if incoming.batch.source.kind == SourceKind::Demo {
            return Err(TakeInError::Demo);
        }
        check(&incoming.batch, now)?;
        self.write_or_hold(Arc::new(incoming), now)
    }
}

fn newest_of(seen: &TopologyUpdate) -> Result<i64, TakeInError> {
    let places = seen.places.iter().flat_map(|one| [&one.first_seen_at, &one.last_seen_at]);
    let calls = seen.calls.iter().flat_map(|one| [&one.first_seen_at, &one.last_seen_at]);
    places.chain(calls).try_fold(time_of(&seen.as_of)?, |newest, time| Ok(newest.max(time_of(time)?)))
}

/// Refuses what would stay wrong for a long time without anybody noticing.
fn check(batch: &IngestBatch, now: i64) -> Result<(), TakeInError> {
    for item in &batch.items {
        match item {
            // Facts go by their own time: one from the future would keep out every right one until then.
            IngestItem::Fact(fact) if time_of(&fact.at)? > now.saturating_add(AHEAD) => return Err(TakeInError::Invalid("a time in the future")),
            // Lists too, and a complete one would also call everything gone that the right ones name.
            IngestItem::Objects(list) if time_of(&list.as_of)? > now.saturating_add(AHEAD) => return Err(TakeInError::Invalid("a time in the future")),
            // The map keeps the first and the last time of everything for good, and the newest complete read decides what is gone.
            IngestItem::Topology(seen) if newest_of(seen)? > now.saturating_add(AHEAD) => return Err(TakeInError::Invalid("a time in the future")),
            // Without an end the place would look fine for ever once the collector stops.
            IngestItem::Coverage(CoverageUpdate { capability: Capability::On, reading: Some(Reading::Ok), stale_after: None, .. }) => {
                return Err(TakeInError::Invalid("a reading that never runs out"));
            }
            IngestItem::Coverage(CoverageUpdate { stale_after: Some(end), .. }) if time_of(end)? > now.saturating_add(LONGEST_READING + AHEAD) => {
                return Err(TakeInError::Invalid("a reading that runs out too late"));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Writes everything of a batch. The caller opens the transaction and commits.
pub(super) fn write(connection: &Connection, incoming: &Incoming) -> Result<Skipped, TakeInError> {
    let Incoming { service_id, batch, progress } = incoming;
    needs_service(connection, service_id)?;
    let sent = time_of(&batch.sent_at)?;
    let mut skipped = Skipped::default();
    let mut coverage = HashMap::new();
    let mut topology = Vec::new();
    for item in &batch.items {
        match item {
            // The messages of one batch are one step: a place that one of them shows and another takes away never was news.
            IngestItem::Topology(message) => topology.push(message),
            IngestItem::Objects(list) => write_objects(connection, service_id, list)?,
            IngestItem::Metric(series) => write_series(connection, service_id, series, sent)?,
            IngestItem::Fact(fact) => write_fact(connection, service_id, fact)?,
            IngestItem::Event(event) => write_event(connection, service_id, event)?,
            // Two answers for one place in one batch are one step in time: only the last one counts.
            IngestItem::Coverage(update) => {
                coverage.insert((update.item_id, &update.target), update);
            }
        }
    }
    write_topology(connection, service_id, &topology)?;
    for update in coverage.into_values() {
        write_coverage(connection, service_id, update)?;
    }
    if let Some(progress) = progress {
        skipped.progress = !write_progress(connection, service_id, progress)?;
    }
    Ok(skipped)
}

pub(super) fn needs_service(connection: &Connection, id: &str) -> Result<(), TakeInError> {
    let service = connection.prepare_cached("SELECT 1 FROM service WHERE id = ?1")?.query_row([id], |_| Ok(())).optional()?;
    service.ok_or(TakeInError::UnknownService)
}

fn time_of(time: &IsoTime) -> Result<i64, TakeInError> {
    millis(time).ok_or(TakeInError::Invalid("a time"))
}

fn optional_time(time: Option<&IsoTime>) -> Result<Option<i64>, TakeInError> {
    time.map(time_of).transpose()
}

fn write_series(connection: &Connection, service_id: &str, series: &MetricSeries, sent: i64) -> Result<(), TakeInError> {
    let kind = kind_of(&series.metric)?.ok_or(TakeInError::Invalid("the name of a metric"))?;
    if series.dims.iter().flatten().any(|(label, _)| !kind.dims.contains(label)) {
        return Err(TakeInError::Invalid("the name of a label"));
    }
    if !STEPS.contains(&series.step_sec) {
        return Err(TakeInError::Invalid("the length of a cell"));
    }
    if series.values.iter().flatten().any(|value| !value.is_finite()) {
        return Err(TakeInError::Invalid("a value"));
    }
    let start = time_of(&series.start)?;
    let step = i64::from(series.step_sec) * 1000;
    // An unknown cell gets no row. It must never look like a zero, and it doesn't erase what was read before.
    let known: Vec<(i64, f64)> = (0..).zip(&series.values).filter_map(|(index, value)| value.map(|value| (start + index * step, value))).collect();
    if known.is_empty() {
        return Ok(());
    }
    let id = series_id(connection, service_id, series)?;
    let mut insert = connection.prepare_cached(
        "INSERT INTO metric_point (series_id, step_sec, at_ms, value, known_sec) VALUES (?1, ?2, ?3, ?4, ?2)
         ON CONFLICT (series_id, step_sec, at_ms) DO UPDATE SET value = excluded.value, peak = NULL, known_sec = excluded.known_sec",
    )?;
    for (at, value) in &known {
        insert.execute(params![id, series.step_sec, at, value])?;
    }
    let shift = if kind.is_count { 0 } else { step };
    Ok(Condensing { connection, series: id, is_count: kind.is_count }.came(known.iter().map(|(at, _)| at - shift), sent)?)
}

fn series_id(connection: &Connection, service_id: &str, series: &MetricSeries) -> Result<i64, TakeInError> {
    // A BTreeMap writes its keys in order, so the same labels are always the same text.
    let dims = json_of(&series.dims.clone().unwrap_or_default())?;
    let mut upsert = connection.prepare_cached(
        "INSERT INTO metric_series (service_id, metric, target_id, dims_json, quality) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (service_id, metric, target_id, dims_json) DO UPDATE SET quality = excluded.quality RETURNING id",
    )?;
    Ok(upsert.query_row(params![service_id, series.metric, series.target.0, dims, name_of(&series.quality)?], |row| row.get(0))?)
}

/// Facts go by their own time: one that arrives late never replaces a newer one.
fn write_fact(connection: &Connection, service_id: &str, fact: &FactUpdate) -> Result<(), TakeInError> {
    if !is_fact(&fact.fact)? {
        return Err(TakeInError::Invalid("the name of a fact"));
    }
    let mut upsert = connection.prepare_cached(
        "INSERT INTO fact (service_id, fact, target_id, domain, value_json, changed_ms, seen_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
         ON CONFLICT (service_id, fact, target_id, domain) DO UPDATE SET
             changed_ms = CASE WHEN value_json = excluded.value_json THEN changed_ms ELSE excluded.changed_ms END,
             value_json = excluded.value_json, seen_ms = excluded.seen_ms
         WHERE excluded.seen_ms >= seen_ms",
    )?;
    let domain = fact.domain.as_deref().unwrap_or("");
    upsert.execute(params![service_id, fact.fact, fact.target.0, domain, json_of(&fact.value)?, time_of(&fact.at)?])?;
    Ok(())
}

pub(super) fn write_event(connection: &Connection, service_id: &str, event: &MonitorEvent) -> Result<(), TakeInError> {
    let mut upsert = connection.prepare_cached(
        "INSERT INTO event (service_id, id, kind, target_id, item_id, severity, confidence, message_json, at_ms, end_ms, source_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT (service_id, id) DO UPDATE SET kind = excluded.kind, target_id = excluded.target_id, item_id = excluded.item_id,
             severity = excluded.severity, confidence = excluded.confidence, message_json = excluded.message_json,
             at_ms = excluded.at_ms, end_ms = excluded.end_ms, source_id = excluded.source_id",
    )?;
    upsert.execute(params![
        service_id,
        event.id,
        name_of(&event.kind)?,
        event.target.0,
        event.item_id.as_ref().map(name_of).transpose()?,
        name_of(&event.severity)?,
        name_of(&event.confidence)?,
        json_of(&event.message)?,
        time_of(&event.at)?,
        optional_time(event.end_at.as_ref())?,
        event.source_id
    ])?;
    Ok(())
}

/// `since` stays while the state is the same. A place that was never tried has none.
fn write_coverage(connection: &Connection, service_id: &str, update: &CoverageUpdate) -> Result<(), TakeInError> {
    let attempt = optional_time(update.last_attempt_at.as_ref())?;
    let mut upsert = connection.prepare_cached(
        "INSERT INTO coverage (service_id, item_id, target_id, capability, reading, reason, missing_json, since_ms, success_ms, attempt_ms, stale_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT (service_id, item_id, target_id) DO UPDATE SET
             since_ms = CASE WHEN capability = excluded.capability AND reading IS excluded.reading THEN since_ms ELSE excluded.since_ms END,
             capability = excluded.capability, reading = excluded.reading, reason = excluded.reason, missing_json = excluded.missing_json,
             success_ms = excluded.success_ms, attempt_ms = excluded.attempt_ms, stale_ms = excluded.stale_ms",
    )?;
    upsert.execute(params![
        service_id,
        name_of(&update.item_id)?,
        update.target.0,
        name_of(&update.capability)?,
        update.reading.as_ref().map(name_of).transpose()?,
        update.reason.as_ref().map(name_of).transpose()?,
        json_of(update.missing_permissions.as_ref().unwrap_or(&Vec::new()))?,
        attempt,
        optional_time(update.last_success_at.as_ref())?,
        attempt,
        optional_time(update.stale_after.as_ref())?
    ])?;
    Ok(())
}

/// False if the progress doesn't follow the stored one. Storing it would lose what lies in between.
fn write_progress(connection: &Connection, service_id: &str, progress: &Progress) -> Result<bool, TakeInError> {
    let Progress { collector_id, target_id, next_ms, cursor, follows, failures } = progress;
    let mut query = connection.prepare_cached("SELECT cursor_json FROM collector_state WHERE service_id = ?1 AND collector_id = ?2 AND target_id = ?3")?;
    let stored: Option<String> = query.query_row([service_id, collector_id, target_id], |row| row.get(0)).optional()?;
    let stored = stored.unwrap_or_else(|| "null".to_owned());
    // The text of a number can change by being read and written, so the same value counts too. The same step sent twice is fine.
    let is_stored = |one: &serde_json::Value| Ok::<_, StoreError>(stored == json_of(one)? || from_json::<serde_json::Value>(&stored)? == *one);
    if !is_stored(follows)? && !is_stored(cursor)? {
        return Ok(false);
    }
    let mut upsert = connection.prepare_cached(
        "INSERT INTO collector_state (service_id, collector_id, target_id, next_ms, cursor_json, failures) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (service_id, collector_id, target_id) DO UPDATE SET
             next_ms = excluded.next_ms, cursor_json = excluded.cursor_json, failures = excluded.failures",
    )?;
    upsert.execute(params![service_id, collector_id, target_id, next_ms, cursor.to_string(), failures])?;
    Ok(true)
}
