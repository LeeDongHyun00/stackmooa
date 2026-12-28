use super::*;

const DB: &str = "database@r2";

fn page(idle: f64, busy: f64, disk: f64, commits: f64) -> String {
    format!(
        "# HELP node_cpu_seconds_total Seconds\n# TYPE node_cpu_seconds_total counter\n\
         node_cpu_seconds_total{{cpu=\"0\",mode=\"idle\"}} {idle}\nnode_cpu_seconds_total{{cpu=\"0\",mode=\"user\"}} {busy}\n\
         node_memory_MemAvailable_bytes{{a=\"b, c=\\\"d}}\"}} 2.5e+08\nnode_memory_MemTotal_bytes 1e9 1796083200000\n\
         node_disk_io_time_seconds_total{{device=\"a\"}} {disk}\nnode_disk_io_time_seconds_total{{device=\"b\"}} 5\n\
         pg_stat_database_num_backends{{datname=\"postgres\"}} 12\npg_stat_database_num_backends{{datname=\"other\"}} 3\n\
         max_connections_connection_count 60\npg_stat_database_xact_commit_total{{datname=\"postgres\"}} {commits}\n\
         pg_database_size_bytes{{datname=\"postgres\"}} 1000\nsomething_else NaN\n"
    )
}

fn ask(at: i64, memory: Value, text: &str) -> Found {
    Try::of("supabase.metrics").at(at).memory(memory).text(text).unwrap()
}

#[test]
fn a_first_look_has_no_growth_to_tell() {
    let found = ask(T + 5000, Value::Null, &page(100.0, 10.0, 50.0, 1000.0));
    let of = |metric| values(&found, metric, DB, &[]);
    assert_eq!((of("host.memory_free_ratio"), of("db.connections"), of("db.connection_ratio")), (some(&[0.25]), some(&[15.0]), some(&[0.25])));
    assert_eq!((of("host.cpu_ratio"), of("db.commits"), of("db.pool_waiting")), (vec![], vec![], vec![]), "missing is not zero");
    assert_eq!(start(&found, "db.connections", DB, &[]), Some(T));
}

#[test]
fn growth_is_what_lies_between_two_looks() {
    let first = ask(T, Value::Null, &page(100.0, 10.0, 50.0, 1000.0));
    let next = ask(T + 2 * MIN, first.memory, &page(190.0, 40.0, 80.0, 1030.0));
    let of = |metric| values(&next, metric, DB, &[]);
    assert_eq!((of("host.cpu_ratio"), of("host.io_busy_ratio")), (some(&[0.25]), some(&[0.25])));
    assert_eq!((of("db.commits"), start(&next, "db.commits", DB, &[])), (some(&[15.0, 15.0]), Some(T)), "spread over both minutes");
}

#[test]
fn a_busy_disk_is_as_busy_as_the_time_that_really_passed() {
    let first = ask(T + 59_500, Value::Null, &page(100.0, 10.0, 50.0, 1000.0));
    let next = ask(T + 2 * MIN + 500, first.memory, &page(150.0, 21.0, 107.95, 1061.0));
    let busy = values(&next, "host.io_busy_ratio", DB, &[])[0].unwrap();
    let commits = values(&next, "db.commits", DB, &[]);
    assert!((busy - 0.95).abs() < 0.001 && commits.iter().flatten().all(|each| (each - 60.0).abs() < 0.001), "{busy} {commits:?}");
}

#[test]
fn a_second_look_right_after_the_first_loses_nothing() {
    let first = ask(T, Value::Null, &page(100.0, 10.0, 50.0, 1000.0));
    let soon = ask(T + 10_000, first.memory.clone(), &page(109.0, 11.0, 51.0, 1010.0));
    assert_eq!((series(&soon, "db.commits", DB, &[]), &soon.memory), (None, &first.memory));
    let again = ask(T + 10_000, first.memory.clone(), &page(1.0, 1.0, 1.0, 1.0));
    assert_ne!(again.memory, first.memory, "but a machine that started again begins anew");
    assert!(!first.memory.to_string().contains("postgres"), "labels can name the project");
}

#[test]
fn a_machine_that_started_again_or_a_long_pause_is_no_growth() {
    let first = ask(T, Value::Null, &page(100.0, 10.0, 50.0, 1000.0));
    for (at, text) in [(T + MIN, page(3.0, 1.0, 1.0, 5.0)), (T + 6 * MIN, page(190.0, 40.0, 80.0, 1030.0)), (T, page(190.0, 40.0, 80.0, 1030.0))] {
        let next = ask(at, first.memory.clone(), &text);
        assert!(series(&next, "host.cpu_ratio", DB, &[]).is_none() && series(&next, "db.commits", DB, &[]).is_none());
        assert_ne!(next.memory, Value::Null);
    }
}

#[test]
fn a_page_without_any_known_line_is_another_shape() {
    for text in ["", "<html></html>", "unknown_metric 5\n"] {
        assert_eq!(Try::of("supabase.metrics").text(text), Err(Unread::Shape("metrics")), "{text}");
    }
}

/// What a look after `minutes` says, with the counter of written rows at `inserted`
fn counted(memory: Value, minutes: i64, inserted: &str) -> Value {
    let text = format!("{}{inserted}", page(100.0 + 50.0 * f64::from(i32::try_from(minutes).unwrap()), 10.0, 50.0, 1000.0));
    ask(T + minutes * MIN, memory, &text).memory
}

#[test]
fn the_counter_of_written_rows_tells_when_it_rose() {
    let at = |count: u32| format!("pg_stat_database_tup_inserted_total{{datname=\"postgres\"}} {count}\n");
    let first = counted(Value::Null, 0, &at(500));
    assert_eq!(written(&first), Written { since_ms: Some(T), rises: vec![] }, "a first look has nothing to compare with");
    let still = counted(first.clone(), 1, &at(500));
    assert_eq!(written(&still), written(&first));
    let more = counted(still, 200, &at(501));
    assert_eq!(written(&more), Written { since_ms: Some(T), rises: vec![(T + MIN, T + 200 * MIN)] }, "also if the app was off in between");
    let fallen = counted(more, 201, &at(3));
    assert_eq!(written(&fallen), Written { since_ms: Some(T + 201 * MIN), rises: vec![(T + MIN, T + 200 * MIN)] }, "a fall is a new beginning and no rise");
    let gone = counted(fallen, 202, "");
    assert_eq!(written(&gone).since_ms, None, "without the counter nothing is known");
    assert_eq!(written(&counted(gone, 203, &at(9))).since_ms, Some(T + 203 * MIN));

    let many = (1..=12).fold(counted(Value::Null, 0, &at(0)), |memory, minute| counted(memory, minute, &at(u32::try_from(minute).unwrap())));
    let five = |from: i64| (T + from * MIN, T + (from + 5).min(12) * MIN);
    assert_eq!(written(&many).rises, [five(0), five(5), five(10)], "a busy database fills no list with minutes");
    let later = counted(many, 31 * 60, &at(99));
    assert_eq!(written(&later).rises, [(T + 12 * MIN, T + 31 * 60 * MIN)], "those of the day before are forgotten");
}
