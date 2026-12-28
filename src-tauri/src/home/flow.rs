//! The values of each road. A road shows only its own values. Where they come from is data: docs/stage1/registry/roads.json.
//! The model is scripts/stage1/lib/flow.ts.

use super::Home;
use super::seen::{MINUTE, caller_labels};
use crate::contracts::common::{Nature, Verdict};
use crate::contracts::ingest::{Caller, FlowEdge, FlowNode, NodeKind, Presence};
use crate::contracts::registry::{RoadEntry, RoadFailures, RoadSource};
use crate::contracts::rules::{Aggregation, ParamValue, Rule, TargetKind, ValueDef};
use crate::contracts::screen::{Counts, EdgeFlow, Finding, FindingStatus, FlowBasis, RoadProblem, TargetState};
use crate::rules::{Context, evaluate, looks_bad, query, seconds, target_of};
use crate::store::{Labels, StoreError, id_of};

pub const WINDOW: i64 = 5 * MINUTE;
/// The only definition of "slow". Its limits stand in the rule file.
const SLOW_RULE: &str = "sb-4.slow";
/// Failures it takes to paint a road. One or two stay in the ratio only.
const FAILURES_TO_PAINT: f64 = 3.0;
const FAILURE_METRICS: [&str; 2] = ["http.server_errors", "http.timeouts"];
const TIME_METRICS: [&str; 1] = ["http.latency_ms"];

/// A road with both of its ends and what the register says of it.
struct Road<'a> {
    edge: &'a FlowEdge,
    from: &'a FlowNode,
    to: &'a FlowNode,
    entry: &'static RoadEntry,
}

struct Counted {
    requests: f64,
    /// None if they can't be told.
    errors: Option<f64>,
    is_guessed: bool,
}

/// What was decided about each place, and the problems that are shown.
#[derive(Clone, Copy)]
pub struct Decided<'a> {
    pub states: &'a [TargetState],
    pub findings: &'a [Finding],
}

/// As the model rounds: a half goes up.
pub fn rounded(value: f64) -> f64 {
    (value + 0.5).floor()
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "never negative; `as` keeps what is too large at the limit")]
pub fn whole(value: f64) -> u32 {
    rounded(value) as u32
}

fn thousandth(value: f64) -> f64 {
    rounded(value * 1000.0) / 1000.0
}

/// What the number of a problem (its first evidence) counts: failures, time or something else.
fn measures_of(rule: &Rule) -> Option<&str> {
    let ParamValue::Text(name) = &rule.evidence.first()?.value.value else { return None };
    let mut name = name.strip_prefix('$')?;
    // A rule can't have more steps than values, so a circle ends.
    for _ in 0..=rule.values.len() {
        match rule.values.get(name)? {
            ValueDef::Metric { metric, .. } => return Some(metric),
            ValueDef::Divide { divide: [part, _] } => name = part,
            _ => return None,
        }
    }
    None
}

