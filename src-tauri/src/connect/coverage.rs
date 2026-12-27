//! What this key lets the app watch, item by item. Which permission is missing is known here; whether something is fine never is.

use std::sync::{Arc, OnceLock};

use super::calls::collectors;
use super::check::{PROBES, try_out, values_of};
use super::services::refused;
use super::{Connections, broken};
use crate::contracts::SchemaVersion;
use crate::contracts::common::{Capability, ItemId, Message, Reading, StatusReason, TargetId, Verdict};
use crate::contracts::ingest::{CoverageTag, CoverageUpdate, IngestBatch, IngestItem, IngestSource, Provider, SourceKind};
use crate::contracts::ipc::{AppError, BlindSpot};
use crate::contracts::registry::{ItemEntry, ItemRegistry};
use crate::contracts::screen::CoverageRow;
use crate::errors;
use crate::store::{CoverageNow, Incoming, Store, StoredProject, iso};

const REGISTRY: &str = include_str!("../../../docs/stage1/registry/items.json");
/// The name these batches carry. No collector is called so.
const SOURCE: &str = "connect.permissions";

fn registry() -> Result<&'static ItemRegistry, AppError> {
    static READ: OnceLock<Option<ItemRegistry>> = OnceLock::new();
    let read = || serde_json::from_str(REGISTRY).map_err(|error| log::error!("the list of items can't be read: {error}")).ok();
    READ.get_or_init(read).as_ref().ok_or_else(errors::internal)
}

pub fn blind_spots() -> Result<Vec<BlindSpot>, AppError> {
    let spots = registry()?.blind_spots.iter();
    Ok(spots.map(|spot| BlindSpot { id: spot.id.clone(), text: Message::new(&format!("blind.{}", spot.id)), until: spot.until.clone() }).collect())
}

/// Where the answer for an item is noted: which provider has it, and the first half of the target
fn place(item: &ItemEntry) -> Result<(Provider, String), AppError> {
    let kind = serde_json::to_value(item.coverage_on).map_err(broken)?;
    let kind = kind.as_str().unwrap_or_default().trim_start_matches("group.");
    let (provider, name) = kind.split_once('.').unwrap_or((kind, kind));
    Ok((if provider == "vercel" { Provider::Vercel } else { Provider::Supabase }, name.to_owned()))
}

/// The projects that can be read at all
fn connected(store: &Store, service_id: &str) -> Result<Vec<StoredProject>, AppError> {
    if store.service()?.is_none_or(|service| service.id != service_id) {
        return Err(errors::not_found());
    }
    Ok(store.projects(service_id)?.into_iter().filter(|project| project.connection_id.is_some()).collect())
}

pub fn rows(store: &Store, service_id: &str, now_ms: i64) -> Result<Vec<CoverageRow>, AppError> {
    let projects = connected(store, service_id)?;
    let known = store.read(|snapshot| snapshot.coverage(service_id, now_ms))?;
    let mut rows = Vec::new();
    for item in &registry()?.items {
        let (provider, name) = place(item)?;
        for project in projects.iter().filter(|project| project.provider == provider) {
            let target = TargetId(format!("{name}@{}", project.alias));
            let now = known.iter().find(|row| row.item_id == item.id && row.target == target);
            rows.push(now.map_or_else(|| Ok(not_yet(item.id, target)), row)?);
        }
    }
    Ok(rows)
}

fn not_yet(item_id: ItemId, target: TargetId) -> CoverageRow {
    CoverageRow {
        item_id,
        target,
        capability: Capability::On,
        reading: Some(Reading::Unavailable),
        reason: Some(StatusReason::NotCheckedYet),
        missing_permissions: Vec::new(),
        last_success_at: None,
        verdict: Verdict::Unavailable,
        verdict_reason: Some(StatusReason::NotCheckedYet),
    }
}

/// That something was read is no verdict. Only the rules give one, and they are not asked here yet.
fn row(now: &CoverageNow) -> Result<CoverageRow, AppError> {
    let verdict = if now.capability == Capability::NotApplicable { Verdict::NotApplicable } else { Verdict::Unavailable };
    Ok(CoverageRow {
        item_id: now.item_id,
        target: now.target.clone(),
        capability: now.capability,
        reading: now.reading,
        reason: now.reason,
        missing_permissions: now.missing_permissions.clone(),
        last_success_at: now.success_ms.map(iso).transpose()?,
        verdict,
        verdict_reason: Some(now.reason.unwrap_or(StatusReason::NotCheckedYet)),
    })
}

