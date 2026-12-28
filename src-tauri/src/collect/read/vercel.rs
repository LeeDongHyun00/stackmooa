//! What Vercel says about a project: which deployment is live, which ones failed or wait, its domains, whether it has functions

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::answer::{field, flag, list, moment, text};
use super::items::{self, Sightings};
use super::lists::fingerprint;
use super::{Asked, Found, Unread};
use crate::contracts::common::{ItemId, Label, StatusReason};
use crate::contracts::ingest::{EventKind, FactTag, FactUpdate, IngestItem, NodeKind, Scalar};

const LONGEST_NAME: usize = 100;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// As far back as the records keep events in detail
const LOOK_BACK_MS: i64 = 30 * DAY_MS;
const FAILED: &str = "ERROR";
/// Neither live nor being built: somebody or something has to let them go on.
const HELD: [&str; 2] = ["BLOCKED", "QUEUED"];
const ON_THE_WAY: [&str; 3] = ["BUILDING", "INITIALIZING", "READY"];
/// What a finished one can be besides. Only the first of them waits.
const SUBSTATES: [&str; 3] = [STAGED, "ROLLING", "PROMOTED"];
const STAGED: &str = "STAGED";
/// They take nobody's place: what waited before them still waits.
const GIVEN_UP: [&str; 3] = ["CANCELED", "DELETED", FAILED];

/// The live deployment. Another one than the last time is an event, also when an older one came back.
pub fn project(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    if text(asked, answer, "id")? != asked.provider_id {
        return Err(Unread::Shape("id"));
    }
    let name = text(asked, answer, "name")?.chars().filter(|letter| !letter.is_control()).take(LONGEST_NAME).collect();
    let label = Some(Label::Text { text: name });
    let mut found = vec![items::topology(asked, true, Sightings { label, ..Sightings::default() })?];
    let Some(live) = field(asked, answer, "liveDeployment") else {
        // It doesn't go by itself. Without it nobody would watch the one that is live, and it would be told as new later.
        if asked.memory.get("live").is_some_and(Value::is_string) {
            return Err(Unread::Shape("liveDeployment"));
        }
        // Nothing was put live yet.
        return Ok(Found { items: found, memory: json!({ "seenMs": asked.as_of_ms }), ..Found::default() });
    };
    let id = live.as_str().ok_or(Unread::Shape("liveDeployment"))?;
    let print = fingerprint(id);
    if let Some(at_ms) = live_since(asked, answer, &print) {
        found.push(deployment(EventKind::DeploymentLive, (&print, at_ms), asked, Some(at_ms), "event.deployment.live")?);
    }
    if asked.memory.get("live").and_then(Value::as_str).is_some_and(|before| before != print) {
        // What was read about the old one says nothing about this one.
        found.push(items::fact("vercel.has_functions", items::group_of(asked), None, asked.as_of_ms)?);
    }
    let plan = text(asked, answer, "plan")?;
    if !plan.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'_') {
        return Err(Unread::Shape("plan"));
    }
    found.push(items::fact("vercel.plan", items::group_of(asked), Some(Scalar::Text(plan.to_owned())), asked.as_of_ms)?);
    Ok(Found { items: found, memory: json!({ "live": print, "seenMs": asked.as_of_ms }), ids: vec![id.to_owned()], ..Found::default() })
}

/// When a deployment that was not live at the last look went live. None if it is the same, or if nobody can tell.
fn live_since(asked: &Asked<'_>, answer: &Value, print: &str) -> Option<i64> {
    let said = moment(field(asked, answer, "liveSince").filter(|since| since.is_number())).map(|at| at.min(asked.as_of_ms));
    let Some(seen_ms) = asked.memory.get("seenMs").and_then(Value::as_i64) else { return said };
    if asked.memory.get("live").and_then(Value::as_str) == Some(print) {
        return None;
    }
    // One that was live before may still carry the time of back then.
    Some(said.filter(|at| *at > seen_ms).unwrap_or(asked.as_of_ms))
}

struct Row<'a> {
    print: String,
    at_ms: i64,
    state: &'a str,
    is_staged: bool,
}

