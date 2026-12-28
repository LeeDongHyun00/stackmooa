//! From the question about what people did to what the window gets. The answers are made up.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Value, json};

use super::life::today;
use super::picture::midnight_before;
use super::tests::{SERVICE, START, World, miss, say};
use super::*;
use crate::budget::Share;
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{ConnectionStatus, ExpirySource, LifeKind, SavesToday, ServiceSettings, SignsOfLife};
use crate::store::{NewProject, StoredConnection, iso, millis};

const LIFE: &str = "supabase.logs.life";
const DAY_MS: i64 = 24 * HOUR_MS;

/// Something that happened once: when, which kind, and on what
type Act = (i64, &'static str, &'static str);

/// What the log holds and what the counter of written rows says. A test can change both while the app runs.
#[derive(Clone, Default)]
struct Service {
    acts: Rc<RefCell<Vec<Act>>>,
    inserted: Rc<RefCell<Option<u32>>>,
    /// When a token was refreshed
    refreshes: Rc<RefCell<Vec<i64>>>,
}

impl Service {
    fn of(acts: &[Act]) -> Self {
        Self { acts: Rc::new(RefCell::new(acts.to_vec())), ..Self::default() }
    }

    fn counts(&self, inserted: u32) {
        *self.inserted.borrow_mut() = Some(inserted);
    }

    fn world(&self) -> World {
        let service = self.clone();
        World::new(move |order, _| match order.question.collector.id.as_str() {
            LIFE => say(&json!({ "result": service.rows(order) })),
            "supabase.logs.auth" => say(&json!({ "result": service.refreshed(order) })),
            "supabase.metrics" => service.page(),
            _ => None,
        })
    }

    /// The rows as the question groups them: one for each kind and name, with its steps in a map
    fn rows(&self, order: &Order) -> Vec<Value> {
        let span = order.question.span.unwrap();
        let acts = self.acts.borrow();
        let within: Vec<&Act> = acts.iter().filter(|(at, _, _)| (span.start_ms..span.end_ms).contains(at)).collect();
        let mut names: Vec<(&str, &str)> = within.iter().map(|(_, kind, name)| (*kind, *name)).collect();
        names.sort_unstable();
        names.dedup();
        let row = |(kind, name): (&str, &str)| {
            let times: Vec<i64> = within.iter().filter(|act| (act.1, act.2) == (kind, name)).map(|act| act.0).collect();
            let step = i64::from(span.step_sec);
            let cells = times.iter().fold(serde_json::Map::new(), |mut all, at| {
                let cell = all.entry((at / 1000 / step * step).to_string()).or_insert(json!(0));
                *cell = json!(cell.as_u64().unwrap() + 1);
                all
            });
            let last = iso(*times.iter().max().unwrap()).unwrap().0;
            json!({"kind": kind, "name": name, "total": times.len(), "last": last, "people": 1, "by_person": times.len(), "by_visitor": 0, "by_server": 0, "cells": cells})
        };
        names.into_iter().map(row).collect()
    }

    fn refreshed(&self, order: &Order) -> Vec<Value> {
        let span = order.question.span.unwrap();
        let step = i64::from(span.step_sec) * 1000;
        let refreshes = self.refreshes.borrow();
        let within = refreshes.iter().filter(|at| (span.start_ms..span.end_ms).contains(at));
        within.map(|at| json!({"minute": iso(at.div_euclid(step) * step).unwrap().0, "login_failures": 0, "token_refreshes": 1})).collect()
    }

    fn page(&self) -> Option<Result<Vec<Vec<u8>>, Missed>> {
        let inserted = self.inserted.borrow().map(|count| format!("pg_stat_database_tup_inserted_total{{datname=\"postgres\"}} {count}\n"));
        let page = format!("node_memory_MemAvailable_bytes 5\nnode_memory_MemTotal_bytes 10\n{}", inserted.unwrap_or_default());
        Some(Ok(vec![page.into_bytes()]))
    }
}

/// What the window gets
fn signs(world: &World, day_start: i64) -> SignsOfLife {
    today(&world.store, SERVICE, world.time(), day_start).unwrap().unwrap()
}

fn count(signs: &SignsOfLife, kind: LifeKind, name: &str) -> Option<u32> {
    signs.acts.iter().find(|act| act.kind == kind && act.name == name).and_then(|act| act.count)
}

