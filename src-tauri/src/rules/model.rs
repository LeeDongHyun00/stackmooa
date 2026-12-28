//! The model in scripts/stage1/lib/engine.ts is the answer key. Every step it plays is played here again, through the store,
//! and after every step the states, the findings that are shown and the whole home screen have to be the same, field by field.
//!
//! Where they differ one of the two is wrong. Find out which, and never change this test to fit.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Deserialize;
use serde_json::{Value, json};

use super::engine::{Input, tick};
use super::visible::visible;
use super::world::World;
use crate::contracts::common::{IsoTime, Severity, TargetId};
use crate::contracts::ingest::{CoverageUpdate, IngestBatch, IngestItem, IngestSource, ObjectLevel, SourceKind};
use crate::contracts::rules::Rule;
use crate::contracts::screen::Answer;
use crate::home::{ALL_OF_IT, Moment, details, look};
use crate::store::{Ack, Acks, Entry, Incoming, IntentAnswer, IntentAnswers, Judged, Lost, Remembered, States, Store, connect_test_project, iso, millis};
use crate::testing::TempDir;

const SERVICE: &str = "service-1";
const FILLER: &str = "service-2";
const THREADS: usize = 6;
/// With a full disk the store keeps this many steps of any case in memory. After some days it has to throw the oldest away, and says so.
const STEPS_IN_MEMORY: usize = 2000;
/// Far behind every time in the cases.
const NEVER: i64 = 4_102_444_800_000;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Line {
    Rule { rule: Box<Rule> },
    Case { case: usize, name: String, states: BTreeMap<String, Option<Value>> },
    Step { case: usize },
}

#[derive(Deserialize)]
struct ToldAck {
    at: IsoTime,
    severity: Severity,
    measure: Option<f64>,
}

#[derive(Deserialize)]
struct ToldAnswer {
    answer: Answer,
    level: ObjectLevel,
    at: IsoTime,
}

/// Times in seconds, as in the model.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Step {
    now: f64,
    /// Projects the user connects now
    connected: Vec<String>,
    batches: Vec<Vec<IngestItem>>,
    rules: Vec<usize>,
    rules_off: BTreeSet<String>,
    answers: BTreeMap<String, ToldAnswer>,
    acks: BTreeMap<String, ToldAck>,
    running_since: Option<f64>,
    /// Only what changed. None for what is gone.
    states: BTreeMap<String, Option<Value>>,
    kept: BTreeMap<String, ToldAck>,
    visible: Vec<String>,
    /// The parts of the home screen that changed.
    home: BTreeMap<String, Value>,
    /// The opened places, in some of the steps.
    cards: Option<Vec<Value>>,
}

struct Case {
    name: String,
    states: BTreeMap<String, Option<Value>>,
    /// Where each step stands in the file, and its length.
    steps: Vec<(u64, usize)>,
}

#[expect(clippy::cast_possible_truncation, reason = "times of the cases")]
fn ms(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64
}

#[expect(clippy::cast_precision_loss, reason = "times of the cases")]
fn sec(millis: i64) -> f64 {
    millis as f64 / 1000.0
}

/// The demo shop is in Korea, as in the model.
fn day_start_of(now: i64) -> i64 {
    const DAY: i64 = 86_400_000;
    const AHEAD: i64 = 9 * 3_600_000;
    (now + AHEAD).div_euclid(DAY) * DAY - AHEAD
}

fn acks_of(told: &BTreeMap<String, ToldAck>) -> Acks {
    told.iter().map(|(id, ack)| (id.clone(), Ack { at: millis(&ack.at).unwrap(), severity: ack.severity, measure: ack.measure })).collect()
}

fn answers_of(told: &BTreeMap<String, ToldAnswer>) -> IntentAnswers {
    let answer = |(key, given): (&String, &ToldAnswer)| {
        let (set, object) = key.split_once('|').unwrap();
        ((set.to_owned(), object.to_owned()), IntentAnswer { answer: given.answer, level: given.level, at: millis(&given.at).unwrap() })
    };
    told.iter().map(answer).collect()
}

