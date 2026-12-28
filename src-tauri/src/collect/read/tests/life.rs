//! What people did. No line here is a real one: the log that was looked into had none of these but the calls of functions.

use serde_json::json;

use super::super::life::{Kind, Life, is_name};
use super::*;

const LIFE: &str = "supabase.logs.life";

/// One row as the question gives it: how many in which minute after T
fn row(kind: &str, name: &str, people: u32, cells: &[(i64, u32)]) -> Value {
    let steps: serde_json::Map<String, Value> = cells.iter().map(|(minute, count)| (((T + minute * MIN) / 1000).to_string(), json!(count))).collect();
    let newest = T + cells.iter().map(|(minute, _)| minute).max().unwrap() * MIN + 7000;
    let last = items::time(newest).unwrap().0;
    let total: u32 = cells.iter().map(|(_, count)| count).sum();
    let people_last = if people > 0 { newest / 1000 } else { 0 };
    json!({"kind": kind, "name": name, "total": total, "last": last, "people": people, "people_last": people_last, "cells": steps})
}

/// Asks about `count` minutes from the minute `from` on.
fn look(memory: Value, (from, count): (i64, usize), rows: &[Value]) -> Life {
    let found = Try::of(LIFE).at(T + (from + 1) * MIN + i64::try_from(count).unwrap() * MIN).cells(T + from * MIN, 60, count).memory(memory);
    let found = found.read(&json!({ "result": rows })).unwrap();
    assert!(found.items.is_empty(), "nothing leaves the memory of this collector");
    serde_json::from_value(found.memory).unwrap()
}

fn cells(life: &Life, kind: Kind, name: &str) -> Vec<(i64, u32)> {
    let act = life.acts.iter().find(|act| act.kind == kind && act.name == name);
    act.map(|act| act.cells.iter().map(|(at, count)| ((at - T) / MIN, *count)).collect()).unwrap_or_default()
}

fn json_of(life: &Life) -> Value {
    serde_json::to_value(life).unwrap()
}

#[test]
fn minutes_that_are_asked_about_again_count_once() {
    let first = look(Value::Null, (0, 30), &[row("saved", "주문", 1, &[(3, 2), (29, 1)]), row("sign_in", "password", 1, &[(4, 1)])]);
    let next = look(json_of(&first), (25, 10), &[row("saved", "주문", 2, &[(29, 3), (33, 1)])]);
    assert_eq!(cells(&next, Kind::Saved, "주문"), [(3, 2), (29, 3), (33, 1)], "a line that came late is there now, and none twice");
    assert_eq!(cells(&next, Kind::SignIn, "password"), [(4, 1)]);
    assert_eq!(next.acts[0].last_ms, T + 33 * MIN + 7000);
    let past = look(json_of(&next), (-60, 60), &[row("saved", "주문", 1, &[(-10, 5)])]);
    assert_eq!(past.acts[0].last_ms, T + 33 * MIN + 7000, "reading the past doesn't make the last one older");
}

#[test]
fn a_code_by_sms_is_no_new_account() {
    let life = look(
        Value::Null,
        (0, 30),
        &[row("new_account", "phone", 0, &[(1, 3)]), row("new_account", "", 0, &[(2, 1)]), row("new_account", "by_admin", 0, &[(2, 1)])],
    );
    let names: Vec<&str> = life.acts.iter().map(|act| act.name.as_str()).collect();
    assert_eq!(names, ["", "by_admin"]);
    assert!(look(Value::Null, (0, 30), &[row("new_account", "phone", 0, &[(1, 3)])]).acts.is_empty(), "and it is no wrong answer either");
}

#[test]
fn a_name_that_could_be_an_id_or_an_address_never_gets_in() {
    let long = "a".repeat(64);
    let rows: Vec<Value> = ["kim@shop.example", "0b7e0c1e-52b1", "x_123456", "a/b", "a.b", &long].map(|name| row("saved", name, 1, &[(1, 1)])).into();
    let life = look(Value::Null, (0, 30), &rows);
    assert_eq!(cells(&life, Kind::Saved, "(other)"), [(1, 6)], "they are counted together");
    assert!(life.acts.len() == 1 && life.pick.is_none());
    assert!(["orders", "주문", "order items", "_a1", "Order-Items", "a_2026"].iter().all(|name| is_name(name)));
    assert!(["", "1a", " a", "-a", "(other)", "a\nb", "deadbeef-a", "a,b", "a:b"].iter().all(|name| !is_name(name)));
    let hidden = [
        "kim010-1234-5678",
        "t 010 1234 5678",
        "０１０１２３４",
        "kim＠shop",
        "user_3f9a1c7e5b2d4a8f9c0e1d2b",
        "orders\u{202e}gpj",
        "a\u{200b}b",
        "AB12CD34-5",
    ];
    assert!(hidden.iter().all(|name| !is_name(name)));
    assert!(["orders_2026_12", "facade_defaced", "v2 orders 2026"].iter().all(|name| is_name(name)));
    assert_eq!(look(Value::Null, (0, 30), &[row("sign_in", "kim", 1, &[(1, 1)])]).acts[0].name, "(other)", "only the names we give ourselves");
}