#[test]
fn a_day_is_read_once_and_then_only_what_is_new() {
    let (night, morning) = (START - 12 * HOUR_MS, START - 6 * HOUR_MS);
    let service = Service::of(&[
        (night, "saved", "주문"),
        (morning, "saved", "주문"),
        (morning, "sign_in", "password"),
        (morning, "new_account", ""),
        (morning, "upload", ""),
    ]);
    let mut world = service.world();
    world.runs(20 * MINUTE_MS);
    let new = world.now.wall_ms;
    service.acts.borrow_mut().push((new, "saved", "주문"));
    world.runs(10 * MINUTE_MS);
    let signs = signs(&world, START - 8 * HOUR_MS);
    assert_eq!((&signs.saves, signs.is_whole, signs.some_missing), (&SavesToday::Seen, true, false));
    assert_eq!(count(&signs, LifeKind::Saved, "주문"), Some(2), "the one before midnight belongs to yesterday");
    let saved = &signs.acts[0];
    assert_eq!((millis(&saved.last_at), saved.steps.len()), (Some(new), 2));
    assert!(
        [(LifeKind::SignIn, "password"), (LifeKind::NewAccount, ""), (LifeKind::Upload, "")].iter().all(|(kind, name)| count(&signs, *kind, name) == Some(1))
    );
    assert_eq!(signs.table.as_ref().map(|table| (table.name.as_str(), table.is_chosen)), Some(("주문", false)));

    let spans: Vec<i64> = world.asked.iter().filter(|(id, _, _)| id == LIFE).map(|(_, _, span)| span.unwrap()).map(|(from, to)| to - from).collect();
    let long: Vec<i64> = spans.iter().copied().filter(|span| *span > HOUR_MS).collect();
    assert!(long.len() == 4 && (23 * HOUR_MS..DAY_MS).contains(&long.iter().sum()), "the whole day once, in four parts: {spans:?}");
    assert!((8..=11).contains(&spans.len()), "and then every five minutes: {spans:?}");
}

#[test]
fn the_questions_that_find_trouble_go_first() {
    let mut world = Service::default().world();
    let mut is_first_edge_answered = false;
    for _ in 0..240 {
        let orders = world.watch.due(world.now, true);
        let asks_life = orders.iter().any(|order| order.question.collector.id == LIFE);
        assert!(!asks_life || is_first_edge_answered, "it waits for the others");
        let now_ms = world.now.wall_ms;
        let is_other = |order: &&Order| {
            order.question.collector.id.starts_with("supabase.logs.")
                && order.question.collector.id != LIFE
                && order.question.span.is_some_and(|span| span.end_ms > now_ms - 5 * MINUTE_MS)
        };
        assert!(!asks_life || !orders.iter().any(|order| is_other(&order)), "and never goes along with them");
        is_first_edge_answered |= orders.iter().any(|order| order.question.collector.id == "supabase.logs.edge");
        world.answer(orders);
        world.passes(1000);
    }
    let first = |test: &dyn Fn(i64) -> bool| {
        let is_it = |(id, _, span): &&(String, i64, Option<(i64, i64)>)| id == LIFE && span.is_some_and(|(from, to)| test(to - from));
        world.asked.iter().position(|one| is_it(&one)).unwrap()
    };
    let is_past = |(_, at, span): &(String, i64, Option<(i64, i64)>)| span.is_some_and(|(_, to)| at - to > 20 * MINUTE_MS);
    let last_past = world.asked.iter().rposition(|one| one.0.starts_with("supabase.logs.") && one.0 != LIFE && is_past(one)).unwrap();
    assert!(first(&|span| span > HOUR_MS) > last_past, "its past comes after the past of all others");
}

#[test]
fn opening_the_window_asks_at_once_unless_it_was_just_asked() {
    let mut world = Service::default().world();
    world.runs(12 * MINUTE_MS);
    // The window is closed. What is asked in the seconds after it opens, so long after the last regular look:
    let mut shares_after = |age_ms: i64| {
        loop {
            let orders = world.watch.due(world.now, false);
            let is_asked = orders.iter().any(|order| order.question.collector.id == LIFE);
            world.answer(orders);
            if is_asked {
                break;
            }
            world.passes(1000);
        }
        world.passes(age_ms);
        let mut shares = Vec::new();
        for _ in 0..3 {
            let orders = world.watch.due(world.now, true);
            shares.extend(orders.iter().filter(|order| order.question.collector.id == LIFE).map(|order| order.question.share));
            world.answer(orders);
            world.passes(1000);
        }
        shares
    };
    assert_eq!(shares_after(50_000), []);
    assert_eq!(shares_after(70_000), [Share::Demand]);
}

