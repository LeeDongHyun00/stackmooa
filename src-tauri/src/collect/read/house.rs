//! Answers with one state in them: the project, its health, its plan, its disk

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::answer::{field, flag, moment, number, text};
use super::items::{self, Sightings};
use super::{Asked, Found, Unread};
use crate::contracts::common::{Label, MessageParam};
use crate::contracts::ingest::{EventKind, IngestItem, NodeKind, Scalar};

const HEALTH_STEP_SEC: u32 = 300;
const DAY_SEC: u32 = 86_400;
const DAY_MS: f64 = 86_400_000.0;
const LONGEST_NAME: usize = 100;
/// The parts a health answer names and the place they belong to. The database is only well if its doors are too.
const PARTS: [(&str, NodeKind); 7] = [
    ("rest", NodeKind::SupabaseDataApi),
    ("auth", NodeKind::SupabaseAuth),
    ("storage", NodeKind::SupabaseStorage),
    ("realtime", NodeKind::SupabaseRealtime),
    ("db", NodeKind::SupabaseDatabase),
    ("db_postgres_user", NodeKind::SupabaseDatabase),
    ("pooler", NodeKind::SupabaseDatabase),
];

/// The list of all projects a key sees, for the name and the region of this one
pub fn projects(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let rows = answer.as_array().ok_or(Unread::Shape("list"))?;
    let mine = rows.iter().find(|row| field(asked, row, "ref").and_then(Value::as_str) == Some(asked.provider_id)).ok_or(Unread::NotListed)?;
    let name = text(asked, mine, "name")?.chars().filter(|letter| !letter.is_control()).take(LONGEST_NAME).collect();
    let seen = Sightings { label: Some(Label::Text { text: name }), region: Some(text(asked, mine, "region")?.to_owned()), ..Sightings::default() };
    let status = items::fact("supabase.project_status", items::group(asked.alias), Some(Scalar::Text(status(asked, mine)?)), asked.as_of_ms)?;
    Ok(Found::of(vec![items::topology(asked, true, seen)?, status]))
}

/// The state of the project, and an event when it is another one than the last time
pub fn project(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let status = status(asked, answer)?;
    let group = items::group(asked.alias);
    let mut found = vec![items::fact("supabase.project_status", group.clone(), Some(Scalar::Text(status.clone())), asked.as_of_ms)?];
    if asked.memory.get("status").and_then(Value::as_str).is_some_and(|before| before != status) {
        let source = format!("{}@{}", asked.alias, asked.as_of_ms / 1000);
        let words = items::message("event.project.status_changed", BTreeMap::from([("status".to_owned(), MessageParam::Term(status.clone()))]));
        found.push(items::event(EventKind::ProjectStatusChanged, source, group, asked.as_of_ms, words)?);
    }
    Ok(Found { items: found, memory: json!({ "status": status, "region": field(asked, answer, "region") }), ..Found::default() })
}

fn status(asked: &Asked<'_>, value: &Value) -> Result<String, Unread> {
    word(text(asked, value, "status")?, "status")
}

/// A fixed word of the provider, not a sentence
fn word(text: &str, part: &'static str) -> Result<String, Unread> {
    let is_word = text.len() <= 40 && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    if is_word { Ok(text.to_owned()) } else { Err(Unread::Shape(part)) }
}

pub fn health(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let rows = answer.as_array().ok_or(Unread::Shape("list"))?;
    let mut places: BTreeMap<String, (NodeKind, Option<f64>)> = BTreeMap::new();
    for row in rows {
        let name = text(asked, row, "name")?;
        let Some((_, kind)) = PARTS.iter().find(|(part, _)| *part == name) else { continue };
        let value = is_well(asked, row)?.map(|is_well| if is_well { 1.0 } else { 0.0 });
        let place = places.entry(items::target(*kind, asked.alias).0).or_insert((*kind, Some(1.0)));
        // One broken part is enough. A part that is only just starting is neither well nor broken, and then neither is the place.
        place.1 = if place.1 == Some(0.0) || value == Some(0.0) { Some(0.0) } else { place.1.and(value) };
    }
    if rows.is_empty() {
        return Err(Unread::Shape("list"));
    }
    let known = places.values().filter_map(|(kind, value)| Some((*kind, (*value)?)));
    let gauge = |(kind, value)| items::gauge("service.healthy", items::target(kind, asked.alias), HEALTH_STEP_SEC, asked.as_of_ms, value);
    Ok(Found::of(known.map(gauge).collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect()))
}

/// `healthy` is on its way out in the specification, `status` is not.
fn is_well(asked: &Asked<'_>, row: &Value) -> Result<Option<bool>, Unread> {
    match field(asked, row, "status").and_then(Value::as_str) {
        Some("ACTIVE_HEALTHY") => Ok(Some(true)),
        Some("UNHEALTHY") => Ok(Some(false)),
        Some("COMING_UP") => Ok(None),
        _ => flag(asked, row, "healthy").map(Some),
    }
}

/// Whether the sign-in service answered well. The look at the health is a request to it, and it failed if this is false.
pub fn sign_in_is_well(answer: &[u8]) -> bool {
    let rows = serde_json::from_slice::<Value>(answer).unwrap_or_default();
    let auth = rows.as_array().into_iter().flatten().find(|row| row.get("name").and_then(Value::as_str) == Some("auth"));
    let Some(auth) = auth else { return true };
    match auth.get("status").and_then(Value::as_str) {
        Some("ACTIVE_HEALTHY" | "COMING_UP") => true,
        Some("UNHEALTHY") => false,
        _ => auth.get("healthy").and_then(Value::as_bool) != Some(false),
    }
}

pub fn organization(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let plan = word(text(asked, answer, "plan")?, "plan")?;
    let fact = items::fact("supabase.plan", items::group(asked.alias), Some(Scalar::Text(plan.clone())), asked.as_of_ms)?;
    Ok(Found { items: vec![fact], memory: json!({ "plan": plan }), ..Found::default() })
}

/// How long the key still works. The provider doesn't say; it is what the person chose when connecting.
pub fn days_left(alias: &str, expires_ms: i64, now_ms: i64) -> Result<Option<IngestItem>, Unread> {
    #[expect(clippy::cast_precision_loss, reason = "a length of time in milliseconds is far below 2^52")]
    let days = (expires_ms - now_ms).max(0) as f64 / DAY_MS;
    items::gauge("token.days_left", items::group(alias), HEALTH_STEP_SEC, now_ms, days)
}

/// The provider measures once a day and says when. The same measurement read twice is one value.
pub fn disk(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let at_ms = moment(field(asked, answer, "time")).ok_or(Unread::Shape("time"))?.min(asked.as_of_ms);
    let size = number(field(asked, answer, "size")).filter(|size| *size > 0.0).ok_or(Unread::Shape("size"))?;
    let used = number(field(asked, answer, "used")).ok_or(Unread::Shape("used"))?;
    let gauge = |metric, value| items::gauge(metric, items::target(NodeKind::SupabaseDatabase, asked.alias), DAY_SEC, at_ms, value);
    Ok(Found::of([gauge("disk.used_ratio", used / size)?, gauge("disk.used_bytes", used)?].into_iter().flatten().collect()))
}

pub fn read_only(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let enabled = flag(asked, answer, "enabled")?;
    Ok(Found::of(vec![items::fact("db.read_only", items::target(NodeKind::SupabaseDatabase, asked.alias), Some(Scalar::Bool(enabled)), asked.as_of_ms)?]))
}
