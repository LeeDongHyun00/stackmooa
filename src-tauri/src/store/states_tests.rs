//! What is remembered between two judgements: written as a whole, and not lost with a full disk. How it reads back is compared with
//! the model in rules/model.rs.

use std::collections::{BTreeMap, BTreeSet};

use super::convert::MINUTE;
use super::take_in_tests::{NOON, SERVICE, add_service, count, new_store};
use super::trouble_tests::{make_room, many};
use super::{Ack, Entry, Judged, Remembered, Store, StoreError};
use crate::contracts::common::{Severity, StatusReason, Verdict};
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
    }
}

fn remember(store: &Store, service: &str, at: i64, ids: &[&str], answered: &[&str]) {
    let after = Judged {
        states: ids.iter().map(|id| ((*id).to_owned(), entry(at))).collect(),
        acks: answered.iter().map(|id| ((*id).to_owned(), Ack { at, severity: Severity::Critical, measure: None })).collect(),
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
