//! What this key lets the app watch, item by item. Which permission is missing is known here; whether something is fine never is.

use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

use super::calls::{collectors, no_answer, not_read, silence};
use super::check::{PROBES, try_out, values_of};
use super::services::{is_in_use, refused};
use super::{Connections, broken};
use crate::contracts::SchemaVersion;
use crate::contracts::common::{Capability, ItemId, Message, Reading, StatusReason, TargetId, Verdict};
use crate::contracts::ingest::{CoverageTag, CoverageUpdate, IngestBatch, IngestItem, IngestSource, Provider, SourceKind};
use crate::contracts::ipc::{AppError, BlindSpot, ErrorCode};
use crate::contracts::registry::{ItemEntry, ItemRegistry};
use crate::contracts::screen::CoverageRow;
use crate::errors;
use crate::net::{Failure, Net};
use crate::store::{CoverageNow, Incoming, Store, StoredProject, iso};

const REGISTRY: &str = include_str!("../../../docs/stage1/registry/items.json");
/// The name these batches carry. No collector is called so.
const SOURCE: &str = "connect.permissions";
/// Every key of Vercel may ask this.
const VERCEL_PROBE: &str = "vercel.projects";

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

/// Which provider has the answer for an item, and the first half of the target it is noted at
pub fn place_of(item: ItemId) -> Option<(Provider, String)> {
    place(registry().ok()?.items.iter().find(|one| one.id == item)?).ok()
}

/// The collectors that decide whether an item was read, in the order in which they say why not
pub fn read_by(item: ItemId) -> &'static [String] {
    registry().ok().and_then(|all| all.items.iter().find(|one| one.id == item)).map_or(&[], |one| one.read_by.as_slice())
}

#[cfg(test)]
pub fn known_items() -> Vec<ItemId> {
    registry().unwrap().items.iter().map(|item| item.id).collect()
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

/// Whether the item was read before, so that a missing permission was lost and not just never given
fn is_watched(row: &CoverageRow) -> bool {
    row.capability == Capability::On && (row.last_success_at.is_some() || row.reason == Some(StatusReason::MissingPermission))
}

/// Notes which items can't be watched because a permission isn't there. An item that lacks nothing any more goes back to
/// "not checked yet"; only a collector can say that it was read. One that was lost stays so until then, for a problem is open about it.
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
            let (capability, reading) = if is_watched(&row) { (Capability::On, Some(Reading::Unavailable)) } else { (Capability::NeedsSetup, None) };
            items.push(update(row, capability, reading, StatusReason::MissingPermission, Some(lacks), now_ms)?);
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

/// What to tell whoever has just given these permissions. The records say so once it was read.
fn without(row: CoverageRow, given: &[String]) -> CoverageRow {
    let is_given = row.reason == Some(StatusReason::MissingPermission) && row.missing_permissions.iter().all(|name| given.contains(name));
    if is_given && !row.missing_permissions.is_empty() { not_yet(row.item_id, row.target) } else { row }
}

/// The permissions of all collectors that decide about an item. Half of an item is not the item.
fn needed(item: ItemId) -> Vec<String> {
    let mut names: Vec<String> = collectors().iter().filter(|one| read_by(item).contains(&one.id)).flat_map(|one| one.permissions.clone()).collect();
    names.sort();
    names.dedup();
    names
}

/// What to ask a provider about these items. Where there is no permission to ask for, whether it still takes the key.
fn probes_for(provider: Provider, items: &[ItemId], wanted: &[String]) -> Result<Vec<&'static str>, AppError> {
    let mut is_asked = false;
    for item in registry()?.items.iter().filter(|item| items.contains(&item.id)) {
        is_asked |= place(item)?.0 == provider;
    }
    if !is_asked {
        return Ok(Vec::new());
    }
    if provider == Provider::Vercel {
        return Ok(vec![VERCEL_PROBE]);
    }
    let is_wanted = |id: &&str| collectors().iter().any(|one| one.id == *id && one.permissions.iter().any(|name| wanted.contains(name)));
    let probes: Vec<&str> = PROBES.into_iter().filter(is_wanted).collect();
    Ok(if probes.is_empty() { vec![PROBES[0]] } else { probes })
}

/// Why it is not known whether anything has changed
async fn not_asked(net: &Net, heard: usize, failure: Option<Failure>) -> AppError {
    let error = match failure {
        Some(failure) => not_read(failure),
        // Somebody did answer, so there is internet.
        None if heard > 0 => no_answer(Some(StatusReason::Timeout)),
        None => silence(net).await,
    };
    if matches!(error.code, ErrorCode::NetworkDown | ErrorCode::RateLimited) {
        return error;
    }
    AppError { reason: error.reason, ..not_looked_again() }
}

pub(super) fn not_looked_again() -> AppError {
    errors::say(ErrorCode::ReadFailed, "connect.not_looked_again", true)
}

impl Connections {
    /// Asks again for the permissions these items need. Nothing is read, so nothing turns "on" by it. If nobody
    /// answered, or not about one that was missing, that is the answer: what stands at the items is from before.
    pub async fn recheck(&self, store: &Arc<Store>, service_id: &str, items: &[ItemId], now_ms: i64) -> Result<Vec<CoverageRow>, AppError> {
        let here = |all: Vec<CoverageRow>| all.into_iter().filter(|row| items.contains(&row.item_id)).collect::<Vec<_>>();
        let missing: Vec<String> = here(rows(store, service_id, now_ms)?).into_iter().flat_map(|row| row.missing_permissions).collect();
        // Whoever has just added a permission waits for the answer about that one, not for all the others.
        let wanted = if missing.is_empty() { items.iter().flat_map(|item| needed(*item)).collect() } else { missing.clone() };
        let mut unheard = None;
        let mut now_given = Vec::new();
        for project in connected(store, service_id)? {
            let probes = probes_for(project.provider, items, &wanted)?;
            if probes.is_empty() {
                continue;
            }
            let connections = store.connections()?;
            let Some(connection) = connections.iter().find(|one| Some(&one.id) == project.connection_id.as_ref()) else { continue };
            let key = self.key_of(store, connection, now_ms).await?;
            let net = self.way_out(store)?.net;
            let asked = (project.id.as_str(), values_of(&project.provider_id, project.organization.as_deref()));
            let answer = try_out(&net, &key, probes, Some(asked), self.times.permissions).await?;
            let is_open = answer.heard == 0 || answer.unknown.iter().any(|name| missing.contains(name));
            let why = if is_open && !answer.is_refused { Some(not_asked(&net, answer.heard, answer.failure).await) } else { None };
            // An answer about a key that was swapped or removed meanwhile says nothing about the one that is there now.
            let _turn = self.changing.lock().await;
            if !is_in_use(store, connection)? {
                continue;
            }
            if answer.is_refused {
                store.refuse_connection(&connection.id, now_ms)?;
                return Err(refused(StatusReason::TokenInvalid));
            }
            let found = Found { missing: answer.missing, given: answer.given, is_new_key: false };
            note(store, service_id, project.provider, &found, now_ms)?;
            now_given.extend(found.given);
            unheard = unheard.or(why);
        }
        if missing.iter().any(|name| now_given.contains(name)) {
            self.is_permission_given.store(true, Ordering::Relaxed);
        }
        if let Some(error) = unheard {
            return Err(error);
        }
        Ok(here(rows(store, service_id, now_ms)?).into_iter().map(|row| without(row, &now_given)).collect())
    }

    /// Whether "Look again" found a permission that was missing. True once, for the loop that reads.
    pub fn was_permission_given(&self) -> bool {
        self.is_permission_given.swap(false, Ordering::Relaxed)
    }
}