#[test]
fn as_many_rows_as_there_can_be_mean_that_some_are_missing() {
    let first = look(Value::Null, (0, 30), &[row("saved", "orders", 1, &[(27, 4)])]);
    assert_eq!(first.cut_to_ms, None);
    let rows: Vec<Value> = (0..200).map(|index| row("called", &format!("f{index}"), 1, &[(31, 1)])).collect();
    let next = look(json_of(&first), (25, 10), &rows);
    assert_eq!((next.cut_to_ms, next.acts.len()), (Some(T + 35 * MIN), 201));
    assert_eq!(cells(&next, Kind::Saved, "orders"), [(27, 4)], "what the list has no room for is not gone");
    assert_eq!(look(json_of(&first), (25, 10), &rows[..199]).cut_to_ms, None);
    let all: Vec<Value> = (0..1000).map(|index| row("called", &format!("f{index}"), 1, &[(31, 1)])).collect();
    assert_eq!(look(Value::Null, (25, 10), &all).cut_to_ms, Some(T + 35 * MIN), "also where the server cuts");
}

#[test]
fn an_answer_in_another_shape_is_no_quiet_day() {
    let ask = Try::of(LIFE).cells(T, 60, 30);
    let good = row("saved", "orders", 1, &[(1, 1)]);
    assert!(ask.read(&json!({ "result": [good.clone()] })).is_ok() && ask.read(&json!({"result": []})).is_ok());
    for name in ["kind", "name", "cells", "last", "people", "people_last"] {
        let mut wrong = good.clone();
        wrong.as_object_mut().unwrap().remove(name);
        assert!(matches!(ask.read(&json!({ "result": [wrong] })), Err(Unread::Shape(_))), "{name}");
    }
    assert_eq!(ask.read(&json!({ "result": [row("saved", "orders", 1, &[(90, 1)])] })), Err(Unread::Elsewhere));
}

/// A day of saves in the steps `every` minutes apart
fn all_day(every: i64) -> Vec<(i64, u32)> {
    (0..1435 / every).map(|index| (index * every, 1)).collect()
}

fn pick(rows: &[Value]) -> Option<String> {
    look(Value::Null, (0, 1435), rows).pick.map(|pick| pick.name)
}

#[test]
fn the_table_most_people_save_into_is_shown() {
    let (orders, notes) = (row("saved", "orders", 3, &[(100, 3)]), row("saved", "notes", 2, &[(5, 1), (200, 90)]));
    assert_eq!(pick(&[orders.clone(), notes.clone()]).as_deref(), Some("orders"), "not the one with the most saves");
    let later = row("saved", "carts", 3, &[(300, 3)]);
    assert_eq!(pick(&[orders.clone(), later]).as_deref(), Some("carts"), "of two the one that was used last");
    for other in ["order_events", "auditLog", "sessions", "page cache"] {
        assert_eq!(pick(&[orders.clone(), row("saved", other, 9, &[(300, 9)])]).as_deref(), Some("orders"), "{other}");
    }
    assert_eq!(pick(&[orders.clone(), row("saved", "beats", 9, &all_day(5))]).as_deref(), Some("orders"), "written by a clock");
    assert_eq!(pick(&[row("saved", "imports", 0, &[(1, 5)])]), None, "only a server wrote it");
    assert_eq!(pick(&[row("called", "save", 5, &[(1, 5)]), row("changed", "orders", 5, &[(1, 5)])]), None, "nothing was saved into a table");
}

#[test]
fn a_table_that_is_written_beside_others_is_not_shown() {
    let (orders, notes) = (row("saved", "orders", 2, &[(10, 1), (20, 1), (30, 1)]), row("saved", "notes", 1, &[(50, 1), (60, 1), (70, 1)]));
    let beside = row("saved", "history", 9, &[(10, 1), (20, 1), (30, 1), (50, 1), (60, 1), (70, 1)]);
    assert_eq!(pick(&[orders.clone(), notes, beside.clone()]).as_deref(), Some("orders"));
    assert_eq!(pick(&[orders, beside]).as_deref(), Some("history"), "one other alone says little");
}

#[test]
fn the_choice_stands_for_days() {
    let day = |memory, at, rows: &[Value]| look(memory, (at, 1435), rows);
    let first = day(Value::Null, 0, &[row("saved", "orders", 1, &[(100, 1)])]);
    let next = day(json_of(&first), 1440, &[row("saved", "notes", 9, &[(1500, 1)])]);
    assert_eq!(next.pick.as_ref().unwrap().name, "orders");
    let quiet = day(json_of(&next), 4 * 1440, &[]);
    assert_eq!(quiet.pick.as_ref().unwrap().name, "orders", "a quiet day is no reason to choose another one");
    let later = day(json_of(&next), 4 * 1440, &[row("saved", "notes", 9, &[(4 * 1440 + 5, 1)])]);
    assert_eq!(later.pick.unwrap().name, "notes");
    let part = Try { is_whole: false, ..Try::of(LIFE).cells(T, 60, 30) }.read(&json!({"result": [row("saved", "orders", 1, &[(1, 1)])]})).unwrap();
    assert_eq!(part.memory["pick"], Value::Null, "nothing is chosen before a day is known");
}

