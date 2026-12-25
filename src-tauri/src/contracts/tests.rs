use std::fs;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::export::{generate, stage1_dir};
use super::{collectors, demo, registry, rules};

/// 이 환경 변수를 주면 비교하지 않고 파일을 다시 쓴다(`npm run contracts`).
const WRITE: &str = "STACKMOOA_WRITE_CONTRACTS";

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display())).replace("\r\n", "\n")
}

#[test]
fn contract_files_match_the_rust_types() {
    let dir = stage1_dir().join("contracts");
    let files = generate();
    if std::env::var_os(WRITE).is_some() {
        for file in &files {
            fs::write(dir.join(&file.path), &file.text).unwrap();
        }
        return;
    }
    let different: Vec<&str> = files.iter().filter(|file| read(&dir.join(&file.path)) != file.text).map(|file| file.path.as_str()).collect();
    assert!(different.is_empty(), "Rust 타입과 다른 계약 파일: {different:?}. npm run contracts로 다시 만든다.");
}

#[test]
fn no_contract_file_is_left_without_a_rust_type() {
    let made: Vec<String> = generate().into_iter().map(|file| file.path).collect();
    for (folder, prefix, ending) in [("contracts", "", ".ts"), ("contracts/schema", "schema/", ".json")] {
        for entry in fs::read_dir(stage1_dir().join(folder)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            assert!(!name.ends_with(ending) || made.contains(&format!("{prefix}{name}")), "Rust에 없는 계약 파일: {name}");
        }
    }
}

/// 1과 1.0을 같은 숫자로 본다.
fn plain(value: &Value) -> Value {
    match value {
        Value::Number(number) => serde_json::json!(number.as_f64()),
        Value::Array(items) => items.iter().map(plain).collect(),
        Value::Object(fields) => fields.iter().map(|(key, item)| (key.clone(), plain(item))).collect(),
        other => other.clone(),
    }
}

/// 파일을 Rust 타입으로 읽고 다시 써도 잃어버리거나 바뀌는 것이 없는지 본다.
fn round_trip<T: DeserializeOwned + Serialize>(path: &Path) {
    let text = read(path);
    let typed: T = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let before: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(plain(&serde_json::to_value(&typed).unwrap()), plain(&before), "{}", path.display());
}

fn round_trip_folder<T: DeserializeOwned + Serialize>(folder: &str) {
    let paths: Vec<_> = fs::read_dir(stage1_dir().join(folder))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    assert!(!paths.is_empty(), "{folder}에 파일이 없다");
    paths.iter().for_each(|path| round_trip::<T>(path));
}

#[test]
fn stage1_files_survive_a_round_trip_through_rust() {
    round_trip_folder::<rules::RuleFile>("rules");
    round_trip_folder::<collectors::CollectorFile>("collectors");
    round_trip_folder::<demo::DemoScenario>("demo");
    round_trip_folder::<demo::DemoScenario>("fixtures/map");
    let registry_dir = stage1_dir().join("registry");
    round_trip::<registry::Vocabulary>(&registry_dir.join("vocabulary.json"));
    round_trip::<registry::Budgets>(&registry_dir.join("budgets.json"));
    round_trip::<registry::ItemRegistry>(&registry_dir.join("items.json"));
    round_trip::<registry::PromiseRegistry>(&registry_dir.join("promises.json"));
    round_trip::<registry::RoadRegistry>(&registry_dir.join("roads.json"));
}

#[test]
fn rejects_unknown_fields_and_wrong_tags() {
    assert!(serde_json::from_str::<super::common::Message>(r#"{"key":"a.b","more":1}"#).is_err());
    assert!(serde_json::from_str::<super::common::MessageParam>(r#"{"type":"count","value":1,"more":1}"#).is_err());
    assert!(serde_json::from_str::<super::SchemaVersion>("2").is_err());
    assert!(serde_json::from_str::<rules::RuleFile>(r#"{"schemaVersion":2,"rules":[]}"#).is_err());
}

#[test]
fn keeps_null_apart_from_a_missing_comparison() {
    let compare: rules::Compare = serde_json::from_str(r#"{"value":"a","eq":null}"#).unwrap();
    assert_eq!(compare.eq, Some(None));
    assert_eq!(compare.ne, None);
}