/// The model names an item and its place in one key.
fn lost_of(key: &str, told: &Value) -> Lost {
    let (item, target) = key.split_once('|').unwrap();
    let time = |name: &str| told[name].as_str().map(|at| millis(&IsoTime(at.to_owned())).unwrap());
    Lost { item_id: serde_json::from_value(json!(item)).unwrap(), target: TargetId(target.to_owned()), since: time("since"), failed_at: time("failedAt") }
}

fn told_of(lost: &Lost) -> (String, Value) {
    let time = |at: Option<i64>| at.map(|at| iso(at).unwrap());
    let item = serde_json::to_value(lost.item_id).unwrap();
    (format!("{}|{}", item.as_str().unwrap(), lost.target.0), json!({ "since": time(lost.since), "failedAt": time(lost.failed_at) }))
}

/// An entry as the model writes it.
fn told_by(entry: &Entry) -> Value {
    json!({
        "verdict": entry.verdict, "reason": entry.reason, "measure": entry.measure,
        "pending": entry.pending.iter().map(|(severity, at)| (serde_json::to_value(severity).unwrap().as_str().unwrap().to_owned(), json!(sec(*at)))).collect::<serde_json::Map<_, _>>(),
        "clearSince": entry.clear_since.map(sec), "finding": entry.finding, "ledOver": entry.led_over, "about": entry.about.iter().map(told_of).collect::<serde_json::Map<_, _>>(),
    })
}

fn entry_of(told: &Value) -> Entry {
    let time = |value: &Value| value.as_f64().map(ms);
    Entry {
        verdict: serde_json::from_value(told["verdict"].clone()).unwrap(),
        reason: serde_json::from_value(told["reason"].clone()).unwrap(),
        at: time(&told["at"]).unwrap(),
        measure: told["measure"].as_f64(),
        pending: serde_json::from_value::<BTreeMap<Severity, f64>>(told["pending"].clone())
            .unwrap()
            .into_iter()
            .map(|(severity, at)| (severity, ms(at)))
            .collect(),
        clear_since: time(&told["clearSince"]),
        finding: serde_json::from_value(told["finding"].clone()).unwrap(),
        led_over: serde_json::from_value(told["ledOver"].clone()).unwrap(),
        about: serde_json::from_value::<BTreeMap<String, Value>>(told["about"].clone()).unwrap().iter().map(|(key, lost)| lost_of(key, lost)).collect(),
    }
}

/// Where two values differ first. Numbers that came another way may differ in their last digits.
fn difference(got: &Value, told: &Value, at: &str) -> Option<String> {
    match (got, told) {
        (Value::Number(left), Value::Number(right)) => {
            let (left, right) = (left.as_f64().unwrap(), right.as_f64().unwrap());
            ((left - right).abs() > 1e-9 * left.abs().max(right.abs()).max(1.0)).then(|| format!("{at}: {left}, the model says {right}"))
        }
        (Value::Array(left), Value::Array(right)) if left.len() == right.len() => {
            left.iter().zip(right).enumerate().find_map(|(index, (left, right))| difference(left, right, &format!("{at}[{index}]")))
        }
        (Value::Object(left), Value::Object(right)) => {
            let names: BTreeSet<&String> = left.keys().chain(right.keys()).collect();
            names
                .into_iter()
                .find_map(|name| difference(left.get(name).unwrap_or(&Value::Null), right.get(name).unwrap_or(&Value::Null), &format!("{at}.{name}")))
        }
        (left, right) => (left != right).then(|| format!("{at}: {left}, the model says {right}")),
    }
}

/// What the model said. The steps stay in the file until they are played: all at once they need several gigabytes.
struct Answers {
    file: PathBuf,
    rules: Vec<Rule>,
    cases: Vec<Case>,
    _dir: TempDir,
}

