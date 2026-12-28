use serde_json::json;

use super::*;

const PROJECT: &str = "vercel.project";
const LIST: &str = "vercel.deployments";
const DETAIL: &str = "vercel.deployment_detail";
const DOMAINS: &str = "vercel.domains";
const PAGE: &str = "status.vercel";

fn live(id: &str, since: Value) -> Value {
    json!({"id": "madeupref", "name": "Shop\u{7}", "env": [{"value": "secret"}], "targets": {"production": {"id": id, "aliasAssigned": since, "plan": "hobby"}}})
}

fn row(id: &str, at: i64, state: &str, substate: &str, target: Option<&str>) -> Value {
    json!({"uid": id, "createdAt": at, "readyState": state, "readySubstate": substate, "target": target})
}

fn site(name: &str, verified: bool) -> Value {
    json!({"name": name, "verified": verified, "redirect": null})
}

fn detail(outputs: &[usize]) -> Value {
    let lambda = |count: &usize| json!({"id": "l", "output": vec![json!({"path": "api", "functionName": "f"}); *count]});
    json!({ "lambdas": outputs.iter().map(lambda).collect::<Vec<_>>() })
}

fn trouble(id: &str, impact: &str, parts: &[&str], ended: Option<i64>) -> Value {
    let parts: Vec<Value> = parts.iter().map(|name| json!({ "name": name })).collect();
    json!({"id": id, "name": "Trouble", "impact": impact, "created_at": T, "resolved_at": ended, "components": parts})
}

/// Kind, source, begin and end
fn told(found: &Found) -> Vec<(EventKind, i64, Option<i64>)> {
    events(found).iter().map(|one| (one.kind, millis(&one.at).unwrap(), one.end_at.as_ref().and_then(millis))).collect()
}

pub fn one_of_each() -> Vec<(&'static str, Found)> {
    vec![
        (PROJECT, Try::of(PROJECT).read(&live("d1", json!(T))).unwrap()),
        (
            LIST,
            Try::of(LIST)
                .read(&json!({"deployments": [row("d1", T, "ERROR", "", Some("production")), row("d2", T + 1, "QUEUED", "", Some("production"))]}))
                .unwrap(),
        ),
        (DETAIL, Try::of(DETAIL).read(&detail(&[1])).unwrap()),
        (DOMAINS, Try::of(DOMAINS).read(&json!({"domains": [site("shop.example", false)]})).unwrap()),
        (PAGE, Try::of(PAGE).read(&json!({"incidents": [trouble("i1", "major", &["Functions"], None)]})).unwrap()),
    ]
}

#[test]
fn another_live_deployment_is_told_once_and_one_that_comes_back_is_recognised() {
    let look = |id: &str, since: Value, at, memory: &Value| Try::of(PROJECT).at(at).memory(memory.clone()).read(&live(id, since)).unwrap();
    let first = look("d1", json!(T), T + HOUR, &Value::Null);
    assert_eq!(told(&first), [(EventKind::DeploymentLive, T, Some(T))]);
    assert!(events(&look("d1", json!(T), T + 2 * HOUR, &first.memory)).is_empty());
    let second = look("d2", json!(T + HOUR + MIN), T + HOUR + 2 * MIN, &first.memory);
    assert_eq!(told(&second), [(EventKind::DeploymentLive, T + HOUR + MIN, Some(T + HOUR + MIN))]);
    let back = look("d1", json!(T), T + 2 * HOUR, &second.memory);
    assert_eq!(told(&back)[0].1, T + 2 * HOUR, "not the time of the first time it was live");
    let (before, after) = (events(&first)[0], events(&back)[0]);
    assert!(before.source_id == after.source_id && before.id != after.id);
    assert_eq!(fact(&second, "vercel.has_functions").value, None, "nobody has looked at the new one yet");
    assert_eq!((second.ids, before.target.0.as_str(), before.item_id), (vec!["d2".to_owned()], "site@r2", Some(crate::contracts::common::ItemId::Op1)));
}

#[test]
fn a_time_nobody_knows_is_not_made_up() {
    assert!(events(&Try::of(PROJECT).read(&live("d1", json!(true))).unwrap()).is_empty());
    let none = Try::of(PROJECT).read(&json!({"id": "madeupref", "name": "Shop", "targets": {}})).unwrap();
    assert!(events(&none).is_empty() && none.ids.is_empty());
    let first = Try::of(PROJECT).at(T + DAY).memory(none.memory).read(&live("d1", json!(T + DAY - MIN))).unwrap();
    assert_eq!(told(&first)[0].1, T + DAY - MIN);
}

