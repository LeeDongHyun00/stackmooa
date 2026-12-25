//! What an answer means, in the reasons of the contract

use serde_json::Value;

use crate::contracts::collectors::Collector;
use crate::contracts::common::StatusReason;

const MOST_NAMES: usize = 20;
const LONGEST_NAME: usize = 64;

/// Only these bodies are ever read. All others are dropped with the connection.
pub fn wants_body(collector: &Collector, status: u16) -> bool {
    is_success(status) || depends_on_body(collector, status)
}

pub fn is_success(status: u16) -> bool {
    (200..300).contains(&status)
}

/// Another try may help.
pub fn is_passing(status: u16) -> bool {
    (500..600).contains(&status)
}

/// Only `with_token` can a 401 or an unlisted 404 say something about the token.
pub fn reason(collector: &Collector, status: u16, body: Option<&[u8]>, with_token: bool) -> StatusReason {
    if with_token && status == 401 {
        return StatusReason::TokenInvalid;
    }
    if status == 403 && !is_from_api(body) {
        // If the body could not be read, nobody knows who wrote it.
        return if body.is_some() { StatusReason::BlockedOnTheWay } else { StatusReason::FormatChanged };
    }
    let listed = || collector.on_status.as_ref().and_then(|table| table.get(&status.to_string()).copied());
    let unlisted = if with_token && status == 404 { StatusReason::MissingPermission } else { StatusReason::ProviderError };
    body.and_then(|body| from_body(collector, status, body)).or_else(listed).unwrap_or(unlisted)
}

/// Something on the way can refuse too, a firewall for example, and answers in its own words. That says nothing about the
/// token and nothing about the provider. Supabase writes `message` or `missing_permissions`, both write an object `error`.
fn is_from_api(body: Option<&[u8]>) -> bool {
    let Some(body) = body.and_then(|body| serde_json::from_slice::<Value>(body).ok()) else { return false };
    body.get("message").is_some_and(Value::is_string)
        || body.get("error").is_some_and(Value::is_object)
        || body.get("missing_permissions").is_some_and(Value::is_array)
}

/// What `onBody` of the file says about this answer. A success can hold a refusal too.
pub fn from_body(collector: &Collector, status: u16, body: &[u8]) -> Option<StatusReason> {
    let mut rules = body_rules(collector, status).peekable();
    rules.peek()?;
    let body = serde_json::from_slice::<Value>(body).ok()?;
    rules.find(|(field, _)| at(&body, field) == Some(&Value::Bool(true))).map(|(_, reason)| reason)
}

/// The body of this status could change its meaning.
pub fn depends_on_body(collector: &Collector, status: u16) -> bool {
    status == 403 || body_rules(collector, status).next().is_some()
}

fn body_rules(collector: &Collector, status: u16) -> impl Iterator<Item = (&str, StatusReason)> {
    let rules = collector.on_body.iter().flatten();
    rules.filter(move |rule| rule.status == status.to_string()).map(|rule| (rule.field.as_str(), rule.reason))
}

/// The permissions a 403 names. Supabase puts them under `error`.
pub fn missing_permissions(body: &[u8]) -> Vec<String> {
    let Ok(body) = serde_json::from_slice::<Value>(body) else { return Vec::new() };
    let names = at(&body, "error.missing_permissions").or_else(|| at(&body, "missing_permissions")).and_then(Value::as_array);
    names.into_iter().flatten().filter_map(Value::as_str).filter(|name| is_name(name)).take(MOST_NAMES).map(str::to_owned).collect()
}

/// This is text from outside. Only what looks like the name of a permission is passed on.
fn is_name(text: &str) -> bool {
    (1..=LONGEST_NAME).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b':' | b'.'))
}

fn at<'a>(body: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(body, |value, name| value.get(name))
}
