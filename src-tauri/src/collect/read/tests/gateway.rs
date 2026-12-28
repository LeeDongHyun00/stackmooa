use serde_json::json;

use super::*;

const AUTH: &str = "auth@r2";
const API: &str = "data_api@r2";

fn row(step: i64, service: &str, caller: &str, requests: u32) -> Value {
    json!({ "minute": (T + step * MIN) * 1000, "service": service, "caller": caller, "requests": requests,
        "server_errors": 0, "client_errors": 0, "rate_limited": 0, "p95_ms": null })
}

fn with(row: Value, changes: &Value) -> Value {
    let mut row = row;
    row.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
    row
}

fn ask(rows: &[Value]) -> Found {
    Try::of("supabase.logs.edge").cells(T, 60, 10).read(&json!({ "result": rows })).unwrap()
}

fn auth(found: &Found, metric: &str) -> Vec<Option<f64>> {
    values(found, metric, AUTH, &[])
}

#[test]
fn an_answer_without_rows_means_nobody_came() {
    let found = ask(&[]);
    assert_eq!(values(&found, "http.requests", API, &[]), some(&[0.0; 10]));
    assert_eq!(auth(&found, "http.rate_limited"), some(&[0.0; 10]));
    assert_eq!(series(&found, "http.latency_ms", API, &[("stat", "p95")]), None, "nobody was timed");
    assert!(places(&found).is_empty() && map_of(&found).complete);
}

#[test]
fn rows_about_another_time_do_not_mean_that_nobody_came() {
    for step in [-1440, 10] {
        let late = with(row(step, "auth", "browser", 40), &json!({"server_errors": 40}));
        assert_eq!(Try::of("supabase.logs.edge").cells(T, 60, 10).read(&json!({ "result": [late] })), Err(Unread::Elsewhere));
    }
    assert_eq!(auth(&ask(&[row(10, "auth", "browser", 1), row(9, "auth", "browser", 2)]), "http.requests")[9], Some(2.0), "one at the edge is left out");
}

#[test]
fn nothing_is_taken_out_for_the_apps_own_checks() {
    let own = OwnChecks::default().with(T + 30_000).with(T + 330_000);
    let question = Try { own, ..Try::of("supabase.logs.edge").cells(T, 60, 10) };
    let rows = [row(0, "auth", "unknown", 1), with(row(5, "auth", "unknown", 2), &json!({"server_errors": 1}))];
    let found = question.read(&json!({ "result": rows })).unwrap();
    assert_eq!((auth(&found, "http.requests")[0], auth(&found, "http.requests")[5], auth(&found, "http.server_errors")[5]), (Some(1.0), Some(2.0), Some(1.0)));
    assert_eq!(series(&found, "http.own_checks", AUTH, &[]), None);
    assert_eq!(places(&found), [NodeKind::SupabaseAuth]);
    let asked = serde_json::to_string(collector("supabase.logs.edge").unwrap()).unwrap();
    assert!(asked.contains("@supabase-infra/"), "the question leaves them out");
}

#[test]
fn callers_are_kept_apart_and_the_time_is_weighted_by_requests() {
    let slow = with(row(2, "data_api", "browser", 9), &json!({"p95_ms": 100, "client_errors": 7, "rate_limited": 6}));
    let found = ask(&[slow, with(row(2, "data_api", "server_page", 1), &json!({"p95_ms": 1100, "server_errors": 1}))]);
    assert_eq!(values(&found, "http.requests", API, &[])[2], Some(10.0));
    assert_eq!(values(&found, "http.requests", API, &[("caller", "browser")])[2], Some(9.0));
    assert_eq!(values(&found, "http.server_errors", API, &[("caller", "server_page")])[2], Some(1.0));
    assert_eq!(series(&found, "http.server_errors", API, &[("caller", "browser")]), None);
    assert_eq!(values(&found, "http.rate_limited", API, &[])[2], Some(6.0));
    assert_eq!(values(&found, "http.latency_ms", API, &[("stat", "p95")])[1..4], [None, Some(200.0), None]);
    assert_eq!(start(&found, "http.latency_ms", API, &[("stat", "p95")]), Some(T + MIN), "a measured value carries the end of its minute");
    assert_eq!(start(&found, "http.requests", API, &[]), Some(T));
    assert_eq!(map_of(&found).calls.len(), 2);
}

#[test]
fn a_connection_that_stays_open_has_no_answer_time() {
    let found = ask(&[with(row(0, "realtime", "browser", 2), &json!({"p95_ms": 60_000}))]);
    assert_eq!(values(&found, "http.requests", "realtime@r2", &[])[0], Some(2.0));
    assert!(!found.items.iter().any(|item| matches!(item, IngestItem::Metric(one) if one.metric == "http.latency_ms")));
}

#[test]
fn a_part_of_the_day_is_no_proof_that_a_place_is_not_used() {
    let question = Try { is_whole: false, ..Try::of("supabase.logs.edge").cells(T, 60, 10) };
    assert!(!map_of(&question.read(&json!({ "result": [] })).unwrap()).complete);
}

#[test]
fn what_nobody_asked_for_is_left_out_and_what_nobody_knows_is_an_error() {
    assert_eq!(places(&ask(&[row(10, "auth", "browser", 1), row(0, "storage", "browser", 1), row(-1, "auth", "browser", 1)])), [NodeKind::SupabaseStorage]);
    let question = Try::of("supabase.logs.edge").cells(T, 60, 10);
    for wrong in [row(0, "mail", "browser", 1), row(0, "auth", "robot", 1), with(row(0, "auth", "browser", 1), &json!({"requests": null}))] {
        assert!(matches!(question.read(&json!({ "result": [wrong] })), Err(Unread::Shape(_))));
    }
    assert_eq!(question.read(&json!({ "result": vec![row(0, "auth", "browser", 1); 1000] })), Err(Unread::Cut));
}

#[test]
fn the_functions_are_counted_like_every_other_place_but_have_one_road() {
    const FUNCTIONS: &str = "edge_functions@r2";
    let failed = with(row(3, "functions", "browser", 3), &json!({"server_errors": 1, "client_errors": 1, "p95_ms": 80}));
    let found = ask(&[failed, with(row(3, "functions", "phone", 1), &json!({"p95_ms": 480}))]);
    let four = |value: f64| (0..10).map(|cell| Some(if cell == 3 { value } else { 0.0 })).collect::<Vec<_>>();
    assert_eq!(values(&found, "http.requests", FUNCTIONS, &[]), four(4.0));
    assert_eq!(values(&found, "http.server_errors", FUNCTIONS, &[]), four(1.0));
    assert_eq!(values(&found, "http.client_errors", FUNCTIONS, &[]), four(1.0));
    assert_eq!(values(&found, "http.latency_ms", FUNCTIONS, &[("stat", "p95")])[3], Some(180.0), "weighted by requests");
    assert_eq!(values(&found, "http.requests", FUNCTIONS, &[("caller", "browser")]), four(3.0));
    assert_eq!(places(&found), [NodeKind::SupabaseEdgeFunctions]);
    assert!(map_of(&found).calls.is_empty());
    assert_eq!(values(&ask(&[]), "http.requests", FUNCTIONS, &[]), some(&[0.0; 10]), "nobody called them");
}
