use serde_json::json;

use super::super::CheckAnswer::{Failed, None as Unknown, Ok as Well};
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

fn checks(all: &[(i64, CheckAnswer)]) -> OwnChecks {
    all.iter().fold(OwnChecks::default(), |own, (second, answer)| own.with(T + second * 1000, *answer))
}

fn ask(rows: &[Value], own: &[(i64, CheckAnswer)]) -> Found {
    let question = Try { own: checks(own), ..Try::of("supabase.logs.edge").cells(T, 60, 10) };
    question.read(&json!({ "result": rows })).unwrap()
}

fn auth(found: &Found, metric: &str) -> Vec<Option<f64>> {
    values(found, metric, AUTH, &[])
}

#[test]
fn an_answer_without_rows_means_nobody_came() {
    let found = ask(&[], &[]);
    assert_eq!(values(&found, "http.requests", API, &[]), some(&[0.0; 10]));
    assert_eq!(auth(&found, "http.rate_limited"), some(&[0.0; 10]));
    assert_eq!(series(&found, "http.latency_ms", API, &[("stat", "p95")]), None, "nobody was timed");
    assert!(places(&found).is_empty() && map_of(&found).complete);
}

#[test]
fn the_apps_own_checks_are_taken_out_and_do_not_make_sign_in_used() {
    let own = [(30, Well), (330, Well)];
    let rows = [row(0, "auth", "unknown", 1), row(5, "auth", "unknown", 1)];
    let found = ask(&rows, &own);
    assert!(places(&found).is_empty() && map_of(&found).calls.is_empty());
    assert_eq!(auth(&found, "http.requests"), some(&[0.0; 10]));
    assert_eq!(auth(&found, "http.own_checks"), some(&[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]));
    let real = ask(&[rows[0].clone(), rows[1].clone(), row(5, "auth", "browser", 1)], &own);
    assert_eq!(auth(&real, "http.requests")[5], Some(1.0));
    assert_eq!(places(&real), [NodeKind::SupabaseAuth]);
}

#[test]
fn a_clock_that_is_a_little_off_still_finds_the_check() {
    for off in [0, 90, -90, 120, -120] {
        assert!(places(&ask(&[row(4, "auth", "unknown", 1)], &[(270 + off, Well)])).is_empty(), "{off} s");
    }
    assert_eq!(places(&ask(&[row(5, "auth", "unknown", 1)], &[(59, Well)])), [NodeKind::SupabaseAuth], "but not any other minute");
}

#[test]
fn a_check_that_failed_does_not_look_like_a_failing_user() {
    // The check in the sixth minute shows that this log holds them.
    let of = |changes: &Value, requests, own: &[_]| {
        let all: Vec<_> = own.iter().copied().chain([(330, Well)]).collect();
        let found = ask(&[with(row(0, "auth", "unknown", requests), changes), row(5, "auth", "unknown", 1)], &all);
        ["http.requests", "http.server_errors", "http.client_errors"].map(|metric| auth(&found, metric)[0].unwrap())
    };
    assert_eq!(of(&json!({"server_errors": 3}), 4, &[(10, Failed), (20, Failed), (30, Failed)]), [1.0, 0.0, 0.0]);
    assert_eq!(of(&json!({"server_errors": 1}), 2, &[(30, Well)]), [1.0, 1.0, 0.0], "a user's failure stays");
    assert_eq!(of(&json!({"server_errors": 1}), 2, &[(30, Unknown)]), [1.0, 1.0, 0.0], "nobody knows whose failure it was");
    assert_eq!(of(&json!({"server_errors": 1}), 1, &[(30, Unknown)]), [1.0, 1.0, 0.0], "nor here");
    assert_eq!(of(&json!({"server_errors": 1}), 1, &[(-90, Failed)]), [1.0, 1.0, 0.0], "its line lies before the first minute");
}

#[test]
fn a_check_that_went_well_never_takes_a_failure() {
    for failure in ["server_errors", "client_errors"] {
        let found = ask(&[with(row(0, "auth", "unknown", 1), &json!({failure: 1}))], &[(30, Well)]);
        let metric = format!("http.{failure}");
        assert_eq!((auth(&found, "http.requests")[0], auth(&found, &metric)[0]), (Some(1.0), Some(1.0)), "{failure}");
    }
}