#[test]
fn five_cases_are_told_apart() {
    let start = START - 8 * HOUR_MS;
    let after = |acts: &[Act], counter: &[u32]| {
        let service = Service::of(acts);
        let mut world = service.world();
        for count in counter {
            service.counts(*count);
            world.runs(15 * MINUTE_MS);
        }
        if counter.is_empty() {
            world.runs(15 * MINUTE_MS);
        }
        signs(&world, start).saves
    };
    let at = START - HOUR_MS;
    assert_eq!(after(&[(at, "saved", "orders"), (at, "called", "f")], &[]), SavesToday::Seen);
    assert_eq!(after(&[(at, "called", "f")], &[5, 6]), SavesToday::OnlyFunctions);
    assert_eq!(after(&[(at, "changed", "orders"), (at, "called", "f")], &[]), SavesToday::OnlyChanges { calls_functions: true });
    assert_eq!(after(&[(at, "changed", "orders")], &[]), SavesToday::OnlyChanges { calls_functions: false });
    assert!(matches!(after(&[(at, "sign_in", "password")], &[5, 6, 6]), SavesToday::WrittenElsewhere { last_at } if millis(&last_at) > Some(START)));
    assert!(matches!(after(&[], &[5, 5]), SavesToday::NoneSeen { counter_from: Some(from) } if millis(&from) >= Some(START)));
    assert!(
        matches!(after(&[], &[5, 3]), SavesToday::NoneSeen { counter_from: Some(from) } if millis(&from) >= Some(START + 15 * MINUTE_MS)),
        "a fall is no rise"
    );
    assert_eq!(after(&[], &[]), SavesToday::NoneSeen { counter_from: None }, "nothing is known of a counter that isn't there");
    assert_eq!(after(&[(START - 10 * HOUR_MS, "saved", "orders")], &[]), SavesToday::NoneSeen { counter_from: None }, "that was yesterday");
}

/// The counter rises after a quarter of an hour, and something else happens so many minutes after the start.
fn after_a_rise(kind: &'static str, minute: i64) -> SavesToday {
    let service = Service::default();
    let mut world = service.world();
    service.counts(5);
    world.runs(15 * MINUTE_MS);
    let at = START + minute * MINUTE_MS;
    match kind {
        "refresh" => service.refreshes.borrow_mut().push(at),
        _ => service.acts.borrow_mut().push((at, kind, "")),
    }
    service.counts(6);
    world.runs(30 * MINUTE_MS);
    signs(&world, START - 8 * HOUR_MS).saves
}

#[test]
fn a_rise_that_a_sign_in_or_an_upload_explains_says_nothing_about_saving() {
    for kind in ["sign_in", "new_account", "upload", "refresh"] {
        let near = after_a_rise(kind, 15);
        assert!(matches!(&near, SavesToday::NoneSeen { counter_from: Some(from) } if millis(from) > Some(START + 14 * MINUTE_MS)), "{kind}: {near:?}");
        let far = after_a_rise(kind, 35);
        assert!(matches!(far, SavesToday::WrittenElsewhere { .. }), "{kind}: {far:?}");
    }
}

#[test]
fn a_rise_says_nothing_while_the_log_of_the_sign_ins_is_not_read() {
    let service = Service::default();
    let inner = service.clone();
    let mut world = World::new(move |order, _| match order.question.collector.id.as_str() {
        LIFE => say(&json!({ "result": [] })),
        "supabase.logs.auth" => miss(StatusReason::Timeout, None),
        "supabase.metrics" => inner.page(),
        _ => None,
    });
    service.counts(5);
    world.runs(15 * MINUTE_MS);
    service.counts(6);
    world.runs(30 * MINUTE_MS);
    let saves = signs(&world, START - 8 * HOUR_MS).saves;
    assert!(matches!(saves, SavesToday::NoneSeen { counter_from: Some(_) }), "{saves:?}");
}

#[test]
fn calls_of_functions_are_never_shown_as_acts() {
    let mut world = Service::of(&[(START - HOUR_MS, "called", "save_order"), (START - HOUR_MS, "sign_in", "provider")]).world();
    world.runs(15 * MINUTE_MS);
    let signs = signs(&world, START - 8 * HOUR_MS);
    assert_eq!((signs.saves, signs.acts.len(), signs.acts[0].kind), (SavesToday::OnlyFunctions, 1, LifeKind::SignIn));
}

