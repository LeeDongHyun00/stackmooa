//! The model in scripts/stage1/lib/world.ts is the answer key: same batches, same questions, same answers.

use std::path::Path;
use std::process::Command;

use serde::Deserialize;
use serde_json::Value;

use super::convert::{iso, millis, name_of};
use super::{Answer, CoverageNow, Incoming, Labels, MIN_KNOWN_RATIO, MetricQuery, ShareQuery, Snapshot, Span, Store, Why};
use crate::contracts::common::{IsoTime, ItemId};
use crate::contracts::ingest::{
    CoverageUpdate, EventKind, FlowEdge, FlowGroup, FlowNode, IngestBatch, IngestItem, IngestSource, InventoryObject, MonitorEvent, ObjectSet, SourceKind,
};
use crate::contracts::rules::{Aggregation, SplitSide, UsualPick};
use crate::testing::TempDir;

const SERVICE: &str = "service-1";
const FILLER: &str = "service-2";
const THREADS: usize = 6;
/// Far behind every time in the cases.
const NEVER: i64 = 4_102_444_800_000;

#[derive(Deserialize)]
struct Case {
    name: String,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Step {
    sent_at: IsoTime,
    items: Vec<IngestItem>,
    questions: Vec<Question>,
}

#[derive(Deserialize)]
struct Query {
    metric: String,
    target: String,
    #[serde(default)]
    dims: Labels,
}

#[derive(Deserialize)]
struct Split {
    at: i64,
    side: SplitSide,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AskedSpan {
    agg: Aggregation,
    window_sec: i64,
    offset_sec: i64,
    now: i64,
    min_known: Option<f64>,
    split: Option<Split>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Known {
    sum: f64,
    known_sec: i64,
}

#[derive(Deserialize)]
struct Seen {
    from: i64,
    to: i64,
}

#[derive(Deserialize)]
#[serde(tag = "state", content = "value", rename_all = "snake_case")]
enum Told {
    Unknown,
    Known(Value),
}

/// Times in seconds, as in the model.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase")]
enum Question {
    Metric {
        query: Query,
        span: AskedSpan,
        answer: Told,
    },
    Around {
        query: Query,
        now: i64,
        from: i64,
        to: i64,
        why: Option<String>,
        known: Known,
        until: i64,
        seen: Option<Seen>,
        last_seen: Option<i64>,
        part: Option<f64>,
        step: Option<i64>,
    },
    Usual {
        query: Query,
        window_sec: i64,
        now: i64,
        pick: UsualPick,
        value: Option<f64>,
    },
    Share {
        part: String,
        whole: String,
        target: String,
        #[serde(default)]
        dims: Labels,
        before_sec: i64,
        at_least: f64,
        within_sec: i64,
        now: i64,
        answer: Told,
    },
    Fact {
        fact: String,
        target: String,
        now: i64,
        answer: Told,
    },
    Events {
        event: EventKind,
        target: String,
        within_sec: i64,
        now: i64,
        answer: Vec<MonitorEvent>,
    },
    Objects {
        set: String,
        target: String,
        now: i64,
        list: Option<ObjectSet>,
    },
    Map {
        now: i64,
        map: ToldMap,
    },
    Coverage {
        now: i64,
        rows: Vec<Value>,
        last_checked: Option<IsoTime>,
        main_items: Vec<ItemId>,
    },
}

#[derive(Debug, Deserialize)]
struct ToldMap {
    groups: Vec<FlowGroup>,
    nodes: Vec<FlowNode>,
    edges: Vec<FlowEdge>,
}

fn ask_the_model() -> Vec<Case> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/stage1/store-answers.ts");
    let output = Command::new("node").arg(script).output().expect("node has to be installed");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn the_store_answers_like_the_model() {
    compare_all(false);
}

/// Half of what comes is on the disk and the other half waits in memory.
#[test]
fn the_store_answers_like_the_model_when_the_disk_fills_up_halfway() {
    compare_all(true);
}

fn compare_all(fills_up: bool) {
    let cases = ask_the_model();
    assert!(cases.len() > 60);
    let asked: usize = std::thread::scope(|scope| {
        let cases = &cases;
        let threads: Vec<_> =
            (0..THREADS).map(|start| scope.spawn(move || cases.iter().skip(start).step_by(THREADS).map(|case| play(case, fills_up)).sum::<usize>())).collect();
        threads.into_iter().map(|thread| thread.join().unwrap()).sum()
    });
    assert!(asked > 50_000, "only {asked} questions were compared");
}

/// Feeds one case to a new store and compares every answer. Returns how many there were.
fn play(case: &Case, fills_up: bool) -> usize {
    let dir = TempDir::new();
    let store = Store::open(&dir.path().join("model.db")).unwrap();
    super::take_in_tests::add_service(&store, SERVICE);
    let mut asked = 0;
    for (index, step) in case.steps.iter().enumerate() {
        // Demo batches are refused. Relabelled they are as good as any other data.
        let source = IngestSource { kind: SourceKind::Live, collector: "model".to_owned() };
        let items = step.items.iter().cloned().map(with_an_end).collect();
        let batch = IngestBatch { schema_version: Default::default(), source, sent_at: step.sent_at.clone(), items };
        if fills_up && index == case.steps.len() / 2 {
            store.fill_up();
            // Small batches can still fit into the last pages. This one of another service doesn't, so from here on everything waits.
            super::take_in_tests::add_service(&store, FILLER);
            store.take_in(Incoming { service_id: FILLER.to_owned(), ..super::trouble_tests::many(0, 1.0) }, NEVER).unwrap();
            assert!(store.waiting_since().is_some());
        }
        // The two hours of waiting have a test of their own: here no time passes.
        store.take_in(Incoming { service_id: SERVICE.to_owned(), batch, progress: None }, NEVER).unwrap();
        let wrong: Vec<String> = store.read(|view| Ok(step.questions.iter().filter_map(|question| compare(view, question)).collect())).unwrap();
        assert!(
            wrong.is_empty(),
            "{}, step {index}: {} of {} answers differ\n{}",
            case.name,
            wrong.len(),
            step.questions.len(),
            wrong[..wrong.len().min(5)].join("\n")
        );
        asked += step.questions.len();
    }
    asked
}

/// Only demo data may have readings that never run out. The store refuses them, so they get an end that never comes.
fn with_an_end(item: IngestItem) -> IngestItem {
    match item {
        IngestItem::Coverage(update) => {
            let stale_after = update.stale_after.or_else(|| iso(NEVER).ok());
            IngestItem::Coverage(CoverageUpdate { stale_after, ..update })
        }
        other => other,
    }
}

fn is_close(left: f64, right: f64) -> bool {
    (left - right).abs() <= 1e-9 * left.abs().max(right.abs()).max(1.0)
}

fn is_same(answer: Answer, told: &Told) -> bool {
    match (answer, told) {
        (Answer::Known(value), Told::Known(expected)) => expected.as_f64().is_some_and(|expected| is_close(value, expected)),
        (Answer::Unknown(_), Told::Unknown) => true,
        _ => false,
    }
}

fn metric_query(query: &Query) -> MetricQuery {
    MetricQuery { metric: query.metric.clone(), target: query.target.clone(), dims: query.dims.clone() }
}

/// What is wrong with the answer of the store. None if it is right.
fn compare(view: &Snapshot<'_>, question: &Question) -> Option<String> {
    match question {
        Question::Metric { query, span, answer } => {
            let asked = Span {
                agg: span.agg,
                window: span.window_sec * 1000,
                offset: span.offset_sec * 1000,
                now: span.now * 1000,
                min_known: span.min_known.unwrap_or(MIN_KNOWN_RATIO),
                split: span.split.as_ref().map(|split| (split.at * 1000, split.side)),
            };
            let query = metric_query(query);
            let got = view.metric(SERVICE, &query, &asked).unwrap();
            (!is_same(got, answer)).then(|| format!("{query:?} {asked:?}: {got:?}, the model says {}", say(answer)))
        }
        Question::Around { .. } => compare_around(view, question),
        Question::Usual { query, window_sec, now, pick, value } => {
            let got = view.usual(SERVICE, &metric_query(query), window_sec * 1000, now * 1000, *pick).unwrap();
            let is_right = match (got, value) {
                (Some(got), Some(value)) => is_close(got, *value),
                (got, value) => got.is_none() && value.is_none(),
            };
            (!is_right).then(|| format!("usual {} {now}: {got:?}, the model says {value:?}", query.metric))
        }
        Question::Share { part, whole, target, dims, before_sec, at_least, within_sec, now, answer } => {
            let asked = ShareQuery {
                part: part.clone(),
                whole: whole.clone(),
                target: target.clone(),
                dims: dims.clone(),
                before: before_sec * 1000,
                at_least: *at_least,
                within: within_sec * 1000,
                now: now * 1000,
            };
            let got = view.share_before(SERVICE, &asked).unwrap();
            (!is_same(got, answer)).then(|| format!("{asked:?}: {got:?}, the model says {}", say(answer)))
        }
        Question::Fact { fact, target, now, answer } => {
            let got = view.fact(SERVICE, fact, target, now * 1000).unwrap();
            let is_right = match (&got, answer) {
                (Some(got), Told::Known(value)) => serde_json::to_value(&got.value).unwrap() == *value,
                (got, told) => got.is_none() && matches!(told, Told::Unknown),
            };
            (!is_right).then(|| format!("fact {fact} {target} {now}: {got:?}, the model says {}", say(answer)))
        }
        Question::Events { event, target, within_sec, now, answer } => {
            let got = view.events(SERVICE, *event, target, within_sec * 1000, now * 1000).unwrap();
            let mut expected = answer.clone();
            expected.sort_by_key(|event| (millis(&event.at), event.id.clone()));
            (got != expected).then(|| format!("events {event:?} {target} {now}: {got:?}, the model says {expected:?}"))
        }
        Question::Objects { set, target, now, list } => {
            let got = view.objects(SERVICE, set, target, now * 1000).unwrap();
            let sorted = |mut objects: Vec<InventoryObject>| {
                objects.sort_by(|left, right| left.key.cmp(&right.key));
                objects
            };
            let got = got.map(|list| (list.read_ms, list.is_complete, list.objects.into_iter().map(|one| one.object).collect::<Vec<_>>()));
            let expected = list.as_ref().map(|list| (millis(&list.as_of).unwrap(), list.complete, sorted(list.objects.clone())));
            (got != expected).then(|| format!("objects {set} {target} {now}: {got:?}, the model says {expected:?}"))
        }
        Question::Map { now, map } => {
            let got = view.map(SERVICE, now * 1000).unwrap();
            let is_right = got.groups == map.groups && got.nodes == map.nodes && got.edges == map.edges;
            (!is_right).then(|| format!("map {now}: {got:?}, the model says {map:?}"))
        }
        Question::Coverage { now, rows, last_checked, main_items } => {
            let got = view.last_checked_at(SERVICE, main_items).unwrap();
            if got != last_checked.as_ref().and_then(millis) {
                return Some(format!("last checked {got:?}, the model says {last_checked:?}"));
            }
            compare_coverage(&view.coverage(SERVICE, now * 1000).unwrap(), rows)
        }
    }
}

fn say(told: &Told) -> String {
    match told {
        Told::Known(value) => value.to_string(),
        Told::Unknown => "unknown".to_owned(),
    }
}

fn compare_around(view: &Snapshot<'_>, question: &Question) -> Option<String> {
    let Question::Around { query, now, from, to, why, known, until, seen, last_seen, part, step } = question else { return None };
    let query = metric_query(query);
    let (now, from, to) = (now * 1000, from * 1000, to * 1000);
    let got_why = view.why_no_metric(SERVICE, &query, now).unwrap().map(|why| match why {
        Why::NotCheckedYet => "not_checked_yet",
        Why::NoNewData => "no_new_data",
        _ => "something else",
    });
    let sum = view.known_sum(SERVICE, &query, from, to).unwrap();
    let is_right = got_why == why.as_deref()
        && is_close(sum.sum, known.sum)
        && sum.known_ms == known.known_sec * 1000
        && view.read_until(SERVICE, &query, now).unwrap() == until * 1000
        && view.span_seen(SERVICE, &query, from, to).unwrap() == seen.as_ref().map(|seen| (seen.from * 1000, seen.to * 1000))
        && part.is_none_or(|part| is_close(view.known_part(SERVICE, &query, from, to).unwrap(), part))
        && view.step_of(SERVICE, &query, now).unwrap() == step.map(|step| step * 1000)
        && view.last_seen_at(SERVICE, &query, now).unwrap() == last_seen.map(|time| time * 1000);
    (!is_right).then(|| format!("around {now} of {query:?} differs"))
}

fn compare_coverage(got: &[CoverageNow], rows: &[Value]) -> Option<String> {
    let text = |row: &Value, name: &str| row[name].as_str().map(str::to_owned);
    let time = |row: &Value, name: &str| text(row, name).and_then(|time| millis(&IsoTime(time)));
    for row in rows {
        let found = got.iter().find(|one| Some(name_of(&one.item_id).unwrap()) == text(row, "itemId") && Some(&one.target.0) == text(row, "target").as_ref());
        let is_right = found.is_some_and(|one| {
            Some(name_of(&one.capability).unwrap()) == text(row, "capability")
                && one.reading.map(|reading| name_of(&reading).unwrap()) == text(row, "reading")
                && one.reason.map(|reason| name_of(&reason).unwrap()) == text(row, "reason")
                && serde_json::to_value(&one.missing_permissions).unwrap() == *row.get("missingPermissions").unwrap_or(&Value::Array(Vec::new()))
                && one.success_ms == time(row, "lastSuccessAt")
                && one.attempt_ms == time(row, "lastAttemptAt")
                && one.stale_ms == time(row, "staleAfter").or(Some(NEVER))
                && one.since_ms == time(row, "since")
        });
        if !is_right {
            return Some(format!("coverage {found:?}, the model says {row}"));
        }
    }
    (got.len() != rows.len()).then(|| format!("{} places in coverage, the model has {}", got.len(), rows.len()))
}
