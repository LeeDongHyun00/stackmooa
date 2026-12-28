use serde_json::json;

use super::*;
use crate::contracts::common::ItemId;

const INCIDENTS: &str = "status.supabase";
const PARTS: &str = "status.supabase_components";

fn incident(id: &str, title: &str, body: &str, ended: Option<i64>) -> Value {
    json!({"id": id, "name": title, "impact": "minor", "created_at": T, "resolved_at": ended, "incident_updates": [{"body": body}]})
}

fn parts(status: &str) -> Value {
    json!({"components": [{"name": "eu-west-1", "status": "operational"}, {"name": "eu-west-1", "status": status}, {"name": "us-east-1", "status": "major_outage"}]})
}

fn ends(found: &Found) -> Vec<Option<i64>> {
    events(found).iter().map(|one| one.end_at.as_ref().and_then(millis)).collect()
}

pub fn one_of_each() -> Vec<(&'static str, Found)> {
    vec![
        (INCIDENTS, Try::of(INCIDENTS).read(&json!({"incidents": [incident("i1", "Trouble in eu-west-1", "", None)]})).unwrap()),
        (PARTS, Try::of(PARTS).read(&parts("partial_outage")).unwrap()),
    ]
}

#[test]
fn only_what_names_the_region_of_the_project_is_told() {
    let all = json!({"incidents": [
        incident("i1", "Trouble in EU-WEST-1.", "", None),
        incident("i2", "Trouble", "We see errors (eu-west-1, eu-west-2)", None),
        incident("i3", "Trouble in eu-west-10 and eu-west-2", "", None),
        incident("i4", "Trouble", "", None),
    ]});
    let found = Try::of(INCIDENTS).read(&all).unwrap();
    assert_eq!(events(&found).len(), 2);
    let first = events(&found)[0];
    assert_eq!((first.target.0.as_str(), first.item_id, millis(&first.at)), ("supabase@r2", Some(ItemId::Sb7), Some(T)));
    assert!(!serde_json::to_string(&found.items).unwrap().contains("i1\""), "the id of the page stays outside");
}

#[test]
fn an_incident_is_open_until_the_page_says_when_it_ended() {
    let ask = |ended| Try::of(INCIDENTS).read(&json!({"incidents": [incident("i1", "eu-west-1", "", ended)]})).unwrap();
    assert_eq!((ends(&ask(None)), ends(&ask(Some(T + MIN)))), (vec![None], vec![Some(T + MIN)]));
    assert_eq!(events(&ask(None))[0].id, events(&ask(Some(T + MIN)))[0].id, "it is the same one");
    let backwards = ask(Some(T - HOUR));
    assert_eq!(millis(&events(&backwards)[0].at), Some(T - HOUR), "nothing ends before it began");
    assert!(events(&ask(Some(T - 8 * DAY))).is_empty(), "history");
}

#[test]
fn an_incident_that_was_open_never_stays_open_for_ever() {
    let open = Try::of(INCIDENTS).read(&json!({"incidents": [incident("i1", "eu-west-1", "", None)]})).unwrap();
    let later = |rows: Value| Try::of(INCIDENTS).at(T + 9 * DAY).memory(open.memory.clone()).read(&json!({ "incidents": rows })).unwrap();
    let ended = later(json!([incident("i1", "eu-west-1", "", Some(T + HOUR))]));
    assert_eq!(ends(&ended), vec![Some(T + HOUR)], "it ended long ago, while the app was off");
    let gone = later(json!([]));
    assert_eq!((ends(&gone), &events(&gone)[0].id), (vec![Some(T + 9 * DAY)], &events(&open)[0].id));
    assert_eq!(gone.memory, json!({"open": {}}));
}

#[test]
fn an_incident_the_page_still_lists_is_open_whatever_its_title_says_now() {
    let look = |title: &str, ended, memory| Try::of(INCIDENTS).memory(memory).read(&json!({"incidents": [incident("i1", title, "", ended)]})).unwrap();
    let first = look("eu-west-1", None, Value::Null);
    let renamed = look("Trouble in several regions", None, first.memory.clone());
    assert_eq!((ends(&renamed), &events(&renamed)[0].id), (vec![None], &events(&first)[0].id));
    let over = look("Trouble in several regions", Some(T + HOUR), renamed.memory);
    assert_eq!((ends(&over), over.memory), (vec![Some(T + HOUR)], json!({"open": {}})));
}

#[test]
fn trouble_in_the_region_lasts_from_the_first_look_to_the_last() {
    let look = |status: &str, at, memory| Try::of(PARTS).at(at).memory(memory).read(&parts(status)).unwrap();
    assert!(look("operational", T, Value::Null).items.is_empty() && look("under_maintenance", T, Value::Null).items.is_empty());
    let first = look("degraded_performance", T, Value::Null);
    let second = look("major_outage", T + MIN, first.memory.clone());
    let last = look("operational", T + HOUR, second.memory.clone());
    assert_eq!((ends(&first), ends(&second), ends(&last)), (vec![None], vec![None], vec![Some(T + HOUR)]));
    assert!(events(&first)[0].id == events(&second)[0].id && events(&second)[0].id == events(&last)[0].id);
    assert_eq!(last.memory, Value::Null);
}

#[test]
fn a_page_that_does_not_know_the_region_or_the_state_says_nothing() {
    assert_eq!(Try::of(PARTS).read(&json!({"components": [{"name": "us-east-1", "status": "operational"}]})), Err(Unread::Shape("region")));
    assert_eq!(Try::of(PARTS).read(&parts("on_fire")), Err(Unread::Shape("region")));
    assert_eq!(Try::of(INCIDENTS).read(&json!({"incidents": [{"id": "i1"}]})), Err(Unread::Shape("startedAt")));
}
