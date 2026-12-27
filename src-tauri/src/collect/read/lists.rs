//! Answers that are lists: findings of the Advisors, Edge Functions, backups

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::answer::{field, list, moment, text};
use super::items::{self, Sightings};
use super::{Asked, Found, Unread};
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::{EventKind, IngestItem, InventoryObject, NodeKind, ObjectLevel, ObjectSet, ObjectsTag, Scalar};

const DAY_SEC: u32 = 86_400;
const HOUR_MS: f64 = 3_600_000.0;
const LONGEST_NAME: usize = 200;
/// Says that a check could not be run, so a list with it is not the whole truth.
const NOT_CHECKED: &str = "advisor_check_unavailable";

struct Lint {
    set: &'static str,
    object: InventoryObject,
    provider_key: String,
}

pub fn advisors(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let rows = list(asked, answer, "rows")?;
    let is_not_checked = |row: &&Value| field(asked, row, "lint").and_then(Value::as_str) == Some(NOT_CHECKED);
    let is_complete = !rows.iter().any(|row| is_not_checked(&row));
    let lints = rows.iter().filter(|row| !is_not_checked(row)).filter_map(|row| lint(asked, row).transpose()).collect::<Result<Vec<_>, _>>()?;
    let mut sets = Vec::new();
    for set in ["advisor.security", "advisor.health"] {
        sets.push(IngestItem::Objects(ObjectSet {
            tag: ObjectsTag,
            set: set.to_owned(),
            target: items::group(asked.alias),
            as_of: items::time(asked.as_of_ms)?,
            complete: is_complete,
            objects: apart(lints.iter().filter(|lint| lint.set == set)),
        }));
    }
    Ok(Found::of(sets))
}

/// None for advice about speed, which nobody watches here
fn lint(asked: &Asked<'_>, row: &Value) -> Result<Option<Lint>, Unread> {
    let categories: Vec<&str> = list(asked, row, "categories")?.iter().filter_map(Value::as_str).collect();
    let set = match categories.as_slice() {
        all if all.contains(&"HEALTH") => "advisor.health",
        all if all.contains(&"SECURITY") => "advisor.security",
        _ => return Ok(None),
    };
    let name = text(asked, row, "lint")?;
    if !name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_') {
        return Err(Unread::Shape("lint"));
    }
    let level = match text(asked, row, "level")? {
        "ERROR" => ObjectLevel::Error,
        "WARN" => ObjectLevel::Warn,
        "INFO" => ObjectLevel::Info,
        _ => return Err(Unread::Shape("level")),
    };
    let part = |name| field(asked, row, name).and_then(Value::as_str).filter(|text| !text.is_empty()).map(plain);
    let (schema, object) = (part("schema"), part("object"));
    let provider_key = plain(text(asked, row, "providerKey")?);
    let label = object.as_ref().map(|object| {
        let whole = schema.as_ref().map_or_else(|| object.clone(), |schema| format!("{schema}.{object}"));
        arguments(asked, row).map_or_else(|| whole.clone(), |arguments| format!("{whole}({arguments})"))
    });
    let named = [("schema", schema), ("name", object)].into_iter().filter_map(|(name, value)| Some((name.to_owned(), value?)));
    let attrs: BTreeMap<String, String> = named.collect();
    let object = InventoryObject {
        // The provider's own key changes when somebody edits the body of a function, so it only helps where there is no name.
        key: label.as_ref().map_or_else(|| provider_key.clone(), |label| format!("{name}:{label}")),
        group_key: name.to_owned(),
        level,
        label: label.map_or_else(|| text(asked, row, "title").map(plain), Ok)?,
        attrs: (!attrs.is_empty()).then_some(attrs),
    };
    Ok(Some(Lint { set, object, provider_key }))
}

fn arguments(asked: &Asked<'_>, row: &Value) -> Option<String> {
    match field(asked, row, "arguments")? {
        Value::String(text) => Some(plain(text)),
        Value::Array(all) => Some(plain(&all.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))),
        _ => None,
    }
}

/// Two findings about the same thing, such as two rules of one table, stay two.
/// The order of the answer must not matter, so each of them gets the longer name.
fn apart<'a>(lints: impl Iterator<Item = &'a Lint> + Clone) -> Vec<InventoryObject> {
    let mut shared: BTreeMap<&str, usize> = BTreeMap::new();
    for lint in lints.clone() {
        *shared.entry(&lint.object.key).or_default() += 1;
    }
    let mut taken = BTreeSet::new();
    let mut objects = Vec::new();
    for Lint { object, provider_key, .. } in lints {
        let is_shared = shared.get(object.key.as_str()).is_some_and(|count| *count > 1);
        let key = if is_shared { format!("{}:{provider_key}", object.key) } else { object.key.clone() };
        if taken.insert(key.clone()) {
            objects.push(InventoryObject { key, ..object.clone() });
        }
    }
    objects
}

