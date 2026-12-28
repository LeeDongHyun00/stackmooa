//! How long one judgement takes with thirty days of records: every metric at every place that can have it, everything readable, much failing.
//!
//! `cargo test --release --lib rules::measure -- --ignored --nocapture`

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Input, World, all, in_use, keep, tick, visible};
use crate::contracts::ingest::IngestBatch;
use crate::contracts::registry::{MetricEntry, MetricKind, Vocabulary};
use crate::contracts::rules::{Rule, TargetKind};
use crate::store::{Incoming, Judged, Store, add_test_service, iso};
use crate::testing::TempDir;

const SERVICE: &str = "service-1";
const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const NOON: i64 = 1_784_980_800_000;
/// The cells that are left after condensing: their length and how far back they go.
const KEPT: [(i64, i64, i64); 4] = [(MINUTE, 2 * DAY, 0), (5 * MINUTE, 14 * DAY, 2 * DAY), (HOUR, 30 * DAY, 14 * DAY), (30 * MINUTE, 30 * DAY, 0)];
const ALLOWED: Duration = Duration::from_millis(50);
const ROUNDS: usize = 30;

const PLACES: [(&str, &str); 7] = [
    ("vercel.site", "vercel.projects"),
    ("vercel.functions", "vercel.deployment_detail"),
    ("supabase.auth", "supabase.usage_daily"),
    ("supabase.data_api", "supabase.usage_daily"),
    ("supabase.storage", "supabase.usage_daily"),
    ("supabase.realtime", "supabase.usage_daily"),
    ("supabase.edge_functions", "supabase.functions"),
];

fn take(store: &Store, items: &Value) {
    let batch: IngestBatch = serde_json::from_value(
        json!({ "schemaVersion": 1, "source": { "kind": "live", "collector": "measure" }, "sentAt": iso(NOON).unwrap(), "items": items }),
    )
    .unwrap();
    store.take_in(Incoming { service_id: SERVICE.to_owned(), batch, progress: None }, NOON).unwrap();
}

fn map() -> Vec<Value> {
    let seen = |kind: &str| json!({ "kind": kind, "firstSeenAt": iso(NOON - 30 * DAY).unwrap(), "lastSeenAt": iso(NOON).unwrap() });
    let message = |provider: &str, alias: &str, collector: &str, kind: &str| {
        json!({ "type": "topology", "collector": collector, "group": { "id": format!("{provider}@{alias}"), "provider": provider }, "asOf": iso(NOON).unwrap(),
            "complete": true, "places": [seen(kind)], "calls": [] })
    };
    PLACES
        .iter()
        .map(|(kind, collector)| {
            let provider = kind.split('.').next().unwrap();
            message(provider, if provider == "vercel" { "r1" } else { "r2" }, collector, kind)
        })
        .collect()
}

fn values(metric: &MetricEntry, step: i64, count: i64) -> Vec<f64> {
    let scale = if metric.kind == MetricKind::Count { f64::from(i32::try_from(step / MINUTE).unwrap()) } else { 1.0 };
    (0..count).map(|index| f64::from(i32::try_from(index * 7919 % 13).unwrap()) * scale / 13.0).collect()
}

fn fill(store: &Store) -> usize {
    add_test_service(store, SERVICE);
    take(store, &json!(map()));
    let map = store.read(|view| view.map(SERVICE, NOON)).unwrap();
    let vocabulary: Vocabulary = serde_json::from_str(include_str!("../../../docs/stage1/registry/vocabulary.json")).unwrap();
    let mut series = 0;
    for metric in &vocabulary.metrics {
        for target in targets(store, &metric.on) {
            for (step, back, until) in KEPT {
                let values = values(metric, step, (back - until) / step);
                take(
                    store,
                    &json!([{ "type": "metric", "metric": metric.name, "target": target, "start": iso(NOON - back).unwrap(), "stepSec": step / 1000,
                        "values": values, "quality": "measured" }]),
                );
            }
            series += 1;
        }
    }
    let items: Value = serde_json::from_str(include_str!("../../../docs/stage1/registry/items.json")).unwrap();
    let everywhere = map.nodes.iter().map(|node| node.id.0.as_str()).chain(map.groups.iter().map(|group| group.id.0.as_str()));
    let rows: Vec<Value> = everywhere
        .flat_map(|target| items["items"].as_array().unwrap().iter().map(move |item| (target, item)))
        .map(|(target, item)| {
            json!({ "type": "coverage", "itemId": item["id"], "target": target, "capability": "on", "reading": "ok", "lastAttemptAt": iso(NOON).unwrap(),
                "lastSuccessAt": iso(NOON).unwrap(), "staleAfter": iso(NOON + DAY).unwrap(), "reason": null })
        })
        .collect();
    take(store, &json!(rows));
    series
}

fn targets(store: &Store, kinds: &[TargetKind]) -> Vec<String> {
    let read = store.read(|view| {
        let world = World::read(view, SERVICE, NOON, None)?;
        Ok(kinds.iter().flat_map(|kind| world.targets_of(*kind).into_iter().map(str::to_owned).collect::<Vec<_>>()).collect())
    });
    read.unwrap()
}

fn judge(store: &Store, rules: &[&Rule], now: i64) -> (Duration, usize) {
    let start = Instant::now();
    let off = BTreeSet::new();
    let ((states, _), _) = store
        .judge(SERVICE, now, |view, before| {
            let world = World::read(view, SERVICE, now, None)?;
            let input = Input { world: &world, rules, rules_off: &off, answers: &before.answers, acks: &before.acks };
            let states = tick(&input, &before.states)?;
            let shown = visible(&input, &states)?.len();
            let acks = keep(&before.acks, &states, now)?;
            let count = states.values().filter(|entry| entry.finding.is_some()).count();
            Ok((Judged { states, acks }, (count, shown)))
        })
        .unwrap();
    (start.elapsed(), states)
}

#[test]
#[ignore = "measures for half a minute, in a release build"]
fn a_judgement_over_thirty_days_is_quick() {
    let dir = TempDir::new();
    let store = Store::open(&dir.path().join("measure.db")).unwrap();
    let series = fill(&store);
    for (name, rules) in [("in use", in_use().unwrap()), ("all", all().unwrap().iter().collect())] {
        let mut times: Vec<(Duration, usize)> = (0..ROUNDS).map(|round| judge(&store, &rules, NOON + i64::try_from(round).unwrap() * MINUTE)).collect();
        times.sort();
        let (middle, slowest) = (times[ROUNDS / 2].0, times[ROUNDS - 1].0);
        println!("{name}: {} rules, {series} series, {} open: {middle:?} in the middle, {slowest:?} at most", rules.len(), times[ROUNDS - 1].1);
        assert!(slowest < ALLOWED, "{name}: {slowest:?}");
    }
}