#[test]
fn a_live_deployment_that_is_missing_from_the_answer_is_not_forgotten() {
    let first = Try::of(PROJECT).read(&live("d1", json!(T))).unwrap();
    for without in [json!({"id": "madeupref", "name": "Shop"}), json!({"id": "madeupref", "name": "Shop", "targets": {"production": null}})] {
        assert_eq!(Try::of(PROJECT).memory(first.memory.clone()).read(&without), Err(Unread::Shape("liveDeployment")));
    }
}

#[test]
fn only_what_is_needed_is_taken_from_the_project() {
    let found = Try::of(PROJECT).read(&live("d1", json!(T))).unwrap();
    let text = format!("{}{}", serde_json::to_string(&found.items).unwrap(), found.memory);
    assert!(!text.contains("secret") && !text.contains("\"d1\"") && !text.contains("\\u0007"));
    assert_eq!((fact(&found, "vercel.plan").value.clone(), map_of(&found).group.id.0.as_str()), (word("hobby"), "vercel@r2"));
    assert_eq!(Try::of(PROJECT).read(&json!({"id": "another", "name": "x"})), Err(Unread::Shape("id")));
}

#[test]
fn a_failed_deployment_is_told_also_beside_one_nobody_can_read() {
    let rows = json!({"deployments": [
        row("d1", T, "ERROR", "", Some("production")),
        row("d4", T - 40 * DAY, "ERROR", "", Some("production")), row("d5", T - DAY, "CANCELED", "", Some("production")),
    ]});
    assert_eq!(told(&Try::of(LIST).read(&rows).unwrap()), [(EventKind::DeploymentFailed, T, Some(T))]);
    for target in [None, Some("PRODUCTION"), Some("staging")] {
        let mixed = json!({"deployments": [row("d2", T, "ERROR", "", target), row("d1", T, "ERROR", "", Some("production"))]});
        let found = Try::of(LIST).read(&mixed).unwrap();
        assert_eq!((told(&found), found.but), (vec![(EventKind::DeploymentFailed, T, Some(T))], Some(Unread::Shape("target"))), "{target:?}");
    }
    let waits = row("d3", T, "READY", "STAGED", Some("production"));
    for (state, substate, part) in [("MELTED", "", "state"), ("READY", "MELTED", "substate")] {
        let found = Try::of(LIST).read(&json!({"deployments": [waits, row("d1", T + MIN, state, substate, Some("production"))]})).unwrap();
        assert_eq!((told(&found), found.but), (vec![], Some(Unread::Shape(part))), "which one is the newest is not known");
    }
}

#[test]
fn many_that_wait_are_one_message_and_it_ends() {
    let staged = |id: &str, at| row(id, at, "READY", "STAGED", Some("production"));
    let look = |rows: Value, at, memory: &Value| Try::of(LIST).at(at).memory(memory.clone()).read(&json!({ "deployments": rows })).unwrap();
    let first = look(json!([staged("d3", T + 2 * MIN), staged("d2", T + MIN), row("d1", T, "READY", "PROMOTED", Some("production"))]), T + HOUR, &Value::Null);
    assert_eq!(told(&first), [(EventKind::DeploymentPending, T + 2 * MIN, None)]);
    let again = look(json!([staged("d3", T + 2 * MIN)]), T + HOUR + MIN, &first.memory);
    assert_eq!(events(&again)[0].id, events(&first)[0].id);
    let given_up = [row("d4", T + 9 * MIN, "CANCELED", "", Some("production")), row("d5", T + 8 * MIN, "ERROR", "", Some("production"))];
    let still = look(json!([given_up[0], given_up[1], staged("d3", T + 2 * MIN)]), T + HOUR + MIN, &again.memory);
    assert_eq!(still.memory, again.memory, "a newer one that came to nothing doesn't end the waiting");
    let done = look(json!([row("d3", T + 2 * MIN, "READY", "PROMOTED", Some("production"))]), T + 2 * HOUR, &again.memory);
    assert_eq!(told(&done), [(EventKind::DeploymentPending, T + 2 * MIN, Some(T + 2 * HOUR))]);
    assert!(events(&look(json!([row("d4", T, "BUILDING", "", Some("production"))]), T + HOUR, &done.memory)).is_empty());
}

