//! A whole day with every collector of the collector files, in virtual time.
//!
//! The schedule comes in a later piece. This one is as rough as it can be: everything starts in the same moment.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use crate::contracts::collectors::{Collector, CollectorAuth, CollectorFile, CollectorRequest, ProbeKind};

use super::testing::START_MS;
use super::*;

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
const DAY: i64 = 24 * 60 * MINUTE;
/// The provider cuts the Vercel log stream about every five minutes.
const STREAM_LASTS: i64 = 5 * MINUTE;
const RETRY_AFTER: [i64; 2] = [2 * SECOND, 8 * SECOND];

fn collectors() -> Vec<Collector> {
    let files = [
        include_str!("../../../docs/stage1/collectors/supabase.json"),
        include_str!("../../../docs/stage1/collectors/supabase-logs.json"),
        include_str!("../../../docs/stage1/collectors/vercel.json"),
        include_str!("../../../docs/stage1/collectors/external.json"),
    ];
    files.iter().flat_map(|text| serde_json::from_str::<CollectorFile>(text).unwrap().collectors).collect()
}

fn share_of(id: &str) -> Share {
    match id {
        "supabase.logs.edge" => Share::Pulse,
        "supabase.logs.functions" => Share::Demand,
        "supabase.logs.life" => Share::Backfill,
        "probe.control" => Share::Look,
        _ => Share::Detail,
    }
}

fn place_of(collector: &Collector) -> Place {
    let connection = "c1".to_owned();
    let owner = match collector.auth {
        CollectorAuth::SupabaseToken => Owner::Project { connection, project: "p1".to_owned() },
        CollectorAuth::VercelToken => Owner::Connection("c2".to_owned()),
        CollectorAuth::None => Owner::App,
    };
    Place { budget: collector.budget.clone(), owner }
}

/// Requests one run of a collector needs. The search for exposed files asks for seven paths and one that can't exist.
fn requests_of(collector: &Collector) -> usize {
    match collector.request {
        CollectorRequest::Probe { probe: ProbeKind::ExposedFiles, .. } => 8,
        _ => 1,
    }
}

fn interval_of(collector: &Collector, visible: bool) -> Option<i64> {
    if matches!(collector.request, CollectorRequest::Stream { .. }) {
        return Some(STREAM_LASTS);
    }
    let seconds = if visible { collector.schedule.visible_sec } else { collector.schedule.hidden_sec };
    seconds.map(|seconds| i64::from(seconds) * SECOND)
}

#[derive(Clone, Copy)]
struct Day {
    visible: bool,
    backfill: bool,
    /// Every so many requests of a collector fail and are tried twice more.
    fails_every: Option<usize>,
    /// The app is closed and opened again this often.
    restart_every: Option<i64>,
}

const QUIET: Day = Day { visible: true, backfill: false, fails_every: None, restart_every: None };

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Wish {
    due: i64,
    collector: usize,
    share: Share,
    tries: usize,
}

struct Went {
    place: Place,
    collector: usize,
    share: Share,
    first_try: bool,
    due: i64,
    at: i64,
}

/// Everything the day brings that is known from the start: regular runs and the backfill
fn wishes(all: &[Collector], day: Day) -> BinaryHeap<Reverse<Wish>> {
    let mut wishes = BinaryHeap::new();
    for (index, collector) in all.iter().enumerate() {
        let share = share_of(&collector.id);
        let step = interval_of(collector, day.visible).unwrap_or(DAY);
        for due in (0..DAY).step_by(usize::try_from(step).unwrap()) {
            wishes.extend((0..requests_of(collector)).map(|_| Reverse(Wish { due, collector: index, share, tries: 0 })));
        }
        let Some(backfill) = collector.backfill.as_ref().filter(|_| day.backfill) else { continue };
        // Asked again every hour, so that the backfill is never far away.
        let pieces = backfill.span_sec / backfill.chunk_sec.unwrap_or(backfill.step_sec);
        for due in (0..DAY).step_by(usize::try_from(60 * MINUTE).unwrap()) {
            wishes.extend((0..pieces).map(|_| Reverse(Wish { due, collector: index, share: Share::Backfill, tries: 0 })));
        }
    }
    wishes
}

