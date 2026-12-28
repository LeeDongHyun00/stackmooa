//! The values a rule names, read for one place at one moment.

use std::collections::BTreeSet;

use super::about;
use super::conditions::{Value, Values, names_in};
use super::world::World;
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::{InventoryObject, ObjectLevel, Scalar};
use crate::contracts::rules::{Aggregation, Condition, EventRead, Rule, Split, SplitSide, TargetKind, TargetRef, UsualPick, ValueDef};
use crate::contracts::screen;
use crate::store::{Answer, IntentAnswer, IntentAnswers, Labels, Lost, MIN_KNOWN_RATIO, MetricQuery, ShareQuery, Span, StoreError, Why, millis};

const SECOND: i64 = 1000;

/// One rule at one place.
#[derive(Clone)]
pub struct Context<'a> {
    pub world: &'a World<'a>,
    pub rule: &'a Rule,
    pub kind: TargetKind,
    pub target: &'a str,
    /// Set if every group of a list is judged by itself.
    pub group: Option<String>,
    pub answers: &'a IntentAnswers,
    /// What the rule can't read now, and what its open problem was about before. Only for rules about lost reads.
    pub about: Vec<Lost>,
}

/// The list a rule is about, if it has one.
#[derive(Clone, Copy)]
pub struct ListDef<'a> {
    set: &'a str,
    levels: &'a [ObjectLevel],
    on: Option<TargetRef>,
}

pub fn list_def(rule: &Rule) -> Option<ListDef<'_>> {
    rule.values.values().find_map(as_list)
}

fn as_list(def: &ValueDef) -> Option<ListDef<'_>> {
    match def {
        ValueDef::Objects { objects, levels, on } => Some(ListDef { set: objects, levels, on: *on }),
        _ => None,
    }
}

#[expect(clippy::cast_precision_loss, reason = "a span of time in milliseconds is far below 2^53")]
pub fn seconds(millis: i64) -> f64 {
    millis as f64 / 1000.0
}

/// A length of time a value holds in seconds.
#[expect(clippy::cast_possible_truncation, reason = "a length of time in milliseconds fits; `as` keeps what would not at the largest value")]
pub fn millis_in(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64
}

fn window(seconds: u32) -> i64 {
    i64::from(seconds) * SECOND
}

const fn rank(level: ObjectLevel) -> u8 {
    match level {
        ObjectLevel::Info => 1,
        ObjectLevel::Warn => 2,
        ObjectLevel::Error => 3,
    }
}

/// The values, and whether one that decides is still being learnt.
pub struct ReadValues {
    pub values: Values,
    pub is_learning: bool,
}

/// The values one value is made of.
fn used_by(def: &ValueDef) -> Vec<&str> {
    match def {
        ValueDef::Divide { divide: names } | ValueDef::Least { least: names } => names.iter().map(String::as_str).collect(),
        ValueDef::Multiply { multiply: (name, _) } => vec![name],
        ValueDef::Usual { usual, .. } => vec![usual],
        ValueDef::Metric { split: Some(split), .. } => vec![&split.at],
        _ => Vec::new(),
    }
}

/// The values the rule judges by. The others are only evidence: not knowing them must not change the verdict.
fn judged_by(rule: &Rule) -> BTreeSet<&str> {
    let levels = rule.levels.iter().chain(rule.learning_levels.iter().flatten()).map(|level| &level.when);
    let conditions = [&rule.applies_when, &rule.minimum, &rule.hold_when, &rule.recovered_when].into_iter().flatten().chain(levels);
    names_from(rule, conditions)
}

/// Whether the rule applies is asked of facts alone, like a plan or a setting. Then "no" means that there is nothing to watch any more, not that
/// some time has passed.
pub fn applies_by_facts(rule: &Rule) -> bool {
    let names = names_from(rule, rule.applies_when.iter());
    !names.is_empty() && names.into_iter().all(|name| matches!(rule.values.get(name), Some(ValueDef::Fact { .. })))
}

/// The values these conditions ask for, and those they are worked out from.
fn names_from<'r>(rule: &'r Rule, conditions: impl Iterator<Item = &'r Condition>) -> BTreeSet<&'r str> {
    let mut open: Vec<&str> = conditions.flat_map(names_in).collect();
    let mut found = BTreeSet::new();
    while let Some(name) = open.pop() {
        if found.insert(name) {
            open.extend(rule.values.get(name).into_iter().flat_map(used_by));
        }
    }
    found
}