#[test]
fn what_was_not_read_is_not_known() {
    let mut failing = World::new(|order, _| if order.question.collector.id == LIFE { miss(StatusReason::Timeout, None) } else { None });
    assert_eq!(signs(&failing, START - HOUR_MS).saves, SavesToday::Unknown { reason: StatusReason::NotCheckedYet });
    failing.runs(10 * MINUTE_MS);
    let never = signs(&failing, START - HOUR_MS);
    assert_eq!((never.saves, never.read_to, never.is_whole), (SavesToday::Unknown { reason: StatusReason::Timeout }, None, false));

    let at = START - HOUR_MS;
    let mut world = Service::of(&[(at, "saved", "orders")]).world();
    world.runs(15 * MINUTE_MS);
    world.passes(20 * MINUTE_MS);
    let old = signs(&world, START - 8 * HOUR_MS);
    assert_eq!(
        (&old.saves, count(&old, LifeKind::Saved, "orders")),
        (&SavesToday::Unknown { reason: StatusReason::NotCheckedYet }, Some(1)),
        "what was seen stays"
    );
    world.store.refuse_connection("key", world.now.wall_ms).unwrap();
    assert_eq!(signs(&world, START - 8 * HOUR_MS).saves, SavesToday::Unknown { reason: StatusReason::TokenInvalid });
}

#[test]
fn a_new_day_begins_with_nothing_known_also_after_the_pc_slept() {
    let service = Service::of(&[(START, "saved", "orders")]);
    let mut world = service.world();
    world.runs(15 * MINUTE_MS);
    // It is midnight in the middle of the sleep.
    let midnight = world.time() + 4 * HOUR_MS;
    service.acts.borrow_mut().push((midnight - HOUR_MS, "saved", "orders"));
    service.acts.borrow_mut().push((midnight + HOUR_MS, "saved", "orders"));
    world.passes(8 * HOUR_MS);
    let before = signs(&world, midnight);
    assert_eq!((before.is_whole, count(&before, LifeKind::Saved, "orders")), (false, None), "nothing of the new day was read");
    assert!(matches!(before.saves, SavesToday::Unknown { .. }));
    world.runs(20 * MINUTE_MS);
    let after = signs(&world, midnight);
    assert_eq!((&after.saves, after.is_whole, count(&after, LifeKind::Saved, "orders")), (&SavesToday::Seen, true, Some(1)));
}

#[test]
fn two_hundred_rows_are_said_to_be_too_many() {
    let names: Vec<&'static str> = (0..200).map(|index| &*Box::leak(format!("f{index}").into_boxed_str())).collect();
    let service = Service::of(&names.iter().map(|name| (START - HOUR_MS, "called", *name)).collect::<Vec<_>>());
    let mut world = service.world();
    world.runs(20 * MINUTE_MS);
    let all = signs(&world, START - 8 * HOUR_MS);
    assert_eq!((all.some_missing, all.saves), (true, SavesToday::Unknown { reason: StatusReason::LogLineLimit }));
}

#[test]
fn the_person_chooses_the_table_and_the_choice_stays() {
    let mut world = Service::of(&[(START - HOUR_MS, "saved", "orders")]).world();
    world.runs(15 * MINUTE_MS);
    let settings = world.store.service_settings(SERVICE).unwrap().unwrap();
    world.store.save_service_settings(SERVICE, &ServiceSettings { saves_table: Some("notes".to_owned()), ..settings }).unwrap();
    world.restart();
    world.runs(5 * MINUTE_MS);
    let table = signs(&world, START - 8 * HOUR_MS).table.unwrap();
    assert_eq!((table.name.as_str(), table.is_chosen), ("notes", true));
    assert!(today(&world.store, "another", START, START).is_err());
}

#[test]
fn another_key_says_nothing_until_it_was_used() {
    let mut world = Service::of(&[(START - HOUR_MS, "saved", "orders")]).world();
    world.runs(15 * MINUTE_MS);
    world.sql("UPDATE connection SET secret_ref = 'secret-2'");
    let swapped = signs(&world, START - 8 * HOUR_MS);
    assert_eq!((&swapped.saves, count(&swapped, LifeKind::Saved, "orders")), (&SavesToday::Unknown { reason: StatusReason::NotCheckedYet }, Some(1)));
}

#[test]
fn a_service_without_supabase_has_none() {
    let world = World::of(Provider::Vercel, |_, _| None);
    assert_eq!(today(&world.store, SERVICE, START, START), Ok(None));
}