#[test]
fn what_is_old_is_forgotten() {
    let first = look(Value::Null, (0, 30), &[row("saved", "orders", 1, &[(1, 1)])]);
    let later = look(json_of(&first), (2 * 1440, 30), &[]);
    assert_eq!((later.acts[0].cells.len(), later.acts[0].last_ms), (0, T + MIN + 7000), "when it was last stays known");
    assert!(look(json_of(&later), (31 * 1440, 30), &[]).acts.is_empty());
}

#[test]
fn a_flood_of_names_fills_nothing_up() {
    let rows = |from: usize, count: usize| (from..from + count).map(|index| row("called", &format!("f{index}"), 1, &[(1, 1)])).collect::<Vec<_>>();
    let ask = Try::of(LIFE).cells(T, 60, 30);
    assert!(matches!(ask.read(&json!({ "result": rows(0, 1001) })), Err(Unread::Shape(_))));
    let life = (0..4).fold(Life::default(), |life, part| look(json_of(&life), (0, 30), &rows(part * 200, 200)));
    assert_eq!((life.acts.len(), life.cut_to_ms), (500, Some(T + 30 * MIN)));
}

#[test]
fn what_there_is_no_room_for_is_said_to_be_missing() {
    let rows = |kind: &str, part: usize| (0..100).map(|index| row(kind, &format!("f{part}x{index}"), 1, &[(20, 1)])).collect::<Vec<_>>();
    let saved = look(Value::Null, (0, 30), &[row("saved", "orders", 1, &[(1, 1)])]);
    let full = |kind: &str| (0..5).fold(saved.clone(), |life, part| look(json_of(&life), (15 + i64::try_from(part).unwrap(), 10), &rows(kind, part)));
    let calls = full("called");
    assert_eq!((calls.acts.len(), cells(&calls, Kind::Saved, "orders")), (500, vec![(1, 1)]), "a call makes room for a save");
    assert_eq!(calls.cut_to_ms, Some(T + 20 * MIN + 7001));
    let changes = full("changed");
    assert_eq!((changes.acts.len(), changes.cut_to_ms), (500, Some(T + MIN + 7001)));
    assert!(cells(&changes, Kind::Saved, "orders").is_empty());
}

#[test]
fn minutes_that_will_be_asked_about_again_stay_minutes() {
    let first = look(Value::Null, (0, 30), &[row("saved", "orders", 1, &[(1, 2), (3, 1), (7, 4), (12, 1)])]);
    let ask = Try { open: vec![(T + 8 * MIN, T + 10 * MIN)], ..Try::of(LIFE).at(T + 90 * MIN).cells(T + 85 * MIN, 60, 5).memory(json_of(&first)) };
    let later: Life = serde_json::from_value(ask.read(&json!({"result": []})).unwrap().memory).unwrap();
    assert_eq!(cells(&later, Kind::Saved, "orders"), [(0, 3), (7, 4), (10, 1)], "the step from 5 to 10 is still open in part");
}

#[test]
fn a_server_after_midnight_is_no_person_although_one_answer_holds_both() {
    let mut both = row("saved", "orders", 1, &[(1430, 1), (1445, 3)]);
    both["people_last"] = json!((T + 1430 * MIN) / 1000);
    let life = look(Value::Null, (1420, 30), &[both]);
    let midnight = T + 1440 * MIN;
    assert_eq!(life.acts[0].last_ms, T + 1445 * MIN + 7000);
    assert!(life.acts[0].is_by_server(midnight) && !life.acts[0].is_by_server(T), "today only the server, and on the whole a person too");
}

#[test]
fn a_table_only_a_server_writes_to_now_says_so_although_a_person_did_before() {
    let first = look(Value::Null, (0, 30), &[row("saved", "orders", 1, &[(1, 1)])]);
    let later = look(json_of(&first), (2 * 1440, 30), &[row("saved", "orders", 0, &[(2 * 1440 + 5, 1)])]);
    let is_by_server = |life: &Life, day: i64| life.acts[0].is_by_server(T + day * 1440 * MIN);
    assert!(!is_by_server(&first, 0) && is_by_server(&later, 2), "today only a server did");
    assert!(is_by_server(&later, 3) && !is_by_server(&later, 0), "without one today the day before the last one counts");
}

#[test]
fn old_minutes_become_steps_and_no_count_is_lost() {
    let first = look(Value::Null, (0, 30), &[row("saved", "orders", 1, &[(1, 2), (3, 1), (7, 4)])]);
    let later = look(json_of(&first), (85, 5), &[row("saved", "orders", 1, &[(86, 1)])]);
    assert_eq!(cells(&later, Kind::Saved, "orders"), [(0, 3), (5, 4), (86, 1)]);
    let past = look(json_of(&later), (0, 30), &[row("saved", "orders", 1, &[(0, 3), (5, 5)])]);
    assert_eq!(cells(&past, Kind::Saved, "orders"), [(0, 3), (5, 5), (86, 1)], "asked again in longer steps they count once too");
}
