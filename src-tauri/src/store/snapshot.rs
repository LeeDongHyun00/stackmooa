//! One consistent look at everything stored. All questions of one judgement see the same moment.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::Value;

use super::convert::{from_json, from_name, iso, name_of};
use super::take_in::Progress;
use super::{Store, StoreError, locked};
use crate::contracts::common::{Capability, ItemId, Reading, StatusReason, TargetId};
use crate::contracts::ingest::{EventKind, EventTag, MonitorEvent, Scalar};

pub struct Snapshot<'a> {
    disk: &'a Connection,
    /// Set while the disk is full: the small tables as they would be, and the points the disk doesn't have.
    memory: Option<&'a Connection>,
}

/// The latest value of a fact. A `value` of None is "known to be nothing".
#[derive(Debug, Clone, PartialEq)]
pub struct FactNow {
    pub fact: String,
    pub target: TargetId,
    /// Set if it belongs to another domain than the main one. Rules only read those without.
    pub domain: Option<String>,
    pub value: Option<Scalar>,
    pub changed_ms: i64,
    pub seen_ms: i64,
}

/// Whether something can be watched and was read, seen from the moment of asking.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverageNow {
    pub item_id: ItemId,
    pub target: TargetId,
    pub capability: Capability,
    pub reading: Option<Reading>,
    pub reason: Option<StatusReason>,
    pub missing_permissions: Vec<String>,
    pub since_ms: i64,
    pub success_ms: Option<i64>,
    pub attempt_ms: Option<i64>,
    pub stale_ms: Option<i64>,
}

impl Store {
    /// Runs several questions on one state of the data. Writing goes on meanwhile: this uses a connection of its own.
    ///
    /// The questions may only ask the snapshot, never the store itself: another `read` inside would wait for this one for ever.
    pub fn read<T>(&self, questions: impl FnOnce(&Snapshot<'_>) -> Result<T, StoreError>) -> Result<T, StoreError> {
        // Always the reader first, then what is held in memory. The other way round a long reading would stop the taking in.
        let mut reader = locked(&self.reader);
        let held = locked(&self.held);
        let disk = reader.transaction()?;
        if let Some(held) = &*held {
            return questions(&Snapshot { disk: &disk, memory: Some(held.memory()) });
        }
        drop(held);
        questions(&Snapshot { disk: &disk, memory: None })
    }
}

impl Snapshot<'_> {
    /// Where points can be. Later places win.
    pub(super) fn places(&self) -> impl Iterator<Item = &Connection> {
        std::iter::once(self.disk).chain(self.memory)
    }

    pub(super) fn place(&self, index: usize) -> Result<&Connection, StoreError> {
        self.places().nth(index).ok_or_else(|| StoreError::Other("no such place".to_owned()))
    }

    /// Everything but points is complete in memory while the disk is full.
    pub(super) fn small(&self) -> &Connection {
        self.memory.unwrap_or(self.disk)
    }

    /// The latest value of the main domain. Only the latest is kept: asked for an earlier moment the answer is None, not the newer value.
    pub fn fact(&self, service: &str, fact: &str, target: &str, now: i64) -> Result<Option<FactNow>, StoreError> {
        let all = self.facts_of(service, target, now)?;
        Ok(all.into_iter().find(|one| one.fact == fact && one.domain.is_none()))
    }

    /// All facts of a place, those of other domains included.
    pub fn facts_of(&self, service: &str, target: &str, now: i64) -> Result<Vec<FactNow>, StoreError> {
        let mut query = self.small().prepare_cached(
            "SELECT fact, domain, value_json, changed_ms, seen_ms FROM fact
             WHERE service_id = ?1 AND target_id = ?2 AND seen_ms <= ?3 ORDER BY fact, domain",
        )?;
        let mut rows = query.query(params![service, target, now])?;
        let mut facts = Vec::new();
        while let Some(row) = rows.next()? {
            let domain: String = row.get(1)?;
            facts.push(FactNow {
                fact: row.get(0)?,
                target: TargetId(target.to_owned()),
                domain: Some(domain).filter(|domain| !domain.is_empty()),
                value: from_json(&row.get::<_, String>(2)?)?,
                changed_ms: row.get(3)?,
                seen_ms: row.get(4)?,
            });
        }
        Ok(facts)
    }

    /// Events of one kind at one place in the last `within` milliseconds, oldest first.
    pub fn events(&self, service: &str, kind: EventKind, target: &str, within: i64, now: i64) -> Result<Vec<MonitorEvent>, StoreError> {
        let between = self.events_between(service, now.saturating_sub(within), now)?;
        Ok(between.into_iter().filter(|event| event.kind == kind && event.target.0 == target).collect())
    }

