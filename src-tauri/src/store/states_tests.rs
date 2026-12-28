//! What is remembered between two judgements: written as a whole, and not lost with a full disk. How it reads back is compared with
//! the model in rules/model.rs.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;

use super::convert::{DAY, HOUR, MINUTE, iso};
use super::take_in_tests::{NOON, SERVICE, add_service, batch, count, new_store, query, requests};
use super::trouble_tests::{make_room, many};
use super::{Ack, Entry, Judged, Lost, Remembered, Step, Store, StoreError, Told, Unread};
use crate::contracts::common::{ItemId, Message, Severity, StatusReason, TargetId, Verdict};
use crate::contracts::screen::Finding;
use crate::testing::TempDir;

const LOST: &str = "a-6.no-data|vercel@r1";
const FAILING: &str = "a-10.failing-now|functions@r1";
const GROUPED: &str = "sb-2.advice|supabase@r2|a name | with a line";
const WITHOUT_A_NAME: &str = "sb-2.advice|supabase@r2|";

fn entry(at: i64) -> Entry {
    Entry {
        verdict: Verdict::Unavailable,
        reason: Some(StatusReason::NetworkDown),
        at,
        measure: Some(0.25),
        pending: BTreeMap::from([(Severity::Critical, at - MINUTE)]),
        clear_since: None,
        finding: None,
        led_over: BTreeSet::from([LOST.to_owned()]),
        about: vec![Lost { item_id: ItemId::Db5, target: TargetId("database".to_owned()), since: Some(at - MINUTE), failed_at: None }],
    }
}

fn remember(store: &Store, service: &str, at: i64, ids: &[&str], answered: &[&str]) {
    let after = Judged {
        states: ids.iter().map(|id| ((*id).to_owned(), entry(at))).collect(),
        acks: answered.iter().map(|id| ((*id).to_owned(), Ack { at, severity: Severity::Critical, measure: None })).collect(),
        ..Judged::default()
    };
    store.judge(service, at, |_, _| Ok((after, ()))).unwrap();
}

fn known(store: &Store, service: &str) -> Remembered {
    store.read(|view| view.remembered(service)).unwrap()
}

#[test]
fn a_judgement_replaces_the_one_before_and_leaves_other_services_alone() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    add_service(&store, "other");
    remember(&store, "other", NOON, &[LOST], &[LOST]);
    remember(&store, SERVICE, NOON, &[LOST, FAILING, GROUPED, WITHOUT_A_NAME], &[LOST]);
    remember(&store, SERVICE, NOON + MINUTE, &[FAILING, GROUPED, WITHOUT_A_NAME], &[]);
    let mine = known(&store, SERVICE);
    assert_eq!(mine.states, [FAILING, GROUPED, WITHOUT_A_NAME].map(|id| (id.to_owned(), entry(NOON + MINUTE))).into());
    assert!(mine.acks.is_empty());
    assert_eq!((known(&store, "other").states.len(), known(&store, "other").acks.len()), (1, 1));
}

#[test]
fn a_judgement_that_fails_halfway_changes_nothing() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    remember(&store, SERVICE, NOON, &[LOST], &[LOST]);
    let before = known(&store, SERVICE);
    // The states before it are written by then.
    let sql = "CREATE TRIGGER refuse BEFORE INSERT ON finding_ack BEGIN SELECT RAISE(ABORT, 'refused'); END";
    store.with(|connection| Ok(connection.execute_batch(sql)?)).unwrap();
    let after = Judged {
        states: BTreeMap::from([(FAILING.to_owned(), entry(NOON + MINUTE))]),
        acks: BTreeMap::from([(FAILING.to_owned(), Ack { at: NOON, severity: Severity::Warning, measure: None })]),
        ..Judged::default()
    };
    assert!(store.judge(SERVICE, NOON + MINUTE, |_, _| Ok((after, ()))).is_err());
    assert_eq!(known(&store, SERVICE), before);
    assert!(store.judge(SERVICE, NOON, |_, _| Err::<(Judged, ()), _>(StoreError::Full)).is_err());
    assert_eq!(known(&store, SERVICE), before);
}

/// How long something has lasted, and what the user answered, must not start again because the disk was full for a while.
#[test]
fn what_was_judged_while_the_disk_was_full_is_there_later() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    add_service(&store, "removed");
    remember(&store, "removed", NOON, &[LOST], &[LOST]);
    remember(&store, SERVICE, NOON, &[LOST, FAILING], &[LOST]);
    store.fill_up();
    assert!(store.take_in(many(NOON, 1.0), NOON).unwrap().is_waiting);
    remember(&store, SERVICE, NOON + MINUTE, &[FAILING, GROUPED], &[FAILING]);
    remember(&store, "removed", NOON + MINUTE, &[FAILING], &[FAILING]);
    let expected = known(&store, SERVICE);
    assert_eq!(expected.states.keys().collect::<Vec<_>>(), [FAILING, GROUPED]);

    make_room(&store);
    store.with(|connection| Ok(connection.execute("DELETE FROM service WHERE id = 'removed'", [])?)).unwrap();
    store.alive(NOON + 5 * MINUTE).unwrap();
    assert_eq!(store.waiting_since(), None);
    assert_eq!(known(&store, SERVICE), expected);
    assert_eq!((count(&store, "rule_state"), count(&store, "finding_ack")), (2, 1), "nothing of the service that was removed");
    drop(store);
    let store = Store::open(&dir.path().join("stackmooa.db")).unwrap();
    assert_eq!(known(&store, SERVICE), expected);
    // The disk is the one that counts again.
    store.take_in(many(NOON, 2.0), NOON).unwrap();
    remember(&store, SERVICE, NOON + 6 * MINUTE, &[LOST], &[]);
    assert_eq!(count(&store, "rule_state"), 1);
}

