//! The public status page of the provider. What it says is about everybody, so only what names the region of the project counts.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::answer::{field, list, moment, text};
use super::items;
use super::lists::fingerprint;
use super::{Asked, Found, Unread};
use crate::contracts::common::{Confidence, ItemId, MessageParam, NodeId, Severity};
use crate::contracts::ingest::{EventKind, IngestItem};

/// What was over before that is history. The rules look back as far.
const LOOK_BACK_MS: i64 = 7 * 24 * 60 * 60 * 1000;
const WELL: [&str; 2] = ["operational", "under_maintenance"];
const TROUBLED: [&str; 3] = ["degraded_performance", "partial_outage", "major_outage"];

/// Those that are open are remembered with their beginning. As long as the page lists one without an end it is open, also if it
/// no longer names the region. One that has left the page ends with this look, or it would stay open for ever.
pub fn incidents(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let region = asked.region.ok_or(Unread::Shape("region"))?;
    let mut left = asked.memory.get("open").and_then(Value::as_object).cloned().unwrap_or_default();
    let (mut found, mut open) = (Vec::new(), Map::new());
    for row in list(asked, answer, "rows")? {
        let source = fingerprint(text(asked, row, "id")?);
        let started = moment(field(asked, row, "startedAt")).ok_or(Unread::Shape("startedAt"))?;
        let ended = field(asked, row, "endedAt").map(|end| moment(Some(end)).ok_or(Unread::Shape("endedAt"))).transpose()?;
        let was_open = left.remove(&source).is_some();
        if !was_open && !is_named(region, text(asked, row, "title")?, row) {
            continue;
        }
        let is_history = ended.is_some_and(|end| end < asked.as_of_ms - LOOK_BACK_MS);
        if ended.is_none() {
            open.insert(source.clone(), json!(started));
        }
        if was_open || !is_history {
            found.push(incident(asked, source, started, ended)?);
        }
    }
    for (source, started) in left {
        let started = started.as_i64().ok_or(Unread::Shape("memory"))?;
        found.push(incident(asked, source, started, Some(asked.as_of_ms))?);
    }
    Ok(Found { items: found, memory: json!({ "open": open }), ..Found::default() })
}

/// The parts of the page that carry the name of the region. Which service each of them is, the page doesn't say, so all of them
/// together are one incident, from the look that saw the first until the one that saw none.
pub fn components(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let region = asked.region.ok_or(Unread::Shape("region"))?;
    let mut mine = Vec::new();
    for row in list(asked, answer, "rows")? {
        if text(asked, row, "name")?.eq_ignore_ascii_case(region) {
            mine.push(text(asked, row, "status")?);
        }
    }
    let is_known = |status: &&str| WELL.contains(status) || TROUBLED.contains(status);
    if mine.is_empty() || !mine.iter().all(is_known) {
        return Err(Unread::Shape("region"));
    }
    let is_troubled = mine.iter().any(|status| TROUBLED.contains(status));
    let since = asked.memory.get("sinceMs").and_then(Value::as_i64);
    let source = |since: i64| format!("{region}@{}", since / 1000);
    let (event, since) = match (is_troubled, since) {
        (false, None) => (None, None),
        (true, since) => {
            let since = since.unwrap_or(asked.as_of_ms);
            (Some(incident(asked, source(since), since, None)?), Some(since))
        }
        (false, Some(since)) => (Some(incident(asked, source(since), since, Some(asked.as_of_ms))?), None),
    };
    Ok(Found { items: event.into_iter().collect(), memory: since.map_or(Value::Null, |since| json!({ "sinceMs": since })), ..Found::default() })
}

fn incident(asked: &Asked<'_>, source: String, started: i64, ended: Option<i64>) -> Result<IngestItem, Unread> {
    let group = items::group(asked.alias);
    let node = BTreeMap::from([("node".to_owned(), MessageParam::Node(NodeId(group.0.clone())))]);
    // The page has some that were over before they were written down.
    let started = ended.map_or(started, |end| started.min(end));
    let mut item = items::event(EventKind::ProviderIncident, source, group, started, items::message("event.provider.incident", node))?;
    if let IngestItem::Event(event) = &mut item {
        event.end_at = ended.map(items::time).transpose()?;
        event.item_id = Some(ItemId::Sb7);
        event.severity = Severity::Warning;
        // That it is about this project is read from a word.
        event.confidence = Confidence::Suspected;
    }
    Ok(item)
}

fn is_named(region: &str, title: &str, row: &Value) -> bool {
    let updates = row.get("incident_updates").and_then(Value::as_array).into_iter().flatten();
    let bodies = updates.filter_map(|update| update.get("body").and_then(Value::as_str));
    std::iter::once(title).chain(bodies).any(|text| has_word(text, region))
}

/// `us-east-1` is not in `us-east-10`.
fn has_word(text: &str, word: &str) -> bool {
    let is_part = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
    text.split(|letter| !is_part(letter)).any(|one| one.trim_matches('-').eq_ignore_ascii_case(word))
}