impl Home<'_> {
    fn road<'e>(&'e self, edge: &'e FlowEdge) -> Option<Road<'e>> {
        Some(Road { edge, from: self.roads.node(&edge.from.0)?, to: self.roads.node(&edge.to.0)?, entry: self.roads.entry(edge)? })
    }

    /// Where the numbers of the road are counted.
    fn counted_at<'e>(&'e self, road: &Road<'e>) -> Option<&'e FlowNode> {
        match road.entry.source {
            RoadSource::Callers | RoadSource::To => Some(road.to),
            RoadSource::From => Some(road.from),
            // Only the functions of the same project. Another project's visitors are not this site's.
            RoadSource::Functions => self.roads.nodes.iter().find(|node| node.kind == NodeKind::VercelFunctions && node.group_id == road.to.group_id),
            RoadSource::None => None,
        }
    }

    /// Is the place read now? If not, values from before the cut are not values of now.
    fn is_readable(&self, node: &FlowNode) -> bool {
        node.presence == Presence::Present && self.unreadable(&node.id.0, TargetKind::Node(node.kind)).is_none()
    }

    fn sum(&self, metric: &str, target: &str, window: i64, caller: Option<Caller>) -> Result<Option<f64>, StoreError> {
        self.metric(&query(metric, target, caller.map(caller_labels).as_ref()), Aggregation::Sum, window)
    }

    fn latency(&self, target: &str, window: i64, caller: Option<Caller>) -> Result<Option<f64>, StoreError> {
        self.metric(&query("http.latency_ms", target, caller.map(caller_labels).as_ref()), Aggregation::Avg, window)
    }

    /// Totals from the usage counts say how many came, not who. Unless the callers add up to the total, the road's share is not known.
    fn sum_of_callers(&self, metric: &str, target: &str, window: i64, callers: &[Caller]) -> Result<Option<f64>, StoreError> {
        let Some(total) = self.sum(metric, target, window, None)? else { return Ok(None) };
        let (mut all, mut mine) = (0.0, 0.0);
        for caller in self.roads.register.callers.iter().map(|entry| entry.caller) {
            let value = self.sum(metric, target, window, Some(caller))?.unwrap_or_default();
            all += value;
            mine += if callers.contains(&caller) { value } else { 0.0 };
        }
        Ok((all >= total).then_some(mine))
    }

    fn count_callers(&self, road: &Road<'_>, window: i64) -> Result<Option<Counted>, StoreError> {
        if self.roads.has_twin(road.from, road.to) {
            return Ok(None);
        }
        let target = road.to.id.0.as_str();
        let callers = self.roads.callers_from(road.from, road.to);
        let Some(requests) = self.sum_of_callers("http.requests", target, window, &callers)? else { return Ok(None) };
        let may_be_unlabelled = self.roads.programs_for(road.to).iter().any(|node| node.id == road.from.id);
        let unlabelled = if may_be_unlabelled { self.sum("http.requests", target, window, Some(Caller::Unknown))?.unwrap_or_default() } else { 0.0 };
        // These requests may have come from here or from somewhere else. Nobody knows how many each sent.
        if !callers.contains(&Caller::Unknown) && unlabelled > 0.0 && requests == 0.0 {
            return Ok(None);
        }
        let errors = self.sum_of_callers("http.server_errors", target, window, &callers)?;
        Ok(Some(Counted { requests, errors, is_guessed: unlabelled > 0.0 }))
    }

    fn count(&self, road: &Road<'_>, place: &str, window: i64) -> Result<Option<Counted>, StoreError> {
        if road.entry.source == RoadSource::Callers {
            return self.count_callers(road, window);
        }
        let Some(requests) = self.sum("http.requests", place, window, None)? else { return Ok(None) };
        Ok(Some(Counted { requests, errors: self.sum("http.server_errors", place, window, None)?, is_guessed: false }))
    }

    /// A road is slow only while the place at its end has that problem open, and its own answers are still slow by the limits that keep
    /// the problem open. So the map never says "slow" without a sentence that says it too.
    /// `caller`: only the answers to this one, compared with its own usual.
    fn is_slow(&self, node: &FlowNode, states: &[TargetState], window: i64, caller: Option<Caller>) -> Result<bool, StoreError> {
        let target = node.id.0.as_str();
        let id = id_of(SLOW_RULE, target, None);
        let is_told = states.iter().any(|state| state.target.0 == target && state.finding_ids.contains(&id));
        let Some(rule) = self.input.rules.iter().find(|rule| rule.id == SLOW_RULE).filter(|_| is_told) else { return Ok(false) };
        // The same limits, but over the minutes the road shows. Otherwise it would stay slow beside a response time that is fine again.
        let mut rule = (*rule).clone();
        for def in rule.values.values_mut() {
            if let ValueDef::Metric { window_sec, dims, .. } = def {
                *window_sec = u32::try_from(window / 1000).unwrap_or(u32::MAX);
                let mine = caller.map(caller_labels).unwrap_or_default();
                *dims = Some(dims.take().unwrap_or_default().into_iter().chain(mine).collect::<Labels>());
            }
        }
        let context =
            Context { world: self.world, rule: &rule, kind: TargetKind::Node(node.kind), target, group: None, answers: self.input.answers, about: Vec::new() };
        let read = context.values()?;
        let holds = |condition| evaluate(condition, &read.values) == Some(true);
        if read.is_learning {
            return Ok(rule.learning_levels.iter().flatten().any(|level| holds(&level.when)));
        }
        Ok(rule.hold_when.as_ref().is_some_and(holds))
    }

    /// The road's own time, or the place's if the log does not split it. And whether it is slow.
    fn time_of(&self, road: &Road<'_>, states: &[TargetState], window: i64) -> Result<(Option<f64>, bool), StoreError> {
        let target = road.to.id.0.as_str();
        let (mut all, mut sum, mut is_slow) = (0.0, 0.0, false);
        if road.entry.source == RoadSource::Callers {
            for caller in self.roads.callers_from(road.from, road.to) {
                let requests = self.sum("http.requests", target, window, Some(caller))?.unwrap_or_default();
                let Some(latency) = self.latency(target, window, Some(caller))?.filter(|_| requests > 0.0) else { continue };
                all += requests;
                sum += latency * requests;
                is_slow = is_slow || self.is_slow(road.to, states, window, Some(caller))?;
            }
        }
        if all > 0.0 {
            return Ok((Some(sum / all), is_slow));
        }
        let latency = self.latency(target, window, None)?;
        Ok((latency, latency.is_some() && self.is_slow(road.to, states, window, None)?))
    }

    /// The road says the number of the problem that paints it, not one of its own. Two numbers for one trouble look like two troubles.
    fn problem_on(&self, place: &str, metrics: &[&str], findings: &[Finding]) -> Option<RoadProblem> {
        let is_it = |finding: &&Finding| {
            let is_now = finding.status == FindingStatus::Open && finding.unconfirmed_since.is_none() && finding.nature == Nature::Incident;
            let rule = self.input.rules.iter().find(|rule| rule.id == finding.rule_id);
            is_now && target_of(finding) == place && rule.and_then(|rule| measures_of(rule)).is_some_and(|metric| metrics.contains(&metric))
        };
        let finding = findings.iter().find(is_it)?;
        let first = finding.evidence.first()?;
        Some(RoadProblem { finding_id: finding.id.clone(), value: first.value.clone(), window_sec: first.window_sec, counts: first.counts.clone() })
    }

    /// If the place that gave the values has a problem going on, one or two failures paint the road too.
    pub fn flow_of(&self, edge: &FlowEdge, decided: Decided<'_>) -> Result<EdgeFlow, StoreError> {
        let none = |lasting: bool| EdgeFlow {
            edge: edge.id.clone(),
            per_minute: None,
            error_ratio: None,
            counts: None,
            latency_ms: None,
            timeout_ratio: None,
            window_sec: 300,
            failing: false,
            slow: false,
            basis: FlowBasis::Unknown,
            problem: None,
            lasting,
        };
        let Some(road) = self.road(edge) else { return Ok(none(false)) };
        let is_lasting = road.entry.lasting == Some(true);
        let Some(node) = self.counted_at(&road).filter(|node| self.is_readable(node)) else { return Ok(none(is_lasting)) };
        let place = node.id.0.as_str();
        let step = self.world.view.step_of(self.world.service, &query("http.requests", place, None), self.world.now)?;
        let window = WINDOW.max(step.unwrap_or_default());
        let Some(Counted { requests, errors, is_guessed }) = self.count(&road, place, window)? else { return Ok(none(is_lasting)) };
        let is_firing = || decided.states.iter().any(|state| state.target.0 == place && state.verdict == Verdict::Firing);
        let is_bad = |errors: f64| looks_bad(requests, errors) && (errors >= FAILURES_TO_PAINT || is_firing());
        let failing = road.entry.failures != RoadFailures::Unknown && errors.is_some_and(is_bad);
        let window_sec = u32::try_from(window / 1000).unwrap_or(u32::MAX);
        if is_lasting {
            return Ok(EdgeFlow { window_sec, failing, basis: FlowBasis::Measured, ..none(true) });
        }
        // Without requests there is nothing to measure. "0%" or a time from before would say that all is fine.
        let is_counted = road.entry.failures == RoadFailures::Counted;
        let failed = errors.filter(|_| is_counted && requests > 0.0);
        let timeouts = if is_counted && requests > 0.0 { self.sum("http.timeouts", place, window, None)? } else { None };
        let has_time = road.entry.has_time && requests > 0.0 && self.is_readable(road.to);
        let (latency, slow) = if has_time { self.time_of(&road, decided.states, window)? } else { (None, false) };
        let failure = if failing && is_counted { self.problem_on(place, &FAILURE_METRICS, decided.findings) } else { None };
        let slowness = || if slow && !failing { self.problem_on(&road.edge.to.0, &TIME_METRICS, decided.findings) } else { None };
        Ok(EdgeFlow {
            per_minute: Some(rounded(requests * 600.0 / seconds(window)) / 10.0),
            error_ratio: failed.map(|errors| thousandth(errors / requests)),
            counts: failed.map(|errors| Counts { part: whole(errors), of: whole(requests) }),
            latency_ms: latency.map(rounded),
            timeout_ratio: timeouts.map(|timeouts| thousandth(timeouts / requests)),
            window_sec,
            failing,
            slow,
            basis: if road.entry.measured && !is_guessed { FlowBasis::Measured } else { FlowBasis::Estimated },
            problem: failure.or_else(slowness),
            ..none(false)
        })
    }
}
