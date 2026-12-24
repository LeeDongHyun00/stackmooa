//! schemars가 만든 것을 `scripts/stage1/lib/json-schema.ts`가 아는 키워드로만 고쳐 쓴다.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

/// schemars에서 온 이름표. 칸이 없는 것과 null을 가르는 칸(Compare.eq)에 붙인다.
const NULL_MARK: &str = "x-null";
const DROPPED: [&str; 4] = ["title", "format", "$schema", NULL_MARK];

fn is_null(schema: &Value) -> bool {
    schema.get("type").is_some_and(|kind| kind == "null")
}

/// 생략할 수 있는 칸에서는 null을 뺀다. 값이 없으면 칸을 아예 적지 않기 때문이다.
fn without_null(schema: &Value) -> Value {
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        let rest: Vec<Value> = values.iter().filter(|value| !value.is_null()).cloned().collect();
        let changed = [("enum".to_owned(), Value::Array(rest))];
        return Value::Object(schema.as_object().cloned().unwrap_or_default().into_iter().chain(changed).collect());
    }
    let Some(options) = schema.get("anyOf").and_then(Value::as_array) else { return schema.clone() };
    let rest: Vec<Value> = options.iter().filter(|option| !is_null(option)).cloned().collect();
    let mut outer = schema.as_object().cloned().unwrap_or_default();
    outer.remove("anyOf");
    match rest.as_slice() {
        [Value::Object(only)] => Value::Object(only.clone().into_iter().chain(outer).collect()),
        _ => Value::Object(outer.into_iter().chain([("anyOf".to_owned(), Value::Array(rest))]).collect()),
    }
}

fn properties(object: &Map<String, Value>, home: &str, files: &BTreeMap<String, &str>) -> Value {
    let required: Vec<&str> = object.get("required").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    let fields = object.get("properties").and_then(Value::as_object).into_iter().flatten();
    fields
        .map(|(name, raw)| {
            let field = normalize(raw, home, files);
            let keep = required.contains(&name.as_str()) || raw.get(NULL_MARK).is_some();
            (name.clone(), if keep { field } else { without_null(&field) })
        })
        .collect::<Map<_, _>>()
        .into()
}

fn list(value: &Value, home: &str, files: &BTreeMap<String, &str>) -> Value {
    value.as_array().into_iter().flatten().map(|item| normalize(item, home, files)).collect()
}

fn reference(value: &Value, home: &str, files: &BTreeMap<String, &str>) -> Value {
    let name = value.as_str().unwrap_or_default().trim_start_matches("#/$defs/");
    let file = files.get(name).unwrap_or_else(|| panic!("파일이 정해지지 않은 타입 {name}"));
    if *file == home { json!(format!("#/$defs/{name}")) } else { json!(format!("{file}.schema.json#/$defs/{name}")) }
}

/// `"type": ["string", "null"]`을 anyOf로 푼다.
fn split_types(schema: Map<String, Value>) -> Value {
    let Some(kinds) = schema.get("type").and_then(Value::as_array).cloned() else { return Value::Object(schema) };
    let (outer, inner): (Map<_, _>, Map<_, _>) = schema.into_iter().filter(|(key, _)| key != "type").partition(|(key, _)| key == "description");
    let options: Vec<Value> = kinds
        .iter()
        .map(|kind| {
            let own = if kind == "null" { Map::new() } else { inner.clone() };
            Value::Object([("type".to_owned(), kind.clone())].into_iter().chain(own).collect())
        })
        .collect();
    Value::Object(outer.into_iter().chain([("anyOf".to_owned(), Value::Array(options))]).collect())
}

pub fn normalize(schema: &Value, home: &str, files: &BTreeMap<String, &str>) -> Value {
    let Some(object) = schema.as_object() else { return schema.clone() };
    let mut out = Map::new();
    for (key, value) in object {
        match key.as_str() {
            dropped if DROPPED.contains(&dropped) => {}
            "$ref" => drop(out.insert(key.clone(), reference(value, home, files))),
            "oneOf" | "anyOf" => drop(out.insert("anyOf".to_owned(), list(value, home, files))),
            "prefixItems" => drop(out.insert(key.clone(), list(value, home, files))),
            "const" => drop(out.insert("enum".to_owned(), json!([value]))),
            "properties" => drop(out.insert(key.clone(), properties(object, home, files))),
            "items" | "additionalProperties" | "propertyNames" => drop(out.insert(key.clone(), normalize(value, home, files))),
            "description" => {
                let text = value.as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
                out.insert(key.clone(), json!(text));
            }
            _ => drop(out.insert(key.clone(), value.clone())),
        }
    }
    split_types(out)
}
