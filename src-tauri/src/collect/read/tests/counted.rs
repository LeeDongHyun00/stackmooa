use serde_json::json;

use super::*;

const EDGE: &str = "edge_functions@r2";
const AVG: [(&str, &str); 1] = [("stat", "avg")];

fn usage(at: i64, [rest, auth, storage, realtime]: [u32; 4]) -> Value {
    let time = items::time(at).unwrap().0.replace('Z', "");
    json!({ "timestamp": time, "total_rest_requests": rest, "total_auth_requests": auth, "total_storage_requests": storage, "total_realtime_requests": realtime })
}

fn stat(at: i64, requests: u32, failed: u32, average: f64) -> Value {
    json!({ "timestamp": at * 1000, "request_count": requests, "server_err_count": failed, "client_err_count": 0, "avg_execution_time": average })
}

fn result(rows: &[Value]) -> Value {
    json!({ "result": rows })
}

pub fn one_of_each() -> Vec<(&'static str, Found)> {
    let log = |id, row: Value| (id, Try::of(id).cells(T, 60, 5).read(&result(&[row])).unwrap());
    vec![
        ("supabase.usage_recent", Try::of("supabase.usage_recent").cells(T, 60, 5).read(&result(&[usage(T + MIN, [1; 4])])).unwrap()),
        ("supabase.usage_daily", Try::of("supabase.usage_daily").cells(T, 86_400, 2).read(&result(&[usage(T, [1; 4])])).unwrap()),
        (
            "supabase.function_stats",
            Try::of("supabase.function_stats").cells(T, 60, 5).stats(&[result(&[stat(T, 2, 1, 9.0), stat(T + MIN, 1, 0, 9.0)])]).unwrap(),
        ),
        log("supabase.logs.db_errors", json!({"minute": T, "sqlstate": "23505", "constraint_name": "orders_key", "errors": 2})),
        log("supabase.logs.auth", json!({"minute": T, "login_failures": 2, "token_refreshes": 1})),
        log("supabase.logs.repeats", json!({"minute": T, "repeated_groups": 2})),
        log("supabase.logs.functions", json!({"minute": T, "boot_errors": 2})),
    ]
}

#[test]
fn recent_counts_become_one_series_for_each_place() {
    let own = OwnChecks::default().with(T + 30_000);
    let question = Try { own, ..Try::of("supabase.usage_recent").cells(T, 60, 3) };
    let found = question.read(&result(&[usage(T, [4, 1, 0, 0]), usage(T + 2 * MIN, [1, 0, 0, 0]), usage(T + 3 * MIN, [9, 9, 9, 9])])).unwrap();
    assert_eq!(values(&found, "http.requests", "storage@r2", &[]), some(&[0.0; 3]));
    let checked = values(&found, "http.own_checks", "auth@r2", &[]).iter().flatten().sum::<f64>();
    let checked_api = values(&found, "http.own_checks", "data_api@r2", &[]).iter().flatten().sum::<f64>();
    assert_eq!((checked, checked_api), (1.0, 1.0), "one look at the health leaves one request at both");
    assert_eq!(values(&found, "http.requests", "data_api@r2", &[]), some(&[3.0, 0.0, 1.0]));
    assert_eq!(places(&found), [NodeKind::SupabaseDataApi], "sign-in was only used by the app itself");
    assert!(!map_of(&found).complete);
}

#[test]
fn a_check_is_found_near_its_minute_and_takes_nothing_from_the_others() {
    let left = |counts: &[f64], at: i64| {
        let ask = Try { own: OwnChecks::default().with(T + at * 1000), ..Try::of("supabase.usage_recent").cells(T, 60, 10) };
        let rows: Vec<Value> = counts.iter().zip(0..).map(|(count, minute)| usage(T + minute * MIN, [0, *count as u32, u32::from(minute == 1), 0])).collect();
        values(&ask.read(&result(&rows)).unwrap(), "http.requests", "auth@r2", &[])
    };
    let one_in = |cell: usize| std::array::from_fn::<_, 10, _>(|index| if index == cell { 1.0 } else { 0.0 });
    for off in [0, 90, -90, 120, -120] {
        assert_eq!(left(&one_in(4), 270 + off), some(&[0.0; 10]), "{off} s");
    }
    assert_eq!(left(&one_in(5), 59), some(&one_in(5)), "but not any other minute");
}