#[test]
fn today_begins_at_midnight_of_this_pc() {
    let nine = 9 * HOUR_MS;
    assert_eq!(midnight_before(START + 14 * HOUR_MS, |_| nine), START + 15 * HOUR_MS - DAY_MS);
    assert_eq!(midnight_before(START + 15 * HOUR_MS, |_| nine), START + 15 * HOUR_MS);
    // The clocks went forward two hours after midnight.
    let change = START + 2 * HOUR_MS;
    assert_eq!(midnight_before(START + 10 * HOUR_MS, |at| if at < change { 0 } else { HOUR_MS }), START);
}

#[test]
fn a_restart_or_a_short_sleep_changes_no_count() {
    let morning = START - 6 * HOUR_MS;
    let service = Service::of(&[(morning, "saved", "orders"), (morning + MINUTE_MS, "saved", "orders"), (START - 2 * MINUTE_MS, "saved", "orders")]);
    let mut world = service.world();
    world.runs(20 * MINUTE_MS);
    let orders = |world: &World| count(&signs(world, START - 8 * HOUR_MS), LifeKind::Saved, "orders");
    assert_eq!(orders(&world), Some(3));
    world.restart();
    world.runs(10 * MINUTE_MS);
    assert_eq!(orders(&world), Some(3));
    service.acts.borrow_mut().push((world.time() + HOUR_MS, "saved", "orders"));
    world.passes(3 * HOUR_MS);
    world.runs(20 * MINUTE_MS);
    assert_eq!(orders(&world), Some(4));
}

#[test]
fn a_past_that_takes_too_long_is_not_known_and_gets_shorter() {
    let mut world = World::new(|order, _| match order.question.collector.id.as_str() {
        LIFE if order.question.span.is_some_and(|span| span.end_ms - span.start_ms > 4 * HOUR_MS) => miss(StatusReason::Timeout, None),
        LIFE => say(&json!({ "result": [] })),
        _ => None,
    });
    world.runs(12 * MINUTE_MS);
    assert_eq!(signs(&world, START - 8 * HOUR_MS).saves, SavesToday::Unknown { reason: StatusReason::NotCheckedYet });
    world.runs(2 * HOUR_MS);
    assert!(matches!(signs(&world, START - 8 * HOUR_MS).saves, SavesToday::NoneSeen { .. }), "in the end all of it was read");
}

#[test]
fn looking_again_and_again_does_not_ask_what_just_failed() {
    let mut world = World::new(|order, _| if order.question.collector.id == LIFE { miss(StatusReason::QuotaExceeded, None) } else { None });
    world.runs(MINUTE_MS);
    let asked = |world: &World| world.asked.iter().filter(|(id, _, _)| id == LIFE).count();
    assert_eq!(asked(&world), 1);
    for _ in 0..5 {
        for is_visible in [false, true] {
            let orders = world.watch.due(world.now, is_visible);
            world.answer(orders);
            world.passes(MINUTE_MS);
        }
    }
    assert_eq!(asked(&world), 1);
}

#[test]
fn after_a_change_of_project_only_the_new_one_counts() {
    let service = Service::of(&[(START - HOUR_MS, "saved", "orders")]);
    let mut world = service.world();
    world.runs(15 * MINUTE_MS);
    assert!(world.store.remove_connection("key").unwrap());
    assert_eq!(today(&world.store, SERVICE, world.time(), START), Ok(None), "nobody watches it any more");

    *service.acts.borrow_mut() = vec![(START - HOUR_MS, "saved", "notes")];
    let connection = StoredConnection {
        id: "key-2".to_owned(),
        provider: Provider::Supabase,
        secret_ref: "secret-2".to_owned(),
        status: ConnectionStatus::Ok,
        expires_ms: None,
        expiry_source: ExpirySource::User,
        created_ms: START,
    };
    world.store.add_connection(&connection, &[]).unwrap();
    let project = NewProject {
        id: "project-2".to_owned(),
        connection_id: "key-2".to_owned(),
        provider: Provider::Supabase,
        provider_id: "another".to_owned(),
        name: "Notes".to_owned(),
        region: None,
        organization: None,
    };
    assert!(world.store.add_project(SERVICE, &project).unwrap());
    world.runs(15 * MINUTE_MS);
    let signs = signs(&world, START - 8 * HOUR_MS);
    assert_eq!((&signs.saves, signs.acts.len(), count(&signs, LifeKind::Saved, "notes")), (&SavesToday::Seen, 1, Some(1)));
    assert_eq!(signs.table.unwrap().name, "notes");
}