fn ask_the_model(source: &str) -> Answers {
    let dir = TempDir::new();
    let file = dir.path().join("answers.jsonl");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/stage1/judge-answers.ts");
    let output = Command::new("node").arg(script).arg(source).arg(&file).output().expect("node has to be installed");
    assert!(output.status.success(), "{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    let (mut rules, mut cases) = (Vec::new(), Vec::<Case>::new());
    let mut reader = BufReader::new(File::open(&file).unwrap());
    let (mut from, mut line) = (0, String::new());
    while reader.read_line(&mut line).unwrap() > 0 {
        match serde_json::from_str(&line).unwrap() {
            Line::Rule { rule } => rules.push(*rule),
            Line::Case { case, name, states } => {
                assert_eq!(case, cases.len());
                cases.push(Case { name, states, steps: Vec::new() });
            }
            Line::Step { case } => cases[case].steps.push((from, line.len())),
        }
        from += line.len() as u64;
        line.clear();
    }
    Answers { file, rules, cases, _dir: dir }
}

fn read_step(file: &mut File, (from, length): (u64, usize)) -> Step {
    let mut line = vec![0; length];
    file.seek(SeekFrom::Start(from)).unwrap();
    file.read_exact(&mut line).unwrap();
    serde_json::from_slice(&line).unwrap()
}

/// Only demo data may have readings that never run out. The store refuses them, so they get an end that never comes.
fn with_an_end(item: &IngestItem) -> IngestItem {
    match item.clone() {
        IngestItem::Coverage(update) => {
            let stale_after = update.stale_after.or_else(|| iso(NEVER).ok());
            IngestItem::Coverage(CoverageUpdate { stale_after, ..update })
        }
        other => other,
    }
}

fn give(store: &Store, items: &[IngestItem], now: i64) {
    let source = IngestSource { kind: SourceKind::Live, collector: "model".to_owned() };
    let batch = IngestBatch { schema_version: Default::default(), source, sent_at: iso(now).unwrap(), items: items.iter().map(with_an_end).collect() };
    let taken = store.take_in(Incoming { service_id: SERVICE.to_owned(), batch, progress: None }, NEVER).unwrap();
    assert_eq!(taken.given_up, [], "what the store threw away can't be compared");
}

fn remember(store: &Store, change: impl FnOnce(Judged) -> Judged) {
    store
        .judge(SERVICE, NEVER, |_, before| {
            let Remembered { states, acks, steps, shown, unread, .. } = before.clone();
            Ok((change(Judged { states, acks, steps, shown, unread, ..Judged::default() }), ()))
        })
        .unwrap();
}

/// What happens halfway through a case, or later. It must not change anything.
#[derive(Clone, Copy, PartialEq)]
enum Halfway {
    Nothing,
    /// The app is closed and opened again.
    Closed,
    /// Nothing fits on the disk any more.
    Full,
}

/// Small batches can still fit into the last pages. This one of another service doesn't, so from here on everything waits.
fn fill(store: &Store) {
    store.fill_up();
    crate::store::add_test_service(store, FILLER);
    store.take_in(crate::store::large_test_batch(FILLER), NEVER).unwrap();
    assert!(store.waiting_since().is_some());
}

/// Plays one case. Returns how many steps there were.
fn play(model: &Answers, case: &Case, halfway: Halfway) -> Result<(usize, usize), String> {
    let mut file = File::open(&model.file).unwrap();
    let dir = TempDir::new();
    let path = dir.path().join("model.db");
    let mut store = Store::open(&path).unwrap().without_waiting_for_the_disk();
    crate::store::add_test_service(&store, SERVICE);
    let start: States = case.states.iter().map(|(id, told)| (id.clone(), entry_of(told.as_ref().unwrap()))).collect();
    if !start.is_empty() {
        remember(&store, |before| Judged { states: start, ..before });
    }
    let mut told: BTreeMap<String, Value> = BTreeMap::new();
    let mut known: BTreeMap<String, (Entry, Value)> = BTreeMap::new();
    let mut told_home: BTreeMap<String, Value> = BTreeMap::new();
    // What the store should have. If it lost them, the judgement below notices.
    let mut last_acks = Acks::new();
    let mut places = 0;
    let middle = case.steps.len() / 2;
    let change_at = if halfway == Halfway::Full { middle.max(case.steps.len().saturating_sub(STEPS_IN_MEMORY)) } else { middle };
    for (index, place) in case.steps.iter().enumerate() {
        let step = read_step(&mut file, *place);
        let now = ms(step.now);
        step.connected.iter().for_each(|id| connect_test_project(&store, SERVICE, id));
        match halfway {
            _ if index != change_at => {}
            Halfway::Nothing => {}
            Halfway::Closed => {
                drop(store);
                store = Store::open(&path).unwrap().without_waiting_for_the_disk();
            }
            Halfway::Full => fill(&store),
        }
        step.batches.iter().for_each(|items| give(&store, items, now));
        let acks = acks_of(&step.acks);
        if last_acks != acks {
            remember(&store, |before| Judged { acks, ..before });
        }
        let answers = answers_of(&step.answers);
        let chosen: Vec<&Rule> = step.rules.iter().map(|index| &model.rules[*index]).collect();
        // The two hours of waiting have a test of their own: for the store no time passes here.
        let judged = store.judge(SERVICE, NEVER, |view, before| {
            let world = World::read(view, SERVICE, now, step.running_since.map(ms))?;
            let input = Input { world: &world, rules: &chosen, rules_off: &step.rules_off, answers: &answers, acks: &before.acks };
            let states = tick(&input, &before.states)?;
            let shown: Vec<String> = visible(&input, &states)?.into_iter().map(|finding| finding.id).collect();
            let moment = Moment { now, day_start: day_start_of(now), starting: false };
            let (home, judged) = look(&input, &states, before, moment, ALL_OF_IT)?;
            let kept = judged.acks.clone();
            let targets: Vec<&str> = step.cards.iter().flatten().filter_map(|card| card["target"].as_str()).collect();
            let cards = if targets.is_empty() { Vec::new() } else { details(&input, &states, &before.steps, moment, &targets)? };
            Ok((judged, (states, kept, shown, home, cards)))
        });
        let ((states, kept, shown, home, cards), given_up) = judged.map_err(|error| format!("{}, step {index}: {error}", case.name))?;
        assert_eq!(given_up, [], "what the store threw away can't be compared");
        for (id, entry) in &step.states {
            match entry {
                Some(entry) => told.insert(id.clone(), entry.clone()),
                None => told.remove(id),
            };
        }
        let wrong = |what: String| Err(format!("{}, step {index} at {}: {what}", case.name, iso(now).unwrap().0));
        if let Some(id) = states.keys().find(|id| !told.contains_key(*id)).or_else(|| told.keys().find(|id| !states.contains_key(*id))) {
            return wrong(format!("{id} is here: {}, in the model: {}", states.contains_key(id), told.contains_key(id)));
        }
        for (id, entry) in &states {
            if entry.at != now {
                return wrong(format!("{id} was not looked at"));
            }
            let entry = Entry { at: 0, ..entry.clone() };
            if known.get(id).is_none_or(|(known, _)| *known != entry) {
                let value = told_by(&entry);
                known.insert(id.clone(), (entry, value));
            } else if !step.states.contains_key(id) {
                continue;
            }
            if let Some(difference) = difference(&known[id].1, &told[id], "") {
                return wrong(format!("{id}{difference}\n    here {}\n    model {}", known[id].1, told[id]));
            }
        }
        if shown != step.visible {
            return wrong(format!("shown is {shown:?}, the model shows {:?}", step.visible));
        }
        if kept != acks_of(&step.kept) {
            return wrong(format!("the answers {kept:?} stay, in the model {:?}", step.kept.keys()));
        }
        told_home.extend(step.home);
        let home = serde_json::to_value(home).unwrap();
        for (part, told) in &told_home {
            if let Some(difference) = difference(&home[part.as_str()], told, "") {
                return wrong(format!("{part}{difference}\n    here {}\n    model {told}", home[part.as_str()]));
            }
        }
        for told in step.cards.iter().flatten() {
            places += 1;
            let Some(card) = cards.iter().find(|card| told["target"] == json!(card.target)) else {
                return wrong(format!("{} can't be opened", told["target"]));
            };
            let card = serde_json::to_value(card).unwrap();
            for part in ["label", "trends", "facts", "lists", "coverage", "notes"] {
                if let Some(difference) = difference(&card[part], &told[part], "") {
                    return wrong(format!("{} {part}{difference}\n    here {}\n    model {}", told["target"], card[part], told[part]));
                }
            }
        }
        last_acks = kept;
    }
    Ok((case.steps.len(), places))
}

fn compare(source: &str, least: usize) {
    let answers = ask_the_model(source);
    let cases = &answers.cases;
    // The longest first, so that none is left over at the end for one thread alone.
    let mut order: Vec<usize> = (0..cases.len()).collect();
    order.sort_by_key(|index| Reverse(cases[*index].steps.len()));
    let next = AtomicUsize::new(0);
    let work = || {
        let mut results = Vec::new();
        loop {
            let Some(&index) = order.get(next.fetch_add(1, Ordering::Relaxed)) else { return results };
            let case = &cases[index];
            let halfway = [Halfway::Closed, Halfway::Full, Halfway::Nothing][index % 3];
            results.push(play(&answers, case, halfway));
        }
    };
    let results: Vec<Result<(usize, usize), String>> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..THREADS).map(|_| scope.spawn(work)).collect();
        threads.into_iter().flat_map(|thread| thread.join().unwrap()).collect()
    });
    let wrong: Vec<&String> = results.iter().filter_map(|result| result.as_ref().err()).collect();
    let shown: Vec<String> = wrong.iter().take(8).map(|text| text.chars().take(3000).collect()).collect();
    assert!(wrong.is_empty(), "{source}: {} of {} cases differ\n{}", wrong.len(), cases.len(), shown.join("\n"));
    let (steps, places) = results.iter().flatten().fold((0, 0), |(steps, places), one| (steps + one.0, places + one.1));
    assert!(places > 0, "no opened place was compared");
    assert!(steps >= least, "only {steps} steps were compared");
}

#[test]
fn the_demos_are_judged_like_in_the_model() {
    compare("demos", 400);
}

#[test]
fn the_tests_of_the_rules_are_judged_like_in_the_model() {
    compare("selftest", 1900);
}

#[test]
fn the_tests_of_the_home_screen_are_judged_like_in_the_model() {
    compare("home-data.test", 2800);
    compare("read-again.test", 17_000);
    compare("limits.test", 700);
    compare("map.test", 450);
}

#[test]
fn the_scenes_are_judged_like_in_the_model() {
    compare("scenes.test", 28_000);
}

#[test]
fn the_scenes_of_the_review_are_judged_like_in_the_model() {
    compare("scenes-review.test", 16_000);
}

/// The seeds change every day. The name of a case that differs tells its seed.
#[test]
fn random_situations_are_judged_like_in_the_model() {
    compare("random", 11_000);
}

#[test]
fn long_runs_are_judged_like_in_the_model() {
    compare("timing", 12_000);
}

/// Judged at uneven times, most of them right at a limit. The seeds change every day here too.
#[test]
fn moments_at_the_edge_of_a_time_are_judged_like_in_the_model() {
    compare("edges", 12_000);
}