fn step(at: i64) -> Step {
    let title = Message { key: "rule.a.title".to_owned(), params: None };
    Step { at: iso(at).unwrap(), severity: Severity::Warning, title: title.clone(), worst: Told { title, evidence: Vec::new() } }
}

fn unread(from: i64, to: Option<i64>) -> Unread {
    Unread { target: "functions@r1".to_owned(), from, to }
}

#[test]
fn times_nobody_could_read_are_replaced_and_belong_to_one_service() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    add_service(&store, "other");
    let write = |service: &str, unread: Vec<Unread>| store.judge(service, NOON, |_, _| Ok((Judged { unread, ..Judged::default() }, ()))).unwrap();
    write("other", vec![unread(NOON, None)]);
    write(SERVICE, vec![unread(NOON - 9 * MINUTE, Some(NOON - 5 * MINUTE)), unread(NOON, None)]);
    write(SERVICE, vec![unread(NOON, Some(NOON + MINUTE))]);
    assert_eq!(known(&store, SERVICE).unread, [unread(NOON, Some(NOON + MINUTE))]);
    assert_eq!(known(&store, "other").unread, [unread(NOON, None)]);
}

#[test]
fn the_steps_of_a_problem_are_kept_with_the_problem_they_belong_to() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let finding = |opened: i64| {
        let (time, plain) = (iso(opened).unwrap(), json!({ "key": "rule.a.title" }));
        let value = json!({ "id": FAILING, "ruleId": "a-10.failing-now", "source": "AP-4", "nature": "incident", "severity": "warning", "peakSeverity": "warning",
            "confidence": "confirmed", "status": "open", "targets": ["functions@r1"], "title": plain, "recovery": null, "impact": plain, "doubt": null, "evidence": [],
            "docs": [], "question": null, "relatedEventIds": [], "startedAt": time, "beganAt": null, "updatedAt": time, "resolvedAt": null, "foldedAt": null,
            "unconfirmedSince": null, "acknowledgedAt": null, "reopened": 0 });
        serde_json::from_value::<Finding>(value).unwrap()
    };
    let write = |opened: i64, steps: Vec<Step>| {
        let states = BTreeMap::from([(FAILING.to_owned(), Entry { finding: Some(finding(opened)), ..entry(opened) })]);
        let after = Judged { states, steps: BTreeMap::from([((FAILING.to_owned(), opened), steps)]), ..Judged::default() };
        store.judge(SERVICE, opened, |_, _| Ok((after, ()))).unwrap();
    };
    write(NOON, vec![step(NOON)]);
    write(NOON, vec![step(NOON), step(NOON + MINUTE)]);
    assert_eq!(known(&store, SERVICE).steps, BTreeMap::from([((FAILING.to_owned(), NOON), vec![step(NOON), step(NOON + MINUTE)])]));
    // The same problem again: the first one keeps its steps in the table, and they are not told as those of the new one.
    write(NOON + HOUR, vec![step(NOON + HOUR)]);
    assert_eq!(known(&store, SERVICE).steps, BTreeMap::from([((FAILING.to_owned(), NOON + HOUR), vec![step(NOON + HOUR)])]));
    assert_eq!(count(&store, "finding WHERE steps_json <> '[]'"), 2);
}

#[test]
fn a_short_restart_is_no_break_and_a_long_one_is() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let since = |now: i64| store.read(|view| view.running_since(now)).unwrap();
    assert_eq!(since(NOON), None);
    for minute in [0, 1, 2, 5, 6, 30, 31] {
        store.alive(NOON + minute * MINUTE).unwrap();
    }
    assert_eq!(since(NOON + 6 * MINUTE), Some(NOON));
    assert_eq!(since(NOON + 31 * MINUTE), Some(NOON + 30 * MINUTE));
}

#[test]
fn stretches_that_were_read_join_and_a_longer_cell_counts_only_if_asked_for() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let minutes = [Some(1.0), Some(1.0), None, None, Some(1.0)];
    store.take_in(batch(NOON, json!([requests(NOON - 5 * MINUTE, 60, &minutes), requests(NOON - 2 * HOUR, 3600, &[Some(9.0)])])), NOON).unwrap();
    let spans = |longest: i64| store.read(|view| view.read_spans(SERVICE, &query(), longest, NOON - 90 * MINUTE, NOON)).unwrap();
    let fine = [(NOON - 5 * MINUTE, NOON - 3 * MINUTE), (NOON - MINUTE, NOON)];
    assert_eq!(spans(5 * MINUTE), fine);
    assert_eq!(spans(HOUR), [&[(NOON - 2 * HOUR, NOON - HOUR)][..], &fine].concat());
}

#[test]
fn only_earlier_days_with_this_half_hour_count_as_seen() {
    let dir = TempDir::new();
    let store = new_store(&dir);
    let half_hour = |at: i64| requests(at, 1800, &[Some(4.0)]);
    let items = [half_hour(NOON - 2 * DAY), half_hour(NOON - DAY), half_hour(NOON - DAY - 6 * HOUR), half_hour(NOON - 30 * MINUTE)];
    store.take_in(batch(NOON, json!(items)), NOON).unwrap();
    let days = |now: i64| store.read(|view| view.days_seen(SERVICE, &query().metric, &query().target, now)).unwrap();
    assert_eq!(days(NOON), 2);
    assert_eq!(days(NOON - 6 * HOUR), 1);
    assert_eq!(days(NOON + 5 * HOUR), 0);
}
