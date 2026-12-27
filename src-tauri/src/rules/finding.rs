//! What a finding says: its sentences, the numbers behind it, and the question it asks.

use std::collections::BTreeMap;

use super::acks::acknowledged_at;
use super::conditions::{Value, Values};
use super::engine::Judgement;
use super::values::{Context, list_def, millis_in, text_of, window_of};
use crate::contracts::common::{Confidence, IsoTime, Message, MessageParam, Nature, NodeId, Severity, TargetId};
use crate::contracts::ingest::{EventKind, Scalar};
use crate::contracts::rules::{EvidenceDef, MessageDef, ParamDef, ParamType, ParamValue, RuleSource, SourceId, TargetRef, ValueDef};
use crate::contracts::screen::{Counts, Evidence, EvidenceCompare, Finding, FindingStatus, IntentQuestion, QuestionSubject};
use crate::store::{Ack, StoreError, id_of, iso, time};
use crate::texts;

/// A deployment this long before the start is shown next to the problem.
const RELATED_DEPLOY: i64 = 30 * 60_000;

/// When and how a finding opens or goes on.
pub struct Opening<'a> {
    pub severity: Severity,
    pub previous: Option<&'a Finding>,
    pub started_at: i64,
    pub reopened: u32,
    pub ack: Option<Ack>,
}