    /// Everything that began between two moments, both included, oldest first.
    pub fn events_between(&self, service: &str, from: i64, to: i64) -> Result<Vec<MonitorEvent>, StoreError> {
        let mut query = self.small().prepare_cached(
            "SELECT id, kind, target_id, item_id, severity, confidence, message_json, at_ms, end_ms
             FROM event WHERE service_id = ?1 AND at_ms BETWEEN ?2 AND ?3 ORDER BY at_ms, id",
        )?;
        let mut rows = query.query(params![service, from, to])?;
        let mut events = Vec::new();
        while let Some(row) = rows.next()? {
            events.push(event_of(row)?);
        }
        Ok(events)
    }

    /// What can be watched and was read. What wasn't read again in time turns into "can't check" here: a collector that stopped says nothing.
    pub fn coverage(&self, service: &str, now: i64) -> Result<Vec<CoverageNow>, StoreError> {
        let mut query = self.small().prepare_cached(
            "SELECT item_id, target_id, capability, reading, reason, missing_json, since_ms, success_ms, attempt_ms, stale_ms
             FROM coverage WHERE service_id = ?1 ORDER BY item_id, target_id",
        )?;
        let mut rows = query.query([service])?;
        let mut coverage = Vec::new();
        while let Some(row) = rows.next()? {
            coverage.push(expired(coverage_of(row)?, now));
        }
        Ok(coverage)
    }

    /// The oldest of the last successes among the items the answer of the home screen needs. None if one of them never succeeded.
    ///
    /// As in the model, an item without any row of coverage is not looked at.
    pub fn last_checked_at(&self, service: &str, main_items: &[ItemId]) -> Result<Option<i64>, StoreError> {
        let rows = self.coverage(service, i64::MIN)?;
        let main = rows.iter().filter(|row| row.capability == Capability::On && main_items.contains(&row.item_id));
        let successes: Option<Vec<i64>> = main.map(|row| row.success_ms).collect();
        Ok(successes.and_then(|all| all.into_iter().min()))
    }

    /// Where a collector goes on: its next step is `on_to` of this. None if it never ran.
    pub fn progress(&self, service: &str, collector: &str, target: &str) -> Result<Option<Progress>, StoreError> {
        let mut query = self
            .small()
            .prepare_cached("SELECT next_ms, cursor_json, failures FROM collector_state WHERE service_id = ?1 AND collector_id = ?2 AND target_id = ?3")?;
        let found = query.query_row([service, collector, target], |row| Ok((row.get(0)?, row.get::<_, String>(1)?, row.get(2)?))).optional()?;
        let Some((next_ms, cursor, failures)) = found else { return Ok(None) };
        Ok(Some(Progress {
            collector_id: collector.to_owned(),
            target_id: target.to_owned(),
            next_ms,
            cursor: from_json(&cursor)?,
            follows: Value::Null,
            failures,
        }))
    }
}

fn event_of(row: &Row<'_>) -> Result<MonitorEvent, StoreError> {
    let id: String = row.get(0)?;
    let kind = from_name(row.get(1)?)?;
    Ok(MonitorEvent {
        tag: EventTag,
        source_id: source_of(&id, kind)?,
        id,
        kind,
        at: iso(row.get(7)?)?,
        end_at: row.get::<_, Option<i64>>(8)?.map(iso).transpose()?,
        target: TargetId(row.get(2)?),
        item_id: row.get::<_, Option<String>>(3)?.map(from_name).transpose()?,
        severity: from_name(row.get(4)?)?,
        confidence: from_name(row.get(5)?)?,
        message: from_json(&row.get::<_, String>(6)?)?,
    })
}

/// The table has no column for the source; the contract puts it into the id: `kind:source`, or `kind:source@time` for what can go live again.
pub(super) fn source_of(id: &str, kind: EventKind) -> Result<String, StoreError> {
    let name = name_of(&kind)?;
    let source = id.strip_prefix(&name).and_then(|rest| rest.strip_prefix(':')).unwrap_or(id);
    let goes_live = matches!(kind, EventKind::DeploymentLive | EventKind::FunctionDeployed);
    let source = if goes_live { source.rsplit_once('@').map_or(source, |(source, _)| source) } else { source };
    Ok(source.to_owned())
}

fn coverage_of(row: &Row<'_>) -> Result<CoverageNow, StoreError> {
    Ok(CoverageNow {
        item_id: from_name(row.get(0)?)?,
        target: TargetId(row.get(1)?),
        capability: from_name(row.get(2)?)?,
        reading: row.get::<_, Option<String>>(3)?.map(from_name).transpose()?,
        reason: row.get::<_, Option<String>>(4)?.map(from_name).transpose()?,
        missing_permissions: from_json(&row.get::<_, String>(5)?)?,
        since_ms: row.get(6)?,
        success_ms: row.get(7)?,
        attempt_ms: row.get(8)?,
        stale_ms: row.get(9)?,
    })
}

fn expired(row: CoverageNow, now: i64) -> CoverageNow {
    match row.stale_ms {
        Some(stale) if now > stale && row.capability == Capability::On && row.reading == Some(Reading::Ok) => {
            CoverageNow { reading: Some(Reading::Unavailable), reason: Some(StatusReason::NoNewData), since_ms: stale, ..row }
        }
        _ => row,
    }
}
