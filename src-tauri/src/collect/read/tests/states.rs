use serde_json::json;

use super::*;

const GROUP: &str = "supabase@r2";

fn listed() -> Value {
    json!([
        {"ref": "other", "name": "Other", "region": "us-east-1", "status": "INACTIVE", "organization_slug": "o"},
        {"ref": "madeupref", "name": "Shop\u{7}", "region": "ap-northeast-2", "status": "ACTIVE_HEALTHY", "organization_slug": "o"},
    ])
}

fn disk() -> Value {
    json!({"timestamp": "2026-12-01T00:00:00Z", "metrics": {"fs_size_bytes": 8000, "fs_avail_bytes": 6000, "fs_used_bytes": 2000}})
}

pub fn one_of_each() -> Vec<(&'static str, Found)> {
    let one = |id, body: Value| (id, Try::of(id).memory(json!({"status": "RESTORING"})).read(&body).unwrap());
    vec![
        one("supabase.projects", listed()),
        one("supabase.project", json!({"status": "ACTIVE_HEALTHY", "region": "eu-west-1"})),
        one("supabase.health", json!([{"name": "auth", "healthy": true, "status": "ACTIVE_HEALTHY"}])),
        one("supabase.organization", json!({"plan": "free"})),
        one("supabase.disk", disk()),
        one("supabase.readonly", json!({"enabled": true})),
    ]
}

#[test]
fn a_project_is_found_in_the_list_by_its_id() {
    let found = Try::of("supabase.projects").read(&listed()).unwrap();
    let group = &map_of(&found).group;
    assert_eq!(serde_json::to_value(&group.label).unwrap()["text"], "Shop");
    assert_eq!(group.region.as_deref(), Some("ap-northeast-2"));
    assert_eq!(fact(&found, "supabase.project_status").value, word("ACTIVE_HEALTHY"));
    assert_eq!(Try::of("supabase.projects").read(&json!([])), Err(Unread::NotListed));
}

#[test]
fn another_status_is_told_once_and_not_at_the_first_look() {
    let ask = |memory, status: &str| Try::of("supabase.project").memory(memory).read(&json!({ "status": status, "region": "eu-west-1" })).unwrap();
    let first = ask(Value::Null, "ACTIVE_HEALTHY");
    assert!(events(&first).is_empty());
    let second = ask(first.memory, "INACTIVE");
    let [event] = events(&second)[..] else { panic!("one event") };
    assert_eq!((event.kind, event.target.0.as_str()), (EventKind::ProjectStatusChanged, GROUP));
    assert!(events(&ask(second.memory.clone(), "INACTIVE")).is_empty());
    assert_eq!(Try::of("supabase.project").read(&json!({"status": "a whole sentence"})), Err(Unread::Shape("status")));
    assert_eq!(Try::of("supabase.project").read(&json!({"status": "blocked"})), Err(Unread::Shape("region")), "something on the way");
}

#[test]
fn a_place_is_well_only_if_all_its_parts_are() {
    let part = |name: &str, status: &str| json!({"name": name, "healthy": status == "ACTIVE_HEALTHY", "status": status});
    let rows = json!([
        part("db", "ACTIVE_HEALTHY"),
        part("pooler", "UNHEALTHY"),
        part("rest", "ACTIVE_HEALTHY"),
        part("storage", "COMING_UP"),
        part("news", "UNHEALTHY")
    ]);
    let found = Try::of("supabase.health").read(&rows).unwrap();
    let of = |target| values(&found, "service.healthy", target, &[]);
    assert_eq!((of("database@r2"), of("data_api@r2"), of("storage@r2")), (some(&[0.0]), some(&[1.0]), vec![]), "one that is starting is neither");
    let starting = Try::of("supabase.health").read(&json!([part("db", "COMING_UP"), part("pooler", "ACTIVE_HEALTHY")])).unwrap();
    assert!(starting.items.is_empty(), "half a place is not well");
    let old = Try::of("supabase.health").read(&json!([{"name": "auth", "healthy": false}])).unwrap();
    assert_eq!(values(&old, "service.healthy", "auth@r2", &[]), some(&[0.0]));
    assert_eq!(Try::of("supabase.health").read(&json!([])), Err(Unread::Shape("list")));
}

#[test]
fn a_state_nobody_knows_is_not_well() {
    let ask = |rows: Value| Try::of("supabase.health").read(&rows);
    let part = |name: &str, status: &str, healthy: bool| json!({"name": name, "healthy": healthy, "status": status});
    assert_eq!(ask(json!([part("auth", "DEGRADED", true)])), Err(Unread::Shape("status")));
    let found = ask(json!([part("auth", "DEGRADED", true), part("rest", "DEGRADED", false), part("storage", "ACTIVE_HEALTHY", true)])).unwrap();
    let of = |target| values(&found, "service.healthy", target, &[]);
    assert_eq!((of("auth@r2"), of("data_api@r2"), of("storage@r2")), (vec![], some(&[0.0]), some(&[1.0])));
    let half = ask(json!([part("auth", "DEGRADED", true), part("storage", "ACTIVE_HEALTHY", true)]));
    assert_eq!(half, Err(Unread::Shape("status")), "the rest would look like all of it");
    assert_eq!(ask(json!([part("news", "ACTIVE_HEALTHY", true)])), Err(Unread::Shape("list")), "nothing that anybody asked about");
}

#[test]
fn a_disk_is_as_old_as_its_measurement() {
    let found = Try::of("supabase.disk").at(T + 5 * HOUR).read(&disk()).unwrap();
    assert_eq!(values(&found, "disk.used_ratio", "database@r2", &[]), some(&[0.25]));
    assert_eq!(start(&found, "disk.used_bytes", "database@r2", &[]), Some(T));
    let empty = json!({"timestamp": "2026-12-01T00:00:00Z", "metrics": {"fs_size_bytes": 0, "fs_used_bytes": 0}});
    assert_eq!(Try::of("supabase.disk").read(&empty), Err(Unread::Shape("size")));
}

#[test]
fn the_plan_and_a_locked_database_are_facts() {
    assert_eq!(fact(&Try::of("supabase.organization").read(&json!({"plan": "pro"})).unwrap(), "supabase.plan").value, word("pro"));
    let locked = Try::of("supabase.readonly").read(&json!({"enabled": true, "override_active_until": "1970-01-01"})).unwrap();
    assert_eq!(fact(&locked, "db.read_only").value, Some(Scalar::Bool(true)));
}