#[test]
fn nothing_is_taken_out_before_a_check_shows_that_the_log_holds_them() {
    let failing = with(row(9, "auth", "unknown", 1), &json!({"server_errors": 1}));
    for own in [&[(570, Failed)][..], &[(150, Well), (570, Failed)]] {
        let found = ask(std::slice::from_ref(&failing), own);
        assert_eq!((auth(&found, "http.requests")[9], auth(&found, "http.server_errors")[9]), (Some(1.0), Some(1.0)));
    }
    let other = ask(&[row(9, "auth", "unknown", 1)], &[(150, Well), (570, Well)]);
    assert_eq!(auth(&other, "http.requests")[9], Some(1.0), "the late one doesn't stand in for the one that is missing");
    let newest = ask(&[row(9, "auth", "unknown", 1)], &[(570, Well)]);
    assert_eq!(auth(&newest, "http.requests")[9], Some(1.0));
    assert!(places(&newest).is_empty(), "but it is no proof that somebody signs in");
}

#[test]
fn a_check_takes_nothing_from_another_caller() {
    let found = ask(&[row(0, "auth", "browser", 1), row(0, "data_api", "unknown", 1)], &[(30, Well)]);
    assert_eq!((auth(&found, "http.requests")[0], values(&found, "http.requests", API, &[])[0]), (Some(1.0), Some(1.0)));
    assert_eq!(series(&found, "http.own_checks", AUTH, &[]), None);
}

#[test]
fn callers_are_kept_apart_and_the_time_is_weighted_by_requests() {
    let slow = with(row(2, "data_api", "browser", 9), &json!({"p95_ms": 100, "client_errors": 7, "rate_limited": 6}));
    let found = ask(&[slow, with(row(2, "data_api", "server_page", 1), &json!({"p95_ms": 1100, "server_errors": 1}))], &[]);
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
    let found = ask(&[with(row(0, "realtime", "browser", 2), &json!({"p95_ms": 60_000}))], &[]);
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
    assert!(places(&ask(&[row(10, "auth", "browser", 1), row(-1, "auth", "browser", 1)], &[])).is_empty());
    let question = Try::of("supabase.logs.edge").cells(T, 60, 10);
    for wrong in [row(0, "mail", "browser", 1), row(0, "auth", "robot", 1), with(row(0, "auth", "browser", 1), &json!({"requests": null}))] {
        assert!(matches!(question.read(&json!({ "result": [wrong] })), Err(Unread::Shape(_))));
    }
    assert_eq!(question.read(&json!({ "result": vec![row(0, "auth", "browser", 1); 1000] })), Err(Unread::Cut));
}

#[test]
fn checks_that_are_not_in_the_log_take_nothing_from_the_users() {
    let own = [(30, Well), (90, Well), (330, Well)];
    let failing = with(row(5, "auth", "unknown", 1), &json!({"server_errors": 1}));
    let found = ask(&[failing], &own);
    assert_eq!((auth(&found, "http.requests")[5], auth(&found, "http.server_errors")[5]), (Some(1.0), Some(1.0)));
    assert_eq!(series(&found, "http.own_checks", AUTH, &[]), None);
    let late = ask(&[row(0, "auth", "unknown", 1)], &[(30, Well), (570, Well)]);
    assert_eq!(auth(&late, "http.requests")[0], Some(0.0), "the line of the newest check may still come");
    let unheard = ask(&[row(0, "auth", "unknown", 1)], &[(30, Well), (330, Unknown)]);
    assert_eq!(auth(&unheard, "http.requests")[0], Some(0.0), "a check without an answer may never have arrived");
}

#[test]
fn who_called_the_functions_is_told_but_how_many_calls_there_were_is_left_to_the_statistics() {
    const FUNCTIONS: &str = "edge_functions@r2";
    let found = ask(&[with(row(3, "functions", "browser", 4), &json!({"server_errors": 1, "p95_ms": 80}))], &[]);
    let browser = [("caller", "browser")];
    assert_eq!(values(&found, "http.requests", FUNCTIONS, &browser)[3], Some(4.0));
    assert_eq!(values(&found, "http.server_errors", FUNCTIONS, &browser)[3], Some(1.0));
    assert_eq!(values(&found, "http.latency_ms", FUNCTIONS, &[("stat", "p95"), ("caller", "browser")])[3], Some(80.0));
    for (metric, dims) in [("http.requests", &[][..]), ("http.server_errors", &[]), ("http.client_errors", &[]), ("http.latency_ms", &[("stat", "p95")])] {
        assert_eq!(series(&found, metric, FUNCTIONS, dims), None, "{metric}");
    }
    assert_eq!(places(&found), [NodeKind::SupabaseEdgeFunctions]);
    assert!(map_of(&found).calls.is_empty());
}