fn run(day: Day) -> (Vec<Collector>, Vec<Went>) {
    let all = collectors();
    let places: Vec<Place> = all.iter().map(place_of).collect();
    let moment = |at: i64| Moment { wall_ms: START_MS + at, mono_ms: at };
    let mut wishes = wishes(&all, day);
    let mut limits = Limits::new(Table::built_in().unwrap());
    let mut line: Vec<(Ticket, Wish)> = Vec::new();
    let (mut went, mut sent_by) = (Vec::new(), BTreeMap::<usize, usize>::new());
    let (mut now, mut restart_at) = (0, day.restart_every);
    loop {
        while wishes.peek().is_some_and(|Reverse(wish)| wish.due <= now) {
            let Some(Reverse(wish)) = wishes.pop() else { break };
            line.push((limits.join(&places[wish.collector], wish.share).unwrap(), wish));
        }
        let mut next;
        // Whoever goes may clear the way for somebody else, so ask until nobody moves.
        loop {
            let before = line.len();
            next = wishes.peek().map_or(i64::MAX, |Reverse(wish)| wish.due);
            line.retain(|(ticket, wish)| match limits.ask(ticket, now) {
                Answer::Wait { until_ms } => {
                    next = next.min(until_ms.max(now + 1));
                    true
                }
                Answer::Go => {
                    went.push(Went {
                        place: places[wish.collector].clone(),
                        collector: wish.collector,
                        share: wish.share,
                        first_try: wish.tries == 0,
                        due: wish.due,
                        at: now,
                    });
                    let count = sent_by.entry(wish.collector).or_default();
                    *count += 1;
                    let fails = wish.tries > 0 || day.fails_every.is_some_and(|every| *count % every == 0);
                    let may_repeat = wish.tries + 1 < usize::try_from(all[wish.collector].tries).unwrap();
                    if let Some(delay) = RETRY_AFTER.get(wish.tries).filter(|_| fails && may_repeat) {
                        wishes.push(Reverse(Wish { due: now + delay, tries: wish.tries + 1, ..*wish }));
                    }
                    false
                }
            });
            if line.len() == before {
                break;
            }
        }
        if let Some(at) = restart_at.filter(|at| *at <= now) {
            limits = Limits::restore(Table::built_in().unwrap(), &limits.snapshot(moment(now)), moment(now));
            line = line.into_iter().map(|(_, wish)| (limits.join(&places[wish.collector], wish.share).unwrap(), wish)).collect();
            restart_at = Some(at + day.restart_every.unwrap_or(DAY));
            continue;
        }
        now = next.min(restart_at.unwrap_or(i64::MAX));
        if now >= DAY {
            return (all, went);
        }
    }
}

/// The most requests of one count within any 60 seconds, by budget
fn busiest(went: &[Went]) -> BTreeMap<String, usize> {
    let mut times = BTreeMap::<&Place, Vec<i64>>::new();
    for request in went {
        times.entry(&request.place).or_default().push(request.at);
    }
    let most = |times: &[i64]| (0..times.len()).map(|start| times[start..].iter().take_while(|at| **at < times[start] + MINUTE).count()).max();
    times.into_iter().map(|(place, times)| (place.budget.clone(), most(&times).unwrap_or(0))).collect()
}

/// The longest wait of a first try, by collector, without the backfill
fn waits(all: &[Collector], went: &[Went]) -> BTreeMap<String, i64> {
    let mut waits = BTreeMap::new();
    for request in went.iter().filter(|request| request.first_try && request.share != Share::Backfill) {
        let longest = waits.entry(all[request.collector].id.clone()).or_insert(0);
        *longest = (request.at - request.due).max(*longest);
    }
    waits
}

fn caps() -> BTreeMap<String, usize> {
    let file: crate::contracts::registry::Budgets = serde_json::from_str(include_str!("../../../docs/stage1/registry/budgets.json")).unwrap();
    file.budgets.into_iter().map(|budget| (budget.name, budget.cap_per_min as usize)).collect()
}

fn keeps_the_caps(day: Day) -> (Vec<Collector>, Vec<Went>) {
    let (all, went) = run(day);
    let (caps, busiest) = (caps(), busiest(&went));
    assert_eq!(busiest.keys().collect::<Vec<_>>(), caps.keys().collect::<Vec<_>>(), "every budget is used");
    for (budget, most) in busiest {
        assert!(most <= caps[&budget], "{budget}: {most} requests within a minute");
    }
    (all, went)
}

#[test]
fn a_day_with_the_window_open_or_hidden_stays_under_every_cap_and_the_backfill_delays_nobody() {
    for visible in [true, false] {
        let quiet = Day { visible, ..QUIET };
        let (all, alone) = keeps_the_caps(quiet);
        let (_, filled) = keeps_the_caps(Day { backfill: true, ..quiet });
        assert!(filled.len() > alone.len() + 500, "the backfill really ran");
        let (alone, filled) = (waits(&all, &alone), waits(&all, &filled));
        assert_eq!(filled["supabase.logs.edge"], 0, "the pulse is never late");
        assert_eq!(alone, filled, "nobody waits longer because of the backfill");
    }
}

#[test]
fn a_day_full_of_failures_and_repeats_stays_under_every_cap() {
    let day = Day { backfill: true, fails_every: Some(3), ..QUIET };
    let (all, went) = keeps_the_caps(day);
    assert!(went.iter().any(|request| !request.first_try));
    // Repeats of the pulse borrow from the backfill or wait. They must not eat up its own place for the next minute.
    let edge = waits(&all, &went)["supabase.logs.edge"];
    assert!(edge < MINUTE, "the pulse was {edge} ms late");
}

#[test]
fn restarting_all_day_long_stays_under_every_cap() {
    let (all, went) = keeps_the_caps(Day { backfill: true, restart_every: Some(37 * SECOND), ..QUIET });
    assert_eq!(waits(&all, &went)["supabase.logs.edge"], 0);
}
