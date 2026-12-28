//! Was a place judged to be fine? "No problems" may only be said where this says so. The model is scripts/stage1/lib/verdict.ts.

use super::Home;
use super::seen::{DAY, HOUR, MINUTE};
use crate::contracts::common::{Capability, Reading, StatusReason, Verdict};
use crate::contracts::ingest::{NodeKind, Presence};
use crate::contracts::registry::DecidedBy;
use crate::contracts::rules::{Rule, TargetKind, UsualPick, ValueDef};
use crate::contracts::screen::TargetState;
use crate::rules::{is_off, query, seconds, share};
use crate::store::{Labels, StoreError, id_of};

/// If so many should have come and none did, the requests have stopped.
const EXPECTED_BEFORE_SILENCE: f64 = 20.0;
/// Silent for longer than this, the place is not used any more.
const FORGET: i64 = 14 * DAY;
const SILENCE_WINDOWS: [i64; 2] = [10 * MINUTE, 30 * MINUTE];
const MIN_KNOWN: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ruling {
    pub verdict: Verdict,
    pub reason: Option<StatusReason>,
}

impl Ruling {
    pub const fn unavailable(reason: StatusReason) -> Self {
        Self { verdict: Verdict::Unavailable, reason: Some(reason) }
    }

    const fn not_applicable(reason: StatusReason) -> Self {
        Self { verdict: Verdict::NotApplicable, reason: Some(reason) }
    }

    pub const fn is_unsure(self) -> bool {
        matches!(self.verdict, Verdict::Unavailable | Verdict::Insufficient | Verdict::Learning)
    }
}

impl From<&TargetState> for Ruling {
    fn from(state: &TargetState) -> Self {
        Self { verdict: state.verdict, reason: state.reason }
    }
}

pub fn reads(rule: &Rule, metrics: &[&str]) -> bool {
    rule.values.values().any(|value| matches!(value, ValueDef::Metric { metric, .. } if metrics.contains(&metric.as_str())))
}

