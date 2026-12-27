//! Whether the parsers can read what the providers really send. The measuring notes keep of each answer only its names, types and
//! lengths, never a value, so the answer is built again from these with made-up values. Runs only where the folder with the notes is:
//! `STACKMOOA_SAMPLES=<folder> cargo test samples`. Nothing of it belongs in the repository.

use std::path::{Path, PathBuf};

use serde_json::{Map, json};

use super::*;

/// What a text is where a parser looks at its content. Any other text is `madeupref`, the id of the project in these tests.
const TEXTS: [(&str, &str); 6] =
    [("minute", "2026-12-01T00:00:00"), ("service", "auth"), ("caller", "browser"), ("status", "ACTIVE_HEALTHY"), ("region", "eu-west-1"), ("plan", "free")];

fn folder() -> Option<PathBuf> {
    std::env::var_os("STACKMOOA_SAMPLES").map(PathBuf::from)
}

/// An answer with the names, types and lengths of the note
fn answer(folder: &Path, file: &str) -> Value {
    let note: Value = serde_json::from_slice(&std::fs::read(folder.join(format!("{file}.json"))).unwrap()).unwrap();
    built("", &note["body"]["shape"])
}

fn built(name: &str, shape: &Value) -> Value {
    if let Some(types) = shape.as_str() {
        return match types.split('|').find(|one| *one != "null").unwrap_or("null") {
            "string" => json!(TEXTS.iter().find(|(known, _)| *known == name).map_or("madeupref", |(_, text)| *text)),
            "number" => json!(1),
            "boolean" => json!(true),
            "null" => Value::Null,
            other => panic!("{name}: {other}"),
        };
    }
    let parts = shape.as_object().unwrap();
    let object = |fields: &Map<String, Value>| Value::Object(fields.iter().map(|(name, shape)| (name.clone(), built(name, shape))).collect());
    let Some(kind) = parts.get("array_of").and_then(Value::as_str) else { return object(parts) };
    let one = parts.get("fields").and_then(Value::as_object).map_or_else(|| built(name, &json!(kind.replace("empty", "null"))), object);
    Value::Array(vec![one; usize::try_from(parts["length"].as_u64().unwrap()).unwrap()])
}

#[test]
fn what_supabase_sends_has_the_shape_the_parsers_expect() {
    let Some(folder) = folder().map(|folder| folder.join("supabase")) else { return };
    let hour = |id| Try::of(id).cells(T, 60, 60);
    let day = |id| Try::of(id).cells(T, 300, 288);
    let good = [
        (Try::of("supabase.projects"), "projects"),
        (Try::of("supabase.organization"), "org"),
        (hour("supabase.logs.edge"), "edge-1h"),
        (day("supabase.logs.edge"), "edge-24h"),
        (hour("supabase.logs.auth"), "supabase-logs-auth-1h"),
        (day("supabase.logs.auth"), "supabase-logs-auth-24h"),
        (hour("supabase.logs.db_errors"), "supabase-logs-db_errors-1h"),
        (day("supabase.logs.db_errors"), "supabase-logs-db_errors-24h"),
        (hour("supabase.logs.repeats"), "supabase-logs-repeats-1h"),
        (day("supabase.logs.repeats"), "supabase-logs-repeats-24h"),
        (hour("supabase.logs.functions"), "supabase-logs-functions-1h"),
        (day("supabase.logs.functions"), "supabase-logs-functions-24h"),
    ];
    for (question, file) in good {
        let found = question.read(&answer(&folder, file)).unwrap_or_else(|wrong| panic!("{file}: {wrong:?}"));
        assert!(!found.items.is_empty(), "{file}");
    }
}

#[test]
fn the_health_has_the_shape_the_parser_expects() {
    let Some(folder) = folder().map(|folder| folder.join("supabase")) else { return };
    let rows = answer(&folder, "health");
    let named = rows.as_array().unwrap().iter().zip(["auth", "db", "pooler", "realtime", "rest", "storage"]);
    let named: Vec<Value> =
        named.map(|(row, name)| Value::Object(row.as_object().unwrap().clone().into_iter().chain([("name".to_owned(), json!(name))]).collect())).collect();
    let found = Try::of("supabase.health").read(&json!(named)).unwrap();
    assert_eq!(values(&found, "service.healthy", "auth@r2", &[]), some(&[1.0]));
}

#[test]
fn a_failure_or_a_cut_answer_with_status_200_is_no_empty_answer() {
    let Some(folder) = folder().map(|folder| folder.join("supabase")) else { return };
    let question = Try::of("supabase.logs.edge").cells(T, 60, 60);
    for file in ["bad-sql", "no-times-again", "no-times-third", "span-default"] {
        assert_eq!(question.read(&answer(&folder, file)), Err(Unread::Error), "{file}");
    }
    for file in ["rows-3000", "rows-3000-nolimit"] {
        assert_eq!(question.read(&answer(&folder, file)), Err(Unread::Cut), "{file}");
    }
}