#[test]
fn days_are_added_up_without_the_apps_own_checks() {
    let own = (0..3).fold(OwnChecks::default(), |own, hour| own.with(T + DAY + hour * HOUR));
    let question = Try { own, ..Try::of("supabase.usage_daily").cells(T, 86_400, 2).at(T + 2 * DAY + HOUR) };
    let found = question.read(&result(&[usage(T, [5, 0, 0, 0]), usage(T + DAY, [3, 4, 2, 0]), usage(T + 2 * DAY, [9, 0, 0, 0])])).unwrap();
    assert_eq!(values(&found, "usage.daily_requests", "supabase@r2", &[]), some(&[5.0, 3.0]));
    assert_eq!(places(&found), [NodeKind::SupabaseDataApi, NodeKind::SupabaseAuth, NodeKind::SupabaseStorage]);
    assert!(map_of(&found).complete);
    assert_eq!(millis(&map_of(&found).places[0].last_seen_at), Some(T + 2 * DAY + HOUR), "a sum of a day doesn't say when");
}

#[test]
fn rows_that_lie_between_the_cells_are_not_guessed_at() {
    let question = Try::of("supabase.usage_recent").cells(T, 60, 3);
    assert_eq!(question.read(&result(&[usage(T + 30_000, [1; 4])])), Err(Unread::Shape("step")));
}

#[test]
fn rows_about_another_time_are_no_quiet_time() {
    let log = |id: &'static str, row: Value| Try::of(id).cells(T, 60, 5).read(&result(&[row]));
    for at in [T - DAY, T + 5 * MIN] {
        assert_eq!(log("supabase.logs.db_errors", json!({"minute": at, "sqlstate": "23505", "errors": 40})), Err(Unread::Elsewhere));
        assert_eq!(log("supabase.logs.auth", json!({"minute": at, "login_failures": 2, "token_refreshes": 1})), Err(Unread::Elsewhere));
    }
    let counts = |id: &'static str, at| Try::of(id).cells(T, 60, 58).read(&result(&[usage(at, [40; 4])]));
    assert_eq!(counts("supabase.usage_recent", T - DAY + MIN), Err(Unread::Elsewhere));
    assert_eq!(counts("supabase.usage_recent", T + DAY + MIN), Err(Unread::Elsewhere));
    let newest = counts("supabase.usage_recent", T + 59 * MIN).unwrap();
    assert_eq!(values(&newest, "http.requests", "auth@r2", &[]), some(&[0.0; 58]), "the only visitor came in a minute that still grows");
    let stats = |at| Try::of("supabase.function_stats").cells(T, 60, 58).stats(&[result(&[stat(at, 40, 40, 1.0)])]);
    assert_eq!((stats(T - DAY), stats(T + DAY)), (Err(Unread::Elsewhere), Err(Unread::Elsewhere)));
    assert!(stats(T + 59 * MIN).is_ok());
    assert!(counts("supabase.usage_recent", T - 5 * MIN).is_ok(), "the hour began before the cells");
    let hour = Try::of("supabase.function_stats").cells(T + 23 * MIN, 60, 58).memory(json!({ "stepSec": 3600 })).at(T + 83 * MIN);
    assert!(hour.stats(&[result(&[stat(T, 1, 0, 1.0)])]).is_ok(), "the hour that was going on");
}

#[test]
fn counts_of_five_minutes_are_no_busy_minute_with_four_empty_ones() {
    let ask = |steps: &[i64]| {
        let rows: Vec<Value> = steps.iter().map(|step| usage(T + step * MIN, [50, 0, 0, 0])).collect();
        Try::of("supabase.usage_recent").cells(T, 60, 58).read(&result(&rows))
    };
    for steps in [&[5][..], &[0, 5], &[0, 5, 10, 15]] {
        let found = ask(steps).unwrap();
        assert_eq!(series(&found, "http.requests", "data_api@r2", &[]), None, "by chance or not, nobody knows");
        assert_eq!(places(&found), [NodeKind::SupabaseDataApi]);
    }
    let own = OwnChecks::default().with(T + 5 * MIN);
    let checked = Try { own, ..Try::of("supabase.usage_recent").cells(T, 60, 58) }.read(&result(&[usage(T + 5 * MIN, [1, 1, 0, 0])])).unwrap();
    assert_eq!(values(&checked, "http.requests", "data_api@r2", &[]), some(&[0.0; 58]), "the app itself is nobody");
    assert!(series(&ask(&[0, 5, 11]).unwrap(), "http.requests", "data_api@r2", &[]).is_some());
}