/// A save every minute, and the app sleeps, starts again or gets no answer for a while.
#[test]
fn whatever_happens_in_between_every_save_counts_once() {
    let (day, mut chance) = (START - 8 * HOUR_MS, 7_u64);
    let mut dice = |sides: u64| {
        chance = chance.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        i64::try_from((chance >> 33) % sides).unwrap()
    };
    for run in 0..12 {
        let all: Vec<Act> = (0..30 * 60).map(|minute| (day - HOUR_MS + minute * MINUTE_MS + 30_000, "saved", "orders")).collect();
        let service = Service::of(&all);
        let is_failing = Rc::new(RefCell::new(false));
        let (inner, fails) = (service.clone(), Rc::clone(&is_failing));
        let mut world = World::new(move |order, _| match order.question.collector.id.as_str() {
            LIFE if *fails.borrow() => miss(StatusReason::Timeout, None),
            LIFE => say(&json!({ "result": inner.rows(order) })),
            _ => None,
        });
        world.runs(15 * MINUTE_MS);
        for _ in 0..3 {
            match dice(3) {
                0 => world.passes((40 + dice(200)) * MINUTE_MS),
                1 => {
                    world.passes((1 + dice(120)) * MINUTE_MS);
                    world.restart();
                }
                _ => {
                    *is_failing.borrow_mut() = true;
                    world.runs((30 + dice(60)) * MINUTE_MS);
                    *is_failing.borrow_mut() = false;
                }
            }
            // Sometimes the next thing happens before everything was read again.
            world.runs((1 + dice(12)) * MINUTE_MS);
        }
        world.runs(2 * HOUR_MS);
        let signs = signs(&world, day);
        assert!(signs.is_whole && signs.acts[0].is_last_known, "run {run}");
        let read_to = millis(signs.read_to.as_ref().unwrap()).unwrap();
        assert_eq!(i64::from(count(&signs, LifeKind::Saved, "orders").unwrap()), (read_to - day) / MINUTE_MS, "run {run}");
    }
}

#[test]
fn a_last_one_is_only_the_last_if_all_after_it_was_read() {
    let service = Service::of(&[(START - HOUR_MS, "saved", "orders")]);
    let mut world = service.world();
    world.runs(15 * MINUTE_MS);
    assert!(signs(&world, START - 8 * HOUR_MS).acts[0].is_last_known);
    service.acts.borrow_mut().push((START + 20 * HOUR_MS, "saved", "orders"));
    world.passes(63 * HOUR_MS);
    world.runs(20 * MINUTE_MS);
    let after = signs(&world, START + 60 * HOUR_MS);
    assert_eq!((after.is_whole, millis(&after.acts[0].last_at), after.acts[0].count), (true, Some(START - HOUR_MS), Some(0)));
    assert!(!after.acts[0].is_last_known, "nobody read the days in between");
}

#[test]
fn a_save_before_midnight_is_not_written_elsewhere_after_it() {
    let service = Service::default();
    let mut world = service.world();
    service.counts(5);
    world.runs(15 * MINUTE_MS);
    let midnight = world.time();
    service.acts.borrow_mut().push((midnight - 10_000, "saved", "orders"));
    world.runs(MINUTE_MS);
    service.counts(6);
    world.runs(20 * MINUTE_MS);
    let saves = signs(&world, midnight).saves;
    assert!(matches!(saves, SavesToday::NoneSeen { counter_from: Some(_) }), "{saves:?}");
}

#[test]
fn what_can_not_be_read_any_more_is_no_quiet_day() {
    let mut world = Service::of(&[(START - HOUR_MS, "saved", "orders")]).world();
    world.runs(15 * MINUTE_MS);
    world.sql("UPDATE collector_state SET cursor_json = json_set(cursor_json, '$.memory.acts[0].kind', 'made_up') WHERE collector_id = 'supabase.logs.life'");
    let lost = signs(&world, START - 8 * HOUR_MS);
    assert_eq!((lost.saves, lost.is_whole), (SavesToday::Unknown { reason: StatusReason::NotCheckedYet }, false));
    world.restart();
    world.runs(15 * MINUTE_MS);
    assert_eq!(signs(&world, START - 8 * HOUR_MS).saves, SavesToday::Seen, "the day is read anew");
}