#[test]
fn no_functions_is_not_the_same_as_not_known() {
    let none = Try::of(DETAIL).read(&detail(&[0])).unwrap();
    assert_eq!((none.absent, fact(&none, "vercel.has_functions").value.clone()), (Some(StatusReason::NoFunctions), Some(Scalar::Bool(false))));
    let is_none = |found: Found, live: &str| has_no_vercel_functions(&about(found, "d1").memory, &json!({ "live": super::super::lists::fingerprint(live) }));
    assert!(is_none(none.clone(), "d1") && !is_none(none.clone(), "d2") && map_of(&none).complete, "another deployment is another question");
    for unknown in [detail(&[]), json!({"id": "d1"})] {
        let found = Try::of(DETAIL).read(&unknown).unwrap();
        assert_eq!((found.absent, fact(&found, "vercel.has_functions").value.clone(), map_of(&found).complete), (None, None, false));
        assert!(!is_none(found, "d1"));
    }
    assert_eq!(places(&Try::of(DETAIL).read(&detail(&[0, 2])).unwrap()), [NodeKind::VercelFunctions]);
}

#[test]
fn functions_that_are_missing_once_are_looked_for_again() {
    let had = Try::of(DETAIL).read(&detail(&[1])).unwrap();
    let once = Try::of(DETAIL).memory(had.memory).read(&detail(&[0])).unwrap();
    assert!(once.is_doubtful && once.absent.is_none());
    let twice = Try::of(DETAIL).memory(once.memory).read(&detail(&[0])).unwrap();
    assert!(!twice.is_doubtful && twice.absent == Some(StatusReason::NoFunctions));
}

#[test]
fn only_a_domain_vercel_could_not_verify_is_told_and_none_is_called_fine() {
    let preview = json!({"name": "preview.example", "verified": false, "gitBranch": "next"});
    let first =
        Try::of(DOMAINS).read(&json!({"domains": [site("shop.example", true), site("new.example", false), preview], "pagination": {"next": null}})).unwrap();
    let status = |found: &Found| {
        let facts =
            found.items.iter().filter_map(|item| if let IngestItem::Fact(one) = item { Some((one.domain.clone().unwrap(), one.value.clone())) } else { None });
        facts.collect::<Vec<_>>()
    };
    assert_eq!(status(&first), [("new.example".to_owned(), word("unverified"))]);
    assert_eq!(first.memory, json!({"domains": {"shop.example": true, "new.example": false}, "isWhole": true}));
    let cut = json!({"domains": [site("shop.example", true)], "pagination": {"next": 5}});
    let part = Try::of(DOMAINS).memory(first.memory.clone()).read(&cut).unwrap();
    assert_eq!((status(&part), &part.memory["domains"]), (vec![], &first.memory["domains"]), "it may be on the next page");
    for next in [json!([site("new.example", true)]), json!([])] {
        let later = Try::of(DOMAINS).memory(first.memory.clone()).read(&json!({ "domains": next })).unwrap();
        assert_eq!(status(&later), [("new.example".to_owned(), None)], "that it was verified doesn't say that it opens");
    }
}

#[test]
fn trouble_no_visitor_can_notice_is_left_out() {
    let page = json!({"incidents": [
        trouble("i1", "major", &["Functions", "Logs"], None), trouble("i2", "major", &["Logs", "Dashboard"], None),
        trouble("i3", "none", &[], None), trouble("i4", "minor", &[], None), trouble("i5", "none", &["ICN1 - Seoul, South Korea"], Some(T + MIN)),
    ]});
    let found = Try::of(PAGE).read(&page).unwrap();
    assert_eq!(told(&found).iter().map(|one| one.2).collect::<Vec<_>>(), [None, None, Some(T + MIN)]);
    assert!(events(&found).iter().all(|one| one.target.0 == "vercel@r2"));
}

#[test]
fn a_finished_deployment_in_a_state_nobody_knows_is_not_passed_over() {
    let ask = |substate: Value| {
        let one = json!({"uid": "d1", "createdAt": T, "readyState": "READY", "readySubstate": substate, "target": "production"});
        Try::of(LIST).read(&json!({ "deployments": [one] }))
    };
    assert_eq!(ask(json!("HELD_BACK")).unwrap().but, Some(Unread::Shape("substate")));
    assert!(["ROLLING", "PROMOTED"].iter().all(|one| ask(json!(one)).is_ok_and(|found| events(&found).is_empty() && found.but.is_none())));
    assert!(ask(Value::Null).is_ok_and(|found| found.but.is_none()), "an older one has none");
}

#[test]
fn trouble_that_is_still_listed_stays_open_when_its_parts_change() {
    let look = |parts: &[&str], memory| Try::of(PAGE).memory(memory).read(&json!({"incidents": [trouble("i1", "major", parts, None)]})).unwrap();
    let first = look(&["Functions"], Value::Null);
    let renamed = look(&["Logs"], first.memory);
    assert_eq!(told(&renamed), [(EventKind::ProviderIncident, T, None)]);
    assert_eq!(told(&Try::of(PAGE).memory(renamed.memory).read(&json!({"incidents": []})).unwrap())[0].2, Some(T + HOUR));
}