fn arithmetic(left: &Value, right: &Value, work: impl FnOnce(f64, f64) -> Option<f64>) -> Value {
    if *left == Value::Unknown || *right == Value::Unknown {
        return Value::Unknown;
    }
    left.number().zip(right.number()).and_then(|(left, right)| work(left, right)).into()
}

/// The smaller of two numbers. If one is nothing it is the other.
fn least(left: &Value, right: &Value) -> Value {
    if *left == Value::Unknown || *right == Value::Unknown {
        return Value::Unknown;
    }
    [left, right].into_iter().filter_map(Value::number).reduce(f64::min).into()
}

fn value_of(answer: Answer) -> Value {
    match answer {
        Answer::Known(number) => number.into(),
        Answer::Unknown(_) => Value::Unknown,
    }
}

impl<'a> Context<'a> {
    pub fn target_for(&self, on: Option<TargetRef>) -> Option<&'a str> {
        match on {
            None | Some(TargetRef::Itself(_)) => Some(self.target),
            Some(TargetRef::Kind { kind }) => self.world.nearest(self.target, self.world.targets_of(kind)).first().copied(),
        }
    }

    pub fn values(&self) -> Result<ReadValues, StoreError> {
        let decisive = judged_by(self.rule);
        let mut read = ReadValues { values: Values::new(), is_learning: false };
        for name in self.rule.values.keys() {
            self.fill_in(name, &decisive, &mut read)?;
        }
        Ok(read)
    }

    /// Reads a value after those it is made of.
    fn fill_in(&self, name: &str, decisive: &BTreeSet<&str>, read: &mut ReadValues) -> Result<(), StoreError> {
        let Some(def) = self.rule.values.get(name).filter(|_| !read.values.contains_key(name)) else { return Ok(()) };
        // Should values ever be made of each other, the circle ends here.
        read.values.insert(name.to_owned(), Value::Unknown);
        for source in used_by(def) {
            self.fill_in(source, decisive, read)?;
        }
        let value = match def {
            ValueDef::Usual { usual, pick } => self.usual(usual, *pick)?.map_or_else(
                || {
                    read.is_learning |= decisive.contains(name);
                    Value::Unknown
                },
                Value::from,
            ),
            other => self.value(other, &read.values)?,
        };
        read.values.insert(name.to_owned(), value);
        Ok(())
    }

    fn value(&self, def: &ValueDef, values: &Values) -> Result<Value, StoreError> {
        let of = |name: &String| values.get(name).unwrap_or(&Value::Unknown);
        let World { view, service, now, .. } = *self.world;
        Ok(match def {
            ValueDef::Divide { divide: [part, whole] } => arithmetic(of(part), of(whole), |part, whole| (whole != 0.0).then(|| part / whole)),
            ValueDef::Multiply { multiply: (name, times) } => arithmetic(of(name), &Value::from(*times), |value, times| Some(value * times)),
            ValueDef::Least { least: [left, right] } => least(of(left), of(right)),
            ValueDef::Coverage { read, .. } => about::value_of(self.world, self.rule, &self.about, *read),
            ValueDef::Objects { .. } => {
                let counted = as_list(def).map_or(Ok(None), |list| self.objects(list))?;
                #[expect(clippy::cast_precision_loss, reason = "a list has far less than 2^53 objects")]
                counted.map_or(Value::Unknown, |objects| Value::from(objects.len() as f64))
            }
            ValueDef::Metric { split, on, .. } => self.target_for(*on).map_or(Ok(Value::Unknown), |target| self.metric(def, split.as_ref(), target, values))?,
            ValueDef::ShareBefore { share_before: [part, whole], before_sec, at_least, within_sec, dims, on } => {
                let Some(target) = self.target_for(*on) else { return Ok(Value::Unknown) };
                let asked = ShareQuery {
                    part: part.clone(),
                    whole: whole.clone(),
                    target: target.to_owned(),
                    dims: dims.clone().unwrap_or_default(),
                    before: window(*before_sec),
                    at_least: f64::from(*at_least),
                    within: window(*within_sec),
                    now,
                };
                value_of(view.share_before(service, &asked)?)
            }
            ValueDef::Fact { fact, on } => {
                let Some(target) = self.target_for(*on) else { return Ok(Value::Unknown) };
                view.fact(service, fact, target, now)?.map_or(Value::Unknown, |found| found.value.map_or(Value::Nothing, Value::Known))
            }
            ValueDef::Event { event, read, within_sec, on } => {
                let Some(target) = self.target_for(*on) else { return Ok(Value::Unknown) };
                let events = view.events(service, *event, target, window(*within_sec), now)?;
                let age = |at| millis(at).map(|at| seconds(now - at));
                let open = events.iter().filter(|event| event.end_at.as_ref().and_then(millis).is_none_or(|end| end > now));
                #[expect(clippy::cast_precision_loss, reason = "far less than 2^53 events")]
                match read {
                    EventRead::Count => Value::from(events.len() as f64),
                    EventRead::Open => Value::from(open.count() as f64),
                    EventRead::OpenSec => open.filter_map(|event| age(&event.at)).reduce(f64::max).into(),
                    EventRead::AgeSec => events.iter().filter_map(|event| age(&event.at)).reduce(f64::min).into(),
                }
            }
            // `fill_in` reads it: there "still being learnt" is told apart from "not known".
            ValueDef::Usual { .. } => Value::Unknown,
        })
    }

    fn metric(&self, def: &ValueDef, split: Option<&Split>, target: &str, values: &Values) -> Result<Value, StoreError> {
        let ValueDef::Metric { metric, agg, window_sec, offset_sec, dims, min_known, .. } = def else { return Ok(Value::Unknown) };
        let World { view, service, now, .. } = *self.world;
        let split = match split.map(|split| (split.side, values.get(&split.at).unwrap_or(&Value::Unknown))) {
            Some((_, Value::Unknown)) => return Ok(Value::Unknown),
            Some((side, age)) => match age.number() {
                Some(age) => Some((now - millis_in(age), side)),
                // Nothing splits the time: there is no time before it, and the time after it is all of the span.
                None if side == SplitSide::Before => return Ok(Value::Nothing),
                None => None,
            },
            None => None,
        };
        let span = Span {
            agg: *agg,
            window: window(*window_sec),
            offset: window(offset_sec.unwrap_or_default()),
            now,
            min_known: min_known.unwrap_or(MIN_KNOWN_RATIO),
            split,
        };
        Ok(value_of(view.metric(service, &query(metric, target, dims.as_ref()), &span)?))
    }

    /// None while it is still being learnt.
    fn usual(&self, name: &str, pick: Option<UsualPick>) -> Result<Option<f64>, StoreError> {
        let Some(ValueDef::Metric { metric, on, dims, window_sec, .. }) = self.rule.values.get(name) else {
            return Err(StoreError::Other(format!("{}: only a metric has a usual value", self.rule.id)));
        };
        let Some(target) = self.target_for(*on) else { return Ok(None) };
        let World { view, service, now, .. } = *self.world;
        view.usual(service, &query(metric, target, dims.as_ref()), window(*window_sec), now, pick.unwrap_or(UsualPick::Max))
    }

    /// The objects the rule is about, those the user meant to be so included. None if the list was not read, or only in part and nothing was found.
    pub fn listed(&self, def: ListDef<'_>) -> Result<Option<Vec<InventoryObject>>, StoreError> {
        let Some(target) = self.target_for(def.on) else { return Ok(None) };
        let Some(found) = self.world.view.objects(self.world.service, def.set, target, self.world.now)? else { return Ok(None) };
        let is_mine = |object: &InventoryObject| def.levels.contains(&object.level) && self.group.as_ref().is_none_or(|group| *group == object.group_key);
        let objects: Vec<InventoryObject> = found.objects.into_iter().map(|one| one.object).filter(is_mine).collect();
        Ok((!objects.is_empty() || found.is_complete).then_some(objects))
    }

    /// The objects the rule counts.
    pub fn objects(&self, def: ListDef<'_>) -> Result<Option<Vec<InventoryObject>>, StoreError> {
        let is_intended = |object: &InventoryObject| self.answer_for(def, object).is_some_and(|given| given.answer == screen::Answer::Intended);
        Ok(self.listed(def)?.map(|objects| objects.into_iter().filter(|object| !is_intended(object)).collect()))
    }

    /// If the level rose since the answer, the answer no longer counts and the question is asked again.
    pub fn answer_for(&self, def: ListDef<'_>, object: &InventoryObject) -> Option<IntentAnswer> {
        let found = self.answers.get(&(def.set.to_owned(), object.key.clone()))?;
        (rank(object.level) <= rank(found.level)).then_some(*found)
    }

    /// One reason why a value is not known. If data comes but does not fill the span yet, it is still warming up.
    pub fn why_unknown(&self) -> Result<StatusReason, StoreError> {
        let decisive = judged_by(self.rule);
        let mut reasons = Vec::new();
        for (_, def) in self.rule.values.iter().filter(|(name, _)| decisive.contains(name.as_str())) {
            let ValueDef::Metric { metric, on, dims, .. } = def else { continue };
            reasons.push(match self.target_for(*on) {
                Some(target) => self.world.view.why_no_metric(self.world.service, &query(metric, target, dims.as_ref()), self.world.now)?,
                None => Some(Why::NotCheckedYet),
            });
        }
        Ok(if reasons.contains(&Some(Why::NoNewData)) {
            StatusReason::NoNewData
        } else if reasons.is_empty() || reasons.iter().any(Option::is_some) {
            StatusReason::NotCheckedYet
        } else {
            StatusReason::WarmingUp
        })
    }

    /// How far the numbers were read that say whether an open problem goes on. A value stands for its own length after it, too. None without numbers.
    pub fn seen_until(&self) -> Result<Option<i64>, StoreError> {
        let rule = self.rule;
        let names = match &rule.hold_when {
            Some(hold) => names_from(rule, std::iter::once(hold)),
            None => names_from(rule, rule.levels.iter().map(|level| &level.when)),
        };
        let World { view, service, now, .. } = *self.world;
        let mut seen = None;
        for def in names.into_iter().filter_map(|name| rule.values.get(name)) {
            let ValueDef::Metric { metric, on, dims, .. } = def else { continue };
            let Some(target) = self.target_for(*on) else { continue };
            let query = query(metric, target, dims.as_ref());
            let until = view.read_until(service, &query, now)? + view.step_of(service, &query, now)?.unwrap_or_default();
            seen = Some(seen.map_or(until, |least: i64| least.min(until)));
        }
        Ok(seen)
    }

    /// Did what splits the time (a deployment) happen only moments ago? Then nothing is known about the time after it, though everything is being read.
    pub fn is_just_split(&self, values: &Values) -> Result<bool, StoreError> {
        for def in self.rule.values.values() {
            let ValueDef::Metric { metric, on, dims, split: Some(Split { at, side: SplitSide::After }), .. } = def else { continue };
            let Some(age) = values.get(at).and_then(Value::number) else { continue };
            let Some(target) = self.target_for(*on) else { continue };
            let query = query(metric, target, dims.as_ref());
            let World { view, service, now, .. } = *self.world;
            if view.why_no_metric(service, &query, now)?.is_some() {
                continue;
            }
            let step = view.step_of(service, &query, now)?.unwrap_or_default();
            if view.read_until(service, &query, now)? - (now - millis_in(age)) < step {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

pub fn query(metric: &str, target: &str, dims: Option<&Labels>) -> MetricQuery {
    MetricQuery { metric: metric.to_owned(), target: target.to_owned(), dims: dims.cloned().unwrap_or_default() }
}

/// Over how long a value looks. A calculated one looks as far as what it is made of. None if it looks at no span.
pub fn window_of(rule: &Rule, name: &str) -> Option<u32> {
    match rule.values.get(name)? {
        ValueDef::Metric { agg: Aggregation::Last, .. } => None,
        ValueDef::Metric { window_sec, .. } => Some(*window_sec),
        ValueDef::Event { read: EventRead::Count, within_sec, .. } => Some(*within_sec),
        def @ (ValueDef::Divide { .. } | ValueDef::Multiply { .. } | ValueDef::Least { .. } | ValueDef::Usual { .. }) => {
            used_by(def).first().and_then(|source| window_of(rule, source))
        }
        _ => None,
    }
}

/// The text of a scalar in a sentence.
pub fn text_of(scalar: &Scalar) -> String {
    match scalar {
        Scalar::Bool(value) => value.to_string(),
        Scalar::Number(value) => value.to_string(),
        Scalar::Text(value) => value.clone(),
    }
}