fn row<'a>(asked: &Asked<'_>, row: &'a Value) -> Result<Row<'a>, Unread> {
    // Only those were asked for. Another one means that the question was not understood, or that the word has changed.
    if text(asked, row, "target")? != "production" {
        return Err(Unread::Shape("target"));
    }
    let print = fingerprint(text(asked, row, "id")?);
    let at_ms = moment(field(asked, row, "createdAt")).ok_or(Unread::Shape("createdAt"))?.min(asked.as_of_ms);
    let state = text(asked, row, "state")?;
    if ![&HELD[..], &ON_THE_WAY, &GIVEN_UP].concat().contains(&state) {
        return Err(Unread::Shape("state"));
    }
    let substate = field(asked, row, "substate").filter(|_| state == "READY").map(|one| one.as_str().unwrap_or_default());
    if substate.is_some_and(|one| !SUBSTATES.contains(&one)) {
        return Err(Unread::Shape("substate"));
    }
    Ok(Row { print, at_ms, state, is_staged: substate == Some(STAGED) })
}

/// Failed ones, and the newest if it waits. Many can be held back at once, and one word about them is enough.
pub fn deployments(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let (rows, unread): (Vec<_>, Vec<_>) = list(asked, answer, "rows")?.iter().map(|one| row(asked, one)).partition(Result::is_ok);
    let rows: Vec<Row<'_>> = rows.into_iter().flatten().collect();
    let failed = rows.iter().filter(|one| one.state == FAILED && one.at_ms > asked.as_of_ms - LOOK_BACK_MS);
    let mut found = failed
        .map(|one| deployment(EventKind::DeploymentFailed, (&one.print, one.at_ms), asked, Some(one.at_ms), "event.deployment.failed"))
        .collect::<Result<Vec<_>, _>>()?;
    // A row that can't be read hides none that failed. But what is newest and whether it waits nobody knows then.
    if let Some(but) = unread.into_iter().find_map(Result::err) {
        return Ok(Found { items: found, but: Some(but), ..Found::default() });
    }
    // Of two at the same moment the first in the list.
    let newest = rows.iter().rev().filter(|one| !GIVEN_UP.contains(&one.state)).max_by_key(|one| one.at_ms);
    let waiting = newest.filter(|one| one.is_staged || HELD.contains(&one.state)).map(|one| (one.print.clone(), one.at_ms));
    let before = asked.memory.get("waiting").and_then(|one| Some((one.get(0)?.as_str()?.to_owned(), one.get(1)?.as_i64()?)));
    if let Some((print, at_ms)) = before.filter(|before| Some(before) != waiting.as_ref()) {
        found.push(pending(asked, &print, at_ms, Some(asked.as_of_ms))?);
    }
    if let Some((print, at_ms)) = &waiting {
        found.push(pending(asked, print, *at_ms, None)?);
    }
    Ok(Found { items: found, memory: json!({ "waiting": waiting }), ..Found::default() })
}

fn pending(asked: &Asked<'_>, print: &str, at_ms: i64, end_ms: Option<i64>) -> Result<IngestItem, Unread> {
    deployment(EventKind::DeploymentPending, (print, at_ms), asked, end_ms, "event.deployment.pending")
}

/// The fingerprint alone is the source, so that a deployment that comes back is recognised.
fn deployment(kind: EventKind, (print, at_ms): (&str, i64), asked: &Asked<'_>, end_ms: Option<i64>, words: &str) -> Result<IngestItem, Unread> {
    let source = format!("{print}@{}", at_ms.div_euclid(1000));
    let site = items::target(NodeKind::VercelSite, asked.alias);
    let mut item = items::event(kind, source, site, at_ms, items::message(words, BTreeMap::new()))?;
    if let IngestItem::Event(event) = &mut item {
        print.clone_into(&mut event.source_id);
        event.end_at = end_ms.map(items::time).transpose()?;
        event.item_id = Some(ItemId::Op1);
    }
    Ok(item)
}

