use serde_json::json;

use super::*;
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::ObjectLevel;

const GROUP: &str = "supabase@r2";

fn lint(name: &str, category: &str, key: &str, metadata: &Value) -> Value {
    json!({"name": name, "title": "A title", "level": "ERROR", "facing": "EXTERNAL", "categories": [category], "detail": "d", "remediation": "r", "cache_key": key, "metadata": metadata})
}

fn function(id: &str, version: u32) -> Value {
    json!({"id": id, "slug": "pay", "name": "pay", "status": "ACTIVE", "version": version, "created_at": T, "updated_at": T + MIN})
}

fn backup(day: i64, status: &str) -> Value {
    json!({"id": day, "is_physical_backup": true, "status": status, "inserted_at": items::time(T - day * DAY).unwrap().0})
}

pub fn one_of_each() -> Vec<(&'static str, Found)> {
    let one = |id, body: Value| (id, Try::of(id).memory(json!({"seen": {}})).read(&body).unwrap());
    vec![
        one("supabase.advisors", json!({"lints": [lint("rls_disabled_in_public", "SECURITY", "k", &json!(null))]})),
        one("supabase.functions", json!([function("a", 1)])),
        one("supabase.backups", json!({"pitr_enabled": false, "backups": [backup(1, "COMPLETED")]})),
    ]
}

#[test]
fn a_finding_is_known_by_what_it_is_about() {
    let table = json!({"schema": "public", "name": "orders", "type": "table"});
    let rows = json!({"lints": [
        lint("rls_disabled_in_public", "SECURITY", "k1", &table),
        lint("function_search_path_mutable", "SECURITY", "changes_with_the_body", &json!({"schema": "public", "name": "total", "arguments": "a integer"})),
        lint("permissive_policy", "SECURITY", "k2", &table),
        lint("permissive_policy", "SECURITY", "k3", &table),
        lint("leaked_password_protection", "SECURITY", "auth_leaked", &json!(null)),
        lint("unused_index", "PERFORMANCE", "k4", &table),
        lint("disk_nearly_full", "HEALTH", "k5", &json!({"type": "compliance"})),
    ]});
    let found = Try::of("supabase.advisors").read(&rows).unwrap();
    let security = set(&found, "advisor.security");
    let keys: Vec<_> = security.objects.iter().map(|one| one.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "rls_disabled_in_public:public.orders:k1",
            "function_search_path_mutable:public.total(a integer)",
            "permissive_policy:public.orders:k2",
            "permissive_policy:public.orders:k3",
            "auth_leaked"
        ]
    );
    assert_eq!((security.objects[0].label.as_str(), security.objects[0].level), ("public.orders", ObjectLevel::Error));
    assert_eq!(security.objects[4].label, "A title");
    assert_eq!(set(&found, "advisor.health").objects.len(), 1);
    assert!(security.complete);
}

#[test]
fn a_finding_keeps_its_key_when_another_one_about_the_same_thing_goes() {
    let table = json!({"schema": "public", "name": "orders", "type": "table"});
    let function = json!({"schema": "public", "name": "total", "type": "function"});
    let keys = |rows: Vec<Value>| -> Vec<String> {
        let found = Try::of("supabase.advisors").read(&json!({"lints": rows})).unwrap();
        set(&found, "advisor.security").objects.iter().map(|one| one.key.clone()).collect()
    };
    let rule = |key| lint("permissive_policy", "SECURITY", key, &table);
    assert_eq!(keys(vec![rule("k3"), rule("k2")])[1..], keys(vec![rule("k2")]));
    let body = |key| lint("function_search_path_mutable", "SECURITY", key, &function);
    assert_eq!(keys(vec![body("md5_a"), body("md5_b")]), keys(vec![body("md5_c")]), "an edited body, and a second one of the same name");
}

#[test]
fn a_check_the_provider_could_not_run_leaves_the_list_open() {
    let found = Try::of("supabase.advisors").read(&json!({"lints": [lint("advisor_check_unavailable", "SECURITY", "k", &json!(null))]})).unwrap();
    assert!(!set(&found, "advisor.security").complete && set(&found, "advisor.security").objects.is_empty());
    let none = Try::of("supabase.advisors").read(&json!({"lints": []})).unwrap();
    assert!(set(&none, "advisor.security").complete && set(&none, "advisor.health").complete);
}