/// What was found out about the permissions of a key. Whatever is in neither list stays as it was known before.
pub struct Found {
    pub missing: Vec<String>,
    pub given: Vec<String>,
    /// What was known of the key before it says nothing about this one.
    pub is_new_key: bool,
}

/// Notes which items can't be watched because a permission isn't there. An item that lacks nothing any more goes back to
/// "not checked yet"; only a collector can say that it was read.
pub fn note(store: &Store, service_id: &str, provider: Provider, found: &Found, now_ms: i64) -> Result<(), AppError> {
    let mut items = Vec::new();
    for row in rows(store, service_id, now_ms)? {
        let entry = registry()?.items.iter().find(|item| item.id == row.item_id);
        if entry.map(place).transpose()?.is_none_or(|(place, _)| place != provider) {
            continue;
        }
        let was_missing = row.capability == Capability::NeedsSetup && row.reason == Some(StatusReason::MissingPermission);
        let still = |name: &String| !found.is_new_key && row.missing_permissions.contains(name) && !found.given.contains(name);
        let lacks: Vec<String> = needed(row.item_id).into_iter().filter(|name| found.missing.contains(name) || still(name)).collect();
        if !lacks.is_empty() {
            items.push(update(row, Capability::NeedsSetup, None, StatusReason::MissingPermission, Some(lacks), now_ms)?);
        } else if was_missing {
            items.push(update(row, Capability::On, Some(Reading::Unavailable), StatusReason::NotCheckedYet, None, now_ms)?);
        }
    }
    if items.is_empty() {
        return Ok(());
    }
    let source = IngestSource { kind: SourceKind::Live, collector: SOURCE.to_owned() };
    let batch = IngestBatch { schema_version: SchemaVersion, source, sent_at: iso(now_ms)?, items };
    store.take_in(Incoming { service_id: service_id.to_owned(), batch, progress: None }, now_ms).map_err(broken)?;
    Ok(())
}

fn update(
    row: CoverageRow,
    capability: Capability,
    reading: Option<Reading>,
    reason: StatusReason,
    missing_permissions: Option<Vec<String>>,
    now_ms: i64,
) -> Result<IngestItem, AppError> {
    Ok(IngestItem::Coverage(CoverageUpdate {
        tag: CoverageTag,
        item_id: row.item_id,
        target: row.target,
        capability,
        reading,
        reason: Some(reason),
        missing_permissions,
        last_success_at: row.last_success_at,
        last_attempt_at: Some(iso(now_ms)?),
        stale_after: None,
    }))
}

/// The permissions of all collectors that bring something for an item. Half of an item is not the item.
fn needed(item: ItemId) -> Vec<String> {
    let mut names: Vec<String> = collectors().iter().filter(|one| one.items.contains(&item)).flat_map(|one| one.permissions.clone()).collect();
    names.sort();
    names.dedup();
    names
}

impl Connections {
    /// Asks again for the permissions these items need. Nothing is read, so nothing turns "on" by it.
    pub async fn recheck(&self, store: &Arc<Store>, service_id: &str, items: &[ItemId], now_ms: i64) -> Result<Vec<CoverageRow>, AppError> {
        let wanted: Vec<String> = items.iter().flat_map(|item| needed(*item)).collect();
        let probes: Vec<&str> = collectors()
            .iter()
            .filter(|one| PROBES.contains(&one.id.as_str()) && one.permissions.iter().any(|name| wanted.contains(name)))
            .map(|one| one.id.as_str())
            .collect();
        for project in connected(store, service_id)?.into_iter().filter(|project| project.provider == Provider::Supabase && !probes.is_empty()) {
            let connections = store.connections()?;
            let Some(connection) = connections.iter().find(|one| Some(&one.id) == project.connection_id.as_ref()) else { continue };
            let key = self.key_of(connection).await?;
            let net = self.way_out(store)?.net;
            let asked = (project.id.as_str(), values_of(&project.provider_id, project.organization.as_deref()));
            let answer = try_out(&net, &key, probes.clone(), Some(asked), self.times.permissions).await?;
            // An answer about a key that was swapped or removed meanwhile says nothing about the one that is there now.
            let _turn = self.changing.lock().await;
            if !store.connections()?.contains(connection) {
                continue;
            }
            if answer.is_refused {
                store.refuse_connection(&connection.id, now_ms)?;
                return Err(refused(StatusReason::TokenInvalid));
            }
            let found = Found { missing: answer.missing, given: answer.given, is_new_key: false };
            note(store, service_id, project.provider, &found, now_ms)?;
        }
        Ok(rows(store, service_id, now_ms)?.into_iter().filter(|row| items.contains(&row.item_id)).collect())
    }
}