/// Domains Vercel does not serve because it could not verify them. That one is well only a look from outside can tell. The names
/// are remembered for that look.
pub fn domains(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let (mut found, mut known) = (Vec::new(), Map::new());
    let before = asked.memory.get("domains").and_then(Value::as_object);
    for row in list(asked, answer, "rows")? {
        let is_for_visitors = ["redirect", "branch", "environment"].iter().all(|name| field(asked, row, name).is_none());
        let name = text(asked, row, "name")?;
        let is_verified = flag(asked, row, "verified")?;
        if !is_for_visitors {
            continue;
        }
        let was_unverified = before.and_then(|all| all.get(name)).and_then(Value::as_bool) == Some(false);
        if !is_verified || was_unverified {
            let value = (!is_verified).then(|| Scalar::Text("unverified".to_owned()));
            found.push(status(asked, name, value)?);
        }
        known.insert(name.to_owned(), json!(is_verified));
    }
    let is_whole = field(asked, answer, "next").is_none();
    // On a page of its own it may still be there.
    let unseen = before.into_iter().flatten().filter(|(name, _)| !known.contains_key(*name));
    let unseen: Vec<_> = unseen.map(|(name, was)| (name.clone(), was.clone())).collect();
    for (name, was) in unseen {
        if !is_whole {
            known.insert(name, was);
        } else if was == json!(false) {
            found.push(status(asked, &name, None)?);
        }
    }
    Ok(Found { items: found, memory: json!({ "domains": known, "isWhole": is_whole }), ..Found::default() })
}

fn status(asked: &Asked<'_>, domain: &str, value: Option<Scalar>) -> Result<IngestItem, Unread> {
    let target = items::target(NodeKind::VercelSite, asked.alias);
    let at = items::time(asked.as_of_ms)?;
    Ok(IngestItem::Fact(FactUpdate { tag: FactTag, fact: "dns.status".to_owned(), target, value, at, domain: Some(domain.to_owned()) }))
}

/// Whether the live deployment has functions. A list without any line says nothing; a site without functions has one empty line.
pub fn functions(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let lambdas = match field(asked, answer, "lambdas") {
        Some(lambdas) => lambdas.as_array().ok_or(Unread::Shape("lambdas"))?.as_slice(),
        // A deployment without them still says which one it is.
        None => text(asked, answer, "id").map(|_| &[][..])?,
    };
    let mut count = 0;
    for lambda in lambdas {
        count += list(asked, lambda, "output")?.len();
    }
    let had = asked.memory.get(HAS).and_then(Value::as_bool);
    let is_doubted = asked.memory.get(DOUBTED).is_some();
    let group = items::group_of(asked);
    let fact = |value: Option<bool>| items::fact("vercel.has_functions", group.clone(), value.map(Scalar::Bool), asked.as_of_ms);
    if lambdas.is_empty() {
        let unknown = vec![items::topology(asked, false, Sightings::default())?, fact(None)?];
        return Ok(Found { items: unknown, memory: json!({ HAS: null }), ..Found::default() });
    }
    if count == 0 && had == Some(true) && !is_doubted {
        let first = vec![items::topology(asked, true, Sightings::default())?];
        return Ok(Found { items: first, memory: json!({ HAS: true, DOUBTED: true }), is_doubtful: true, ..Found::default() });
    }
    let places = if count > 0 { vec![items::place(NodeKind::VercelFunctions, (asked.as_of_ms, asked.as_of_ms))?] } else { Vec::new() };
    let found = vec![items::topology(asked, true, Sightings { places, ..Sightings::default() })?, fact(Some(count > 0))?];
    let absent = (count == 0).then_some(StatusReason::NoFunctions);
    Ok(Found { items: found, memory: json!({ HAS: count > 0 }), absent, ..Found::default() })
}

const HAS: &str = "hasFunctions";
const DOUBTED: &str = "doubted";

/// Under this name it is remembered which deployment was looked at.
const OF: &str = "of";

/// Whether the live deployment is known to have none. What was read about another one doesn't count.
pub fn has_no_functions(memory: &Value, project: &Value) -> bool {
    let live = project.get("live").and_then(Value::as_str);
    memory.get(HAS).and_then(Value::as_bool) == Some(false) && live.is_some() && memory.get(OF).and_then(Value::as_str) == live
}

/// Notes which deployment the answer is about. The answer itself is not asked, the question knows.
pub fn about(found: Found, deployment: &str) -> Found {
    let known = found.memory.as_object().cloned().unwrap_or_default();
    let memory = known.into_iter().chain([(OF.to_owned(), json!(fingerprint(deployment)))]).collect();
    Found { memory: Value::Object(memory), ..found }
}