fn plain(text: &str) -> String {
    text.chars().filter(|letter| !letter.is_control()).take(LONGEST_NAME).collect()
}

/// Under this name the versions are remembered, by the fingerprint of the id.
pub const SEEN: &str = "seen";

/// Which Edge Functions there are. A higher number of a version is a new deployment; the first look only learns the numbers.
pub fn functions(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let rows = answer.as_array().ok_or(Unread::Shape("list"))?;
    let before = asked.memory.get(SEEN).and_then(Value::as_object);
    let place = items::target(NodeKind::SupabaseEdgeFunctions, asked.alias);
    let (mut versions, mut events, mut ids) = (Map::new(), Vec::new(), Vec::new());
    for row in rows.iter().filter(|row| row.get("status").and_then(Value::as_str) != Some("REMOVED")) {
        let id = text(asked, row, "id")?;
        let version = field(asked, row, "version").and_then(Value::as_u64).ok_or(Unread::Shape("version"))?;
        let print = fingerprint(id);
        let is_new = before.is_some_and(|before| before.get(&print).and_then(Value::as_u64).is_none_or(|old| version > old));
        if is_new {
            let at_ms = moment(field(asked, row, "updatedAt")).ok_or(Unread::Shape("updatedAt"))?.min(asked.as_of_ms);
            let source = format!("{print}@{}", at_ms / 1000);
            events.push(items::event(EventKind::FunctionDeployed, source, place.clone(), at_ms, items::message("event.function.deployed", BTreeMap::new()))?);
        }
        versions.insert(print, json!(version));
        ids.push(id.to_owned());
    }
    let is_empty = versions.is_empty();
    let seen = if is_empty { Vec::new() } else { vec![items::place(NodeKind::SupabaseEdgeFunctions, (asked.as_of_ms, asked.as_of_ms))?] };
    let mut found = vec![
        items::topology(asked, true, Sightings { places: seen, ..Sightings::default() })?,
        items::fact("supabase.has_edge_functions", items::group(asked.alias), Some(Scalar::Bool(!is_empty)), asked.as_of_ms)?,
    ];
    found.extend(events);
    Ok(Found { items: found, memory: json!({ SEEN: versions }), ids, absent: is_empty.then_some(StatusReason::NoEdgeFunctions), ..Found::default() })
}

/// Ids of the provider are never stored in an event. The same id always gives the same text.
pub fn fingerprint(id: &str) -> String {
    Sha256::digest(id.as_bytes()).iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

pub fn backups(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let group = items::group(asked.alias);
    let mut rows = Vec::new();
    for row in list(asked, answer, "rows")? {
        rows.push((moment(field(asked, row, "time")).ok_or(Unread::Shape("time"))?, text(asked, row, "status")?));
    }
    rows.sort_unstable_by_key(|(at, _)| std::cmp::Reverse(*at));
    let has_pitr = field(asked, answer, "pitr").and_then(Value::as_bool).ok_or(Unread::Shape("pitr"))?;
    let physical = moment(field(asked, answer, "physicalLatest"));
    let mode = if has_pitr {
        "pitr"
    } else if rows.is_empty() && physical.is_none() {
        "none"
    } else {
        "daily"
    };
    // One that is still running or was put away says nothing about how the last one ended.
    let last = rows.iter().find_map(|(_, status)| match *status {
        "COMPLETED" => Some("ok"),
        "FAILED" => Some("failed"),
        _ => None,
    });
    let good = rows.iter().find(|(_, status)| *status == "COMPLETED").map(|(at, _)| *at).max(physical);
    let word = |text: &str| Scalar::Text(text.to_owned());
    let mut found = vec![
        items::fact("backup.mode", group.clone(), Some(word(mode)), asked.as_of_ms)?,
        items::fact("backup.last_status", group.clone(), last.or(physical.map(|_| "ok")).map(word), asked.as_of_ms)?,
    ];
    if let Some(good) = good {
        #[expect(clippy::cast_precision_loss, reason = "a length of time in milliseconds is far below 2^52")]
        let hours = (asked.as_of_ms - good).max(0) as f64 / HOUR_MS;
        found.extend(items::gauge("backup.age_hours", group, DAY_SEC, asked.as_of_ms, hours)?);
    }
    Ok(Found::of(found))
}