impl Home<'_> {
    pub fn decider_of(&self, kind: NodeKind) -> Option<&Rule> {
        self.input.rules.iter().copied().find(|rule| rule.decides.as_ref().is_some_and(|kinds| kinds.contains(&kind)))
    }

    /// Does the rule that decides about this kind count its requests? A health check only tells that the place answers:
    /// it explains no failed request, and it does not tell that people get what they ask for.
    pub fn is_judged_by_requests(&self, kind: NodeKind) -> bool {
        self.decider_of(kind).is_some_and(|rule| reads(rule, &["http.requests"]))
    }

    /// Failures are plain to see, but there is no rule for them yet.
    fn has_unruled_failure(&self, target: &str, kind: TargetKind) -> Result<bool, StoreError> {
        if kind == TargetKind::Node(NodeKind::SupabaseDatabase) {
            return self.has_database_errors(target);
        }
        if self.seen(target, HOUR)?.is_all_refused() {
            return Ok(true);
        }
        let is_counted = matches!(kind, TargetKind::Node(kind) if self.is_judged_by_requests(kind));
        for window in [10 * MINUTE, HOUR] {
            let seen = self.seen(target, window)?;
            let is_refused = seen.client_errors >= 5.0 && share(seen.client_errors, seen.requests) >= 0.5;
            let is_failed = seen.server_errors >= 5.0 && share(seen.server_errors, seen.requests) >= 0.05;
            if is_refused || (!is_counted && is_failed) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Saving the same thing twice (23505) has a check of its own.
    fn has_database_errors(&self, target: &str) -> Result<bool, StoreError> {
        let errors = query("db.errors", target, None);
        let twice = query("db.errors", target, Some(&Labels::from([("sqlstate".to_owned(), "23505".to_owned())])));
        let end = self.world.view.read_until(self.world.service, &errors, self.world.now)?;
        let others = |window: i64| {
            Ok::<_, StoreError>(self.known(&errors, end - window, end)? - self.world.view.known_part(self.world.service, &twice, end - window, end)?)
        };
        Ok(others(10 * MINUTE)? >= 50.0 || others(HOUR)? >= 300.0)
    }

    /// Did requests that came all the time stop at once? How many used to come is asked of the day before the last one:
    /// with the silence in it, a place would look the quieter the longer it is silent.
    fn has_stopped(&self, target: &str) -> Result<bool, StoreError> {
        let (view, service, now) = (self.world.view, self.world.service, self.world.now);
        let requests = query("http.requests", target, None);
        let end = view.read_until(service, &requests, now)?;
        let step = view.step_of(service, &requests, now)?.unwrap_or_default();
        for window in SILENCE_WINDOWS.map(|window| window.max(step)) {
            let recent = view.known_sum(service, &requests, end - window, end)?;
            if recent.sum > 0.0 || seconds(recent.known_ms) < seconds(window) * MIN_KNOWN {
                continue;
            }
            let Some(last) = view.last_seen_at(service, &requests, now)?.filter(|last| now - last <= FORGET) else { continue };
            // After a day of silence the usual values hold silent days too.
            let usual = view.usual(service, &requests, window, now, UsualPick::Min)?.filter(|_| now - last < DAY);
            let expected = match usual {
                Some(usual) => usual,
                None => {
                    let before = view.known_sum(service, &requests, last - DAY, last)?;
                    share(before.sum, seconds(before.known_ms)) * seconds(window)
                }
            };
            if expected >= EXPECTED_BEFORE_SILENCE {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Why the item that speaks for this place can't be read now. None if it can.
    pub fn unreadable(&self, target: &str, kind: TargetKind) -> Option<StatusReason> {
        let main = self.registry.items.iter().find(|item| item.main_for.contains(&kind))?;
        let rows = self.world.rows_near(main.id, target);
        let Some(row) = rows.first() else { return Some(StatusReason::NotCheckedYet) };
        let is_fine = match row.capability {
            Capability::On => row.reading == Some(Reading::Ok),
            capability => capability == Capability::NotApplicable,
        };
        (!is_fine).then(|| row.reason.unwrap_or(StatusReason::NotCheckedYet))
    }

    /// When the item that speaks for a place was last read, if it can't be read now. None if it never was, or if that item is not what is missing.
    pub fn unread_since(&self, target: &str, kind: TargetKind) -> Option<i64> {
        self.unreadable(target, kind)?;
        let main = self.registry.items.iter().find(|item| item.main_for.contains(&kind))?;
        self.world.rows_near(main.id, target).first()?.success_ms
    }

    /// Nobody could tell yet whether this place exists.
    pub fn is_unknown_place(&self, target: &str) -> bool {
        self.roads.node(target).is_some_and(|node| node.presence == Presence::Unknown)
    }

    /// A place that a request decides is looked for in the same log as the Data API. If that can't be read, this is why nobody knows.
    pub(super) fn why_unknown_place(&self, target: &str, kind: TargetKind) -> StatusReason {
        let by_request = self.roads.register.places.iter().any(|place| TargetKind::Node(place.kind) == kind && place.decided_by == DecidedBy::Request);
        let log = || self.unreadable(target, TargetKind::Node(NodeKind::SupabaseDataApi)).filter(|_| by_request);
        self.unreadable(target, kind).or_else(log).unwrap_or(StatusReason::NotCheckedYet)
    }

    /// What is said of a place without an open problem. Anything that speaks against it comes before "clear".
    pub fn judge_target(&self, target: &str, kind: TargetKind) -> Result<Ruling, StoreError> {
        if self.is_unknown_place(target) {
            return Ok(Ruling::unavailable(self.why_unknown_place(target, kind)));
        }
        if let Some(reason) = self.unreadable(target, kind) {
            return Ok(Ruling::unavailable(reason));
        }
        if kind == TargetKind::Node(NodeKind::Client) {
            return Ok(Ruling::not_applicable(StatusReason::NoRule));
        }
        if self.has_unruled_failure(target, kind)? {
            return Ok(Ruling::unavailable(StatusReason::NoRule));
        }
        if self.has_stopped(target)? {
            return Ok(Ruling::unavailable(StatusReason::RequestsStopped));
        }
        if self.input.rules.iter().any(|rule| rule.scope.kinds.contains(&kind) && is_off(self.input, rule)) {
            return Ok(Ruling::not_applicable(StatusReason::RuleOff));
        }
        let decider = if let TargetKind::Node(kind) = kind { self.decider_of(kind) } else { None };
        let Some(decider) = decider else { return Ok(Ruling::not_applicable(StatusReason::NoRule)) };
        // Firing without a problem on the screen means that another one covers it. That is not "clear" either.
        let entry = self.states.get(&id_of(&decider.id, target, None));
        Ok(entry.map_or(Ruling::unavailable(StatusReason::NotCheckedYet), |entry| Ruling { verdict: entry.verdict, reason: entry.reason }))
    }
}