#[test]
fn a_remembered_minute_does_not_make_minutes_of_hours() {
    let ask = |rows: &[i64]| {
        let rows: Vec<Value> = rows.iter().map(|at| stat(T + at * MIN, 6, 0, 1.0)).collect();
        Try::of("supabase.function_stats").cells(T, 60, 180).memory(json!({ "stepSec": 60 })).stats(&[result(&rows)]).unwrap()
    };
    let hours = ask(&[0, 60, 120]);
    let one = series(&hours, "http.requests", EDGE, &[]).unwrap();
    assert_eq!((one.step_sec, one.values.clone()), (3600, some(&[6.0; 3])));
    let two = ask(&[0, 60]);
    let known = |found: &Found| values(found, "http.requests", EDGE, &[]).iter().flatten().count();
    assert_eq!((known(&two), known(&ask(&[0])), known(&ask(&[5]))), (62, 121, 176), "what the rows could reach over is not known");
    assert_eq!(two.memory, json!({ "stepSec": 60 }));
    assert_eq!(known(&ask(&[0, 61])), 180);
}

#[test]
fn all_functions_are_one_place_and_the_time_is_weighted() {
    let question = Try::of("supabase.function_stats").cells(T, 60, 3);
    let found = question.stats(&[result(&[stat(T, 3, 1, 100.0), stat(T + MIN, 1, 0, 100.0)]), result(&[stat(T, 1, 0, 500.0)])]).unwrap();
    assert_eq!(values(&found, "http.requests", EDGE, &[]), some(&[4.0, 1.0, 0.0]));
    assert_eq!(values(&found, "http.server_errors", EDGE, &[]), some(&[1.0, 0.0, 0.0]));
    assert_eq!(values(&found, "http.latency_ms", EDGE, &AVG), [Some(200.0), Some(100.0), None]);
    assert!(has_failures(&found) && found.memory == json!({ "stepSec": 60 }));
}

#[test]
fn the_length_of_a_cell_is_read_from_the_answer() {
    let hours = Try::of("supabase.function_stats").cells(T, 60, 180);
    let found = hours.stats(&[result(&[stat(T, 6, 0, 1.0), stat(T + HOUR, 1, 0, 1.0)])]).unwrap();
    let one = series(&found, "http.requests", EDGE, &[]).unwrap();
    assert_eq!((one.step_sec, one.values.clone()), (3600, some(&[6.0, 1.0, 0.0])));
    let alone = hours.stats(&[result(&[stat(T, 6, 0, 1.0)])]).unwrap();
    let told = values(&alone, "http.requests", EDGE, &[]);
    assert_eq!((told[0], &told[1..60], places(&alone).len()), (Some(6.0), &[None; 59][..], 1), "one row doesn't say how long it lasts");
    assert_eq!(told[60..], some(&[0.0; 120]), "but never longer than an hour");
    let failing = hours.stats(&[result(&[stat(T, 1, 1, 1.0)])]).unwrap();
    assert!(has_failures(&failing), "a function that is called once an hour can fail too");
    let quarters = hours.stats(&[result(&[stat(T, 6, 0, 1.0), stat(T + 15 * MIN, 1, 0, 1.0)])]).unwrap();
    assert_eq!(values(&quarters, "http.requests", EDGE, &[])[1..15], [None; 14], "no zeros inside a quarter of an hour");
    let known = Try::of("supabase.function_stats").cells(T, 60, 3).memory(json!({ "stepSec": 60 }));
    assert_eq!(values(&known.stats(&[result(&[stat(T + MIN, 6, 0, 1.0)])]).unwrap(), "http.requests", EDGE, &[]), some(&[0.0, 6.0, 0.0]));
    assert_eq!(hours.stats(&[result(&[stat(T + 7000, 1, 0, 1.0)])]), Err(Unread::Shape("step")));
}