/// The name of the value a parameter stands for.
fn name_in(def: &ParamDef) -> Option<&str> {
    match &def.value {
        ParamValue::Text(text) => text.strip_prefix('$'),
        ParamValue::Number(_) => None,
    }
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a count of requests; `as` keeps what is out of range at the limit")]
fn count(number: f64) -> u32 {
    number.round() as u32
}

impl Context<'_> {
    pub fn id(&self) -> String {
        id_of(&self.rule.id, self.target, self.group.as_deref())
    }

    pub fn source(&self) -> Result<SourceId, StoreError> {
        let found = match &self.rule.source {
            RuleSource::One(source) => Some(*source),
            RuleSource::PerKind(all) => all.get(&self.kind).copied(),
        };
        found.ok_or_else(|| StoreError::Other(format!("{} has no source for one of its places", self.rule.id)))
    }

    fn param(&self, def: &ParamDef, values: &Values) -> Result<Option<MessageParam>, StoreError> {
        let scalar = match (name_in(def), &def.value) {
            (Some("self"), _) => Scalar::Text(self.target.to_owned()),
            (Some(name), _) => match values.get(name) {
                Some(Value::Known(scalar)) => scalar.clone(),
                _ => return Ok(None),
            },
            (None, ParamValue::Number(number)) => Scalar::Number(*number),
            (None, ParamValue::Text(text)) => Scalar::Text(text.clone()),
        };
        let number = if let Scalar::Number(number) = &scalar { Some(*number) } else { None };
        Ok(match def.r#type {
            // A rule knows how long ago something was. A sentence says when.
            ParamType::Time => match number {
                Some(age) => Some(MessageParam::Time(iso(self.world.now - millis_in(age))?)),
                None => Some(MessageParam::Time(IsoTime(text_of(&scalar)))),
            },
            ParamType::Text => Some(MessageParam::Text(text_of(&scalar))),
            ParamType::Node => Some(MessageParam::Node(NodeId(text_of(&scalar)))),
            ParamType::Term => Some(MessageParam::Term(text_of(&scalar))),
            ParamType::Message => Some(MessageParam::Message(Box::new(Message::new(&text_of(&scalar))))),
            ParamType::Count => number.map(MessageParam::Count),
            ParamType::Percent => number.map(MessageParam::Percent),
            ParamType::Times => number.map(MessageParam::Times),
            ParamType::Ms => number.map(MessageParam::Ms),
            ParamType::Bytes => number.map(MessageParam::Bytes),
            ParamType::Days => number.map(MessageParam::Days),
            ParamType::Duration => number.map(MessageParam::Duration),
        })
    }

    fn message(&self, def: &MessageDef, values: &Values) -> Result<Message, StoreError> {
        let wanted = def.key.replace("{group}", self.group.as_deref().unwrap_or_default());
        let key = def.fallback_key.as_ref().filter(|_| !texts::has(&wanted)).cloned().unwrap_or(wanted);
        let mut params = BTreeMap::new();
        for (name, item) in def.params.iter().flatten() {
            if let Some(found) = self.param(item, values)? {
                params.insert(name.clone(), found);
            }
        }
        Ok(Message { key, params: (!params.is_empty()).then_some(params) })
    }

    /// "30 of 124" for a share. A share alone looks the same for 1 of 2 and 100 of 200.
    fn counts(&self, def: &ParamDef, values: &Values) -> Option<Counts> {
        let name = name_in(def).filter(|_| def.r#type == ParamType::Percent)?;
        let ValueDef::Divide { divide: [part, whole] } = self.rule.values.get(name)? else { return None };
        Some(Counts { part: count(values.get(part)?.number()?), of: count(values.get(whole)?.number()?) })
    }

    fn compare(&self, def: &EvidenceDef, values: &Values) -> Result<Option<EvidenceCompare>, StoreError> {
        let Some(compare) = &def.compare else { return Ok(None) };
        let Some(value) = self.param(&compare.value, values)? else { return Ok(None) };
        Ok(Some(EvidenceCompare {
            label: self.message(&compare.label, values)?,
            value,
            window_sec: name_in(&compare.value).and_then(|name| window_of(self.rule, name)),
            counts: self.counts(&compare.value, values),
        }))
    }

    fn evidence(&self, values: &Values, opened: &[Evidence]) -> Result<Vec<Evidence>, StoreError> {
        let mut all = Vec::new();
        for def in &self.rule.evidence {
            let Some(value) = self.param(&def.value, values)? else { continue };
            let label = self.message(&def.label, values)?;
            // What it is compared with stays as it was at the opening: later the trouble itself moves into the span before.
            let before = opened.iter().find(|item| item.label.key == label.key).and_then(|item| item.compare.clone());
            let compare = if before.is_some() { before } else { self.compare(def, values)? };
            let source = match name_in(&def.value).and_then(|name| self.rule.values.get(name)) {
                Some(ValueDef::Metric { metric, on, .. }) => self.target_for(*on).map(|target| (metric.clone(), TargetId(target.to_owned()))),
                _ => None,
            };
            let (metric, target) = source.unzip();
            let window_sec = name_in(&def.value).and_then(|name| window_of(self.rule, name));
            all.push(Evidence { label, value, window_sec, compare, counts: self.counts(&def.value, values), metric, target });
        }
        Ok(all)
    }

    fn question(&self) -> Result<Option<IntentQuestion>, StoreError> {
        let Some((question, def)) = self.rule.question.as_ref().zip(list_def(self.rule)) else { return Ok(None) };
        let mut subjects = Vec::new();
        for object in self.listed(def)?.unwrap_or_default() {
            let given = self.answer_for(def, &object);
            let answered_at = given.map(|given| iso(given.at)).transpose()?;
            subjects.push(QuestionSubject { key: object.key, label: object.label, answer: given.map(|given| given.answer), answered_at });
        }
        Ok(Some(IntentQuestion { mode: question.mode, prompt: Message::new(&question.prompt.key), subjects }))
    }

    fn related_events(&self, start: i64) -> Result<Vec<String>, StoreError> {
        if self.rule.nature == Nature::Preventive {
            return Ok(Vec::new());
        }
        let events = self.world.view.events_between(self.world.service, start - RELATED_DEPLOY, start)?;
        let is_deploy = |kind| matches!(kind, EventKind::DeploymentLive | EventKind::FunctionDeployed);
        Ok(events.into_iter().filter(|event| is_deploy(event.kind)).map(|event| event.id).collect())
    }

    /// The times in a title are those of the start. A deployment that comes later did not cause what was there before it.
    fn title(&self, judged: &Judgement<'_>, previous: Option<&Finding>) -> Result<Message, StoreError> {
        let learning = self.rule.learning_title.as_ref().filter(|_| judged.is_learning);
        let fresh = self.message(learning.unwrap_or(&self.rule.title), &judged.values)?;
        // A problem that comes back has a deployment of its own.
        let Some(previous) = previous.filter(|previous| previous.status == FindingStatus::Open && previous.title.key == fresh.key) else { return Ok(fresh) };
        let is_time = |param: &MessageParam| matches!(param, MessageParam::Time(_));
        let times = previous.title.params.iter().flatten().filter(|(_, param)| is_time(param)).map(|(name, param)| (name.clone(), param.clone()));
        let params: BTreeMap<String, MessageParam> = fresh.params.into_iter().flatten().chain(times).collect();
        Ok(Message { key: fresh.key, params: (!params.is_empty()).then_some(params) })
    }

    pub fn build(&self, judged: &Judgement<'_>, opening: &Opening<'_>) -> Result<Finding, StoreError> {
        let Self { world, rule, target, .. } = self;
        let Opening { severity, previous, ack, .. } = *opening;
        let start = previous.map_or(Ok(opening.started_at), |previous| time(&previous.started_at))?;
        let targets = rule.highlight.iter().flat_map(|place| match place {
            TargetRef::Itself(_) => vec![*target],
            TargetRef::Kind { kind } => world.targets_of(*kind),
        });
        let began = rule.began.as_ref().and_then(|name| judged.values.get(name)).and_then(Value::number);
        let began_at = match previous.and_then(|previous| previous.began_at.clone()) {
            Some(known) => Some(known),
            None => began.map(|age| iso(world.now - millis_in(age))).transpose()?,
        };
        Ok(Finding {
            id: self.id(),
            rule_id: rule.id.clone(),
            source: self.source()?,
            nature: rule.nature,
            severity,
            peak_severity: previous.map_or(severity, |previous| previous.peak_severity.max(severity)),
            confidence: rule.confidence,
            status: FindingStatus::Open,
            targets: targets.map(|target| TargetId(target.to_owned())).collect(),
            title: self.title(judged, previous)?,
            recovery: None,
            impact: self.message(&rule.impact, &judged.values)?,
            doubt: (rule.confidence == Confidence::Suspected).then(|| Message::new(&format!("rule.{}.doubt", rule.id))),
            evidence: self.evidence(&judged.values, previous.map_or(&[], |previous| &previous.evidence))?,
            docs: rule.docs.clone(),
            question: self.question()?,
            related_event_ids: self.related_events(start)?,
            started_at: iso(start)?,
            began_at,
            updated_at: iso(world.now)?,
            resolved_at: None,
            // What was folded comes out again by itself when it gets worse.
            folded_at: previous.filter(|previous| severity <= previous.severity).and_then(|previous| previous.folded_at.clone()),
            acknowledged_at: acknowledged_at(ack.as_ref(), severity, self.measure(&judged.values)).map(iso).transpose()?,
            unconfirmed_since: None,
            reopened: opening.reopened,
        })
    }

    /// The value that says how bad it is.
    pub fn measure(&self, values: &Values) -> Option<f64> {
        values.get(self.rule.worse_by.as_ref()?)?.number()
    }
}