#[test]
fn a_higher_version_is_a_new_deployment() {
    let ask = |memory: Value, rows: Value| Try::of("supabase.functions").memory(memory).read(&rows).unwrap();
    let first = ask(Value::Null, json!([function("secret-id", 3)]));
    assert!(events(&first).is_empty(), "the first look only learns what is there");
    assert!(events(&ask(first.memory.clone(), json!([function("secret-id", 3)]))).is_empty());
    let next = ask(first.memory.clone(), json!([function("secret-id", 4), function("new", 1)]));
    let told = events(&next);
    assert_eq!((told.len(), told[0].kind, millis(&told[0].at)), (2, EventKind::FunctionDeployed, Some(T + MIN)));
    assert!(!serde_json::to_string(&next.items).unwrap().contains("secret-id"));
    assert_eq!(next.functions, ["secret-id", "new"]);
    assert!(!next.memory.to_string().contains("secret-id"), "an id of the provider is never stored");
    assert!(!has_no_functions(&next.memory) && !has_no_functions(&Value::Null));
}

#[test]
fn a_project_without_functions_has_nothing_to_watch() {
    let gone = json!([{"id": "a", "slug": "a", "status": "REMOVED", "version": 1, "updated_at": T}]);
    for rows in [json!([]), gone] {
        let found = Try::of("supabase.functions").read(&rows).unwrap();
        assert_eq!(found.absent, Some(StatusReason::NoEdgeFunctions));
        assert_eq!(fact(&found, "supabase.has_edge_functions").value, Some(Scalar::Bool(false)));
        assert!(has_no_functions(&found.memory));
        assert!(places(&found).is_empty() && map_of(&found).complete);
    }
}

#[test]
fn the_age_of_a_backup_is_that_of_the_last_good_one() {
    let ask = |body: Value| Try::of("supabase.backups").at(T).read(&body).unwrap();
    let failed = ask(json!({"pitr_enabled": false, "backups": [backup(3, "COMPLETED"), backup(1, "FAILED"), backup(0, "PENDING")]}));
    assert_eq!(values(&failed, "backup.age_hours", GROUP, &[]), some(&[72.0]));
    assert_eq!((fact(&failed, "backup.mode").value.clone(), fact(&failed, "backup.last_status").value.clone()), (word("daily"), word("failed")));
    let none = ask(json!({"pitr_enabled": false, "walg_enabled": true, "backups": [], "physical_backup_data": {}}));
    assert_eq!((fact(&none, "backup.mode").value.clone(), fact(&none, "backup.last_status").value.clone()), (word("none"), None));
    assert_eq!(series(&none, "backup.age_hours", GROUP, &[]), None, "no backup has no age, and not a young one");
    let pitr = ask(json!({"pitr_enabled": true, "backups": [], "physical_backup_data": {"latest_physical_backup_date_unix": (T - 2 * HOUR) / 1000}}));
    assert_eq!(values(&pitr, "backup.age_hours", GROUP, &[]), some(&[2.0]));
    assert_eq!((fact(&pitr, "backup.mode").value.clone(), fact(&pitr, "backup.last_status").value.clone()), (word("pitr"), word("ok")));
}

#[test]
fn a_finding_of_a_kind_nobody_knows_is_not_left_out_in_silence() {
    let ask = |categories: Value| {
        let mut row = lint("new_check", "SECURITY", "k", &json!(null));
        row["categories"] = categories;
        Try::of("supabase.advisors").read(&json!({ "lints": [row] }))
    };
    for unknown in [json!(["SECURITY_V2"]), json!(["security"]), json!([]), json!([7]), json!(["PERFORMANCE", "NEW"])] {
        assert_eq!(ask(unknown.clone()), Err(Unread::Shape("categories")), "{unknown}");
    }
    assert!(set(&ask(json!(["PERFORMANCE"])).unwrap(), "advisor.security").complete);
    assert_eq!(set(&ask(json!(["NEW", "SECURITY"])).unwrap(), "advisor.security").objects.len(), 1);
}

#[test]
fn behind_a_backup_in_a_state_nobody_knows_an_older_one_is_not_the_last() {
    let last = |body: Value| fact(&Try::of("supabase.backups").at(T).read(&body).unwrap(), "backup.last_status").value.clone();
    let rows = |newest: &str| json!({"pitr_enabled": false, "backups": [backup(3, "COMPLETED"), backup(1, newest)]});
    assert_eq!((last(rows("BROKEN")), last(rows("CANCELLED")), last(rows("FAILED"))), (None, word("ok"), word("failed")));
    let unread = json!({"pitr_enabled": false, "backups": [], "physical_backup_data": {"latest_physical_backup_date_unix": "soon"}});
    assert_eq!(Try::of("supabase.backups").read(&unread), Err(Unread::Shape("physicalLatest")), "that is not the same as no backup");
}