#[test]
fn functions_nobody_called_have_zeros() {
    let found = Try::of("supabase.function_stats").cells(T, 60, 2).stats(&[result(&[]), result(&[])]).unwrap();
    assert_eq!(values(&found, "http.requests", EDGE, &[]), some(&[0.0, 0.0]));
    assert!(places(&found).is_empty() && !has_failures(&found));
}

#[test]
fn database_errors_are_counted_together_and_by_kind() {
    let row =
        |step: i64, state: Value, name: Value, errors: Value| json!({"minute": T + step * MIN, "sqlstate": state, "constraint_name": name, "errors": errors});
    let rows = [
        row(0, json!("23505"), json!("orders_key"), json!(2)),
        row(0, json!("23505"), json!(null), json!("3")),
        row(1, json!("not a state"), json!(""), json!(1)),
    ];
    let found = Try::of("supabase.logs.db_errors").cells(T, 60, 2).read(&result(&rows)).unwrap();
    let of = |dims: &[(&str, &str)]| values(&found, "db.errors", "database@r2", dims);
    assert_eq!(of(&[]), some(&[5.0, 1.0]));
    assert_eq!(of(&[("sqlstate", "23505"), ("constraint", "orders_key")]), some(&[2.0, 0.0]));
    assert_eq!(of(&[("sqlstate", "23505")]), some(&[3.0, 0.0]));
    assert_eq!(of(&[("sqlstate", "unknown")]), some(&[0.0, 1.0]));
}

#[test]
fn minutes_without_a_row_had_nothing_to_count() {
    let found = Try::of("supabase.logs.auth").cells(T, 60, 3).read(&result(&[json!({"minute": T + MIN, "login_failures": 4, "token_refreshes": 2})])).unwrap();
    assert_eq!(values(&found, "auth.login_failures", "auth@r2", &[]), some(&[0.0, 4.0, 0.0]));
    assert_eq!(values(&found, "auth.token_refreshes", "auth@r2", &[]), some(&[0.0, 2.0, 0.0]));
}

#[test]
fn checks_are_forgotten_when_no_question_reaches_back_to_them() {
    let old = OwnChecks::default().with(T).with(T + 27 * HOUR);
    let counted = |at| old.among("supabase.usage_recent", NodeKind::SupabaseAuth, &[1.0], Cells { from_ms: at, step_sec: 60, count: 1 })[0];
    assert_eq!([counted(T), counted(T + 27 * HOUR)], [0.0, 1.0]);
    let kept: OwnChecks = serde_json::from_value(serde_json::to_value(&old).unwrap()).unwrap();
    assert_eq!(kept, old);
}

#[test]
fn what_a_visitor_typed_is_never_the_name_of_a_constraint() {
    let row = |state: &str, name: &str| json!({"minute": T, "sqlstate": state, "constraint_name": name, "errors": 1});
    let rows = [row("22P02", "orders_key"), row("23505", "alice@example.com"), row("23505", "a b"), row("23505", "orders_key")];
    let ask = Try::of("supabase.logs.db_errors").cells(T, 60, 1);
    let found = ask.read(&json!({ "result": rows })).unwrap();
    let of = |dims: &[(&str, &str)]| values(&found, "db.errors", "database@r2", dims);
    assert_eq!(of(&[("sqlstate", "22P02")]), some(&[1.0]));
    assert_eq!((of(&[("sqlstate", "23505")]), of(&[("sqlstate", "23505"), ("constraint", "orders_key")])), (some(&[2.0]), some(&[1.0])));
    let many: Vec<Value> = (0..500).map(|one| row("23505", &format!("name_{one}"))).collect();
    let found = ask.read(&json!({ "result": many })).unwrap();
    assert!(found.items.len() < 25, "a flood of names is no flood of records");
    assert_eq!(values(&found, "db.errors", "database@r2", &[]), some(&[500.0]));
}
