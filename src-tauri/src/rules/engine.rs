//! One step of the judging: from what was known a minute ago and what is measured now to what is known now.

use std::collections::{BTreeMap, BTreeSet};

use super::about::about_of;
use super::acks::ack_for;
use super::conditions::{Values, evaluate};
use super::finding::Opening;
use super::values::{Context, ReadValues, applies_by_facts, list_def};
use super::visible::is_linked;
use super::world::World;
use crate::contracts::common::{Capability, ItemId, Message, Nature, Reading, Severity, StatusReason, SystemId, Verdict};
use crate::contracts::rules::{Level, Rule, RuleSource, SourceId, ValueDef};
use crate::contracts::screen::{Finding, FindingStatus};
use crate::store::{Ack, Acks, Entry, IntentAnswers, States, StoreError, iso, time};

/// Without a judgement for longer than this the app was off or the PC asleep.
const PAUSED: i64 = 3 * 60_000;
/// Opened again this soon after its end, it is the same problem going on.
pub const REOPEN: i64 = 60 * 60_000;
/// How long the end of a problem is remembered at a place that is no longer judged. The history stands in the table of findings.
const KEEP_CLOSED: i64 = 24 * 60 * 60_000;

/// What one step judges by.
pub struct Input<'a> {
    pub world: &'a World<'a>,
    pub rules: &'a [&'a Rule],
    /// Switched off by the user. Those that tell that the watching itself broke can't be.
    pub rules_off: &'a BTreeSet<String>,
    pub answers: &'a IntentAnswers,
    pub acks: &'a Acks,
}

pub fn can_turn_off(rule: &Rule) -> bool {
    !matches!(rule.source, RuleSource::One(SourceId::System(SystemId::A6)))
}

pub fn is_off(input: &Input<'_>, rule: &Rule) -> bool {
    can_turn_off(rule) && input.rules_off.contains(&rule.id)
}

/// What a rule says of one place now.
pub struct Judgement<'a> {
    verdict: Verdict,
    reason: Option<StatusReason>,
    /// The levels whose condition is true. Empty while an open problem only holds on.
    hits: Vec<&'a Level>,
    pub values: Values,
    pub is_learning: bool,
}

/// Is one of the readings the rule needs missing?
fn blocked_by(context: &Context<'_>) -> Result<Option<(Verdict, StatusReason)>, StoreError> {
    let own = if let SourceId::Item(item) = context.source()? { Some(item) } else { None };
    let mut needed: Vec<ItemId> = Vec::new();
    for item in own.into_iter().chain(context.rule.requires.iter().copied()) {
        if !needed.contains(&item) {
            needed.push(item);
        }
    }
    let world = context.world;
    let near: Vec<_> = needed.iter().map(|item| world.rows_near(*item, context.target)).collect();
    let rows: Vec<_> = near.iter().flatten().collect();
    let reason = |reason: Option<StatusReason>| reason.unwrap_or(StatusReason::NotCheckedYet);
    if let Some(row) = rows.iter().find(|row| row.capability == Capability::NotApplicable) {
        return Ok(Some((Verdict::NotApplicable, reason(row.reason))));
    }
    let unread = rows.iter().find(|row| row.capability != Capability::On || row.reading == Some(Reading::Unavailable));
    if let Some(row) = unread {
        return Ok(Some((Verdict::Unavailable, reason(row.reason))));
    }
    // Nobody said anything about an item: it was not read. That is no reason to call it fine.
    Ok(near.iter().any(Vec::is_empty).then_some((Verdict::Unavailable, StatusReason::NotCheckedYet)))
}

/// The verdict and the levels whose condition is true, from the values alone.
fn weigh<'a>(rule: &'a Rule, ReadValues { values, is_learning }: &ReadValues, is_open: bool) -> (Verdict, Vec<&'a Level>) {
    // Once open, a problem doesn't end only because half an hour has passed since the deployment. It does if a setting was taken back
    // or the plan changed: nothing is watched there any more. A fact nobody knows ends nothing.
    match rule.applies_when.as_ref().map_or(Some(true), |condition| evaluate(condition, values)) {
        Some(false) if !is_open || applies_by_facts(rule) => return (Verdict::NotApplicable, Vec::new()),
        None if !is_open => return (Verdict::Unavailable, Vec::new()),
        _ => {}
    }
    let is_enough = rule.minimum.as_ref().map_or(Some(true), |condition| evaluate(condition, values));
    // While the usual is being learnt, fixed limits count.
    let fixed = rule.learning_levels.as_ref().filter(|_| *is_learning);
    let levels = fixed.unwrap_or(&rule.levels);
    let truth = |level: &Level| if is_enough == Some(true) { evaluate(&level.when, values) } else { Some(false) };
    let hits: Vec<&Level> = levels.iter().filter(|level| truth(level) == Some(true)).collect();
    if !hits.is_empty() {
        return (Verdict::Firing, hits);
    }
    let hold = rule.hold_when.as_ref().filter(|_| is_open);
    let verdict = match hold.filter(|_| fixed.is_none()).map_or(Some(false), |condition| evaluate(condition, values)) {
        Some(true) => Verdict::Firing,
        None => Verdict::Unavailable,
        // What held it open ended. Whether it can be closed is asked of the requests that succeeded, even if there are too few to judge.
        Some(false) if hold.is_some() && rule.recovered_by_success == Some(true) => Verdict::Clear,
        Some(false) => match is_enough {
            Some(false) => Verdict::Insufficient,
            None => Verdict::Unavailable,
            Some(true) if levels.iter().any(|level| truth(level).is_none()) => {
                if *is_learning {
                    Verdict::Learning
                } else {
                    Verdict::Unavailable
                }
            }
            Some(true) => Verdict::Clear,
        },
    };
    (verdict, Vec::new())
}

fn is_about_events(rule: &Rule) -> bool {
    !rule.values.is_empty() && rule.values.values().all(|def| matches!(def, ValueDef::Event { .. }))
}

/// What can't be read is not judged. One thing is told all the same: an event that was seen before the reading broke off, like a failed
/// deployment. It did happen. Once told, it is "could not be confirmed" like any other problem.
fn judge<'a>(context: &Context<'a>, is_open: bool) -> Result<Judgement<'a>, StoreError> {
    let Some((verdict, reason)) = blocked_by(context)? else { return judge_values(context, is_open) };
    if verdict == Verdict::Unavailable && !is_open && is_about_events(context.rule) {
        let seen = judge_values(context, is_open)?;
        if seen.verdict == Verdict::Firing {
            return Ok(seen);
        }
    }
    Ok(Judgement { verdict, reason: Some(reason), hits: Vec::new(), values: Values::new(), is_learning: false })
}

fn judge_values<'a>(context: &Context<'a>, is_open: bool) -> Result<Judgement<'a>, StoreError> {
    let read = context.values()?;
    let (known, hits) = weigh(context.rule, &read, is_open);
    let ReadValues { values, is_learning } = read;
    let why = if known == Verdict::Unavailable { Some(context.why_unknown()?) } else { None };
    // Right after a deployment too little has been seen, which is not the same as being unable to read.
    let is_new = why == Some(StatusReason::WarmingUp) && context.is_just_split(&values)?;
    let verdict = if is_new { Verdict::Insufficient } else { known };
    let reason = match verdict {
        Verdict::Insufficient => Some(StatusReason::LowTraffic),
        Verdict::Learning => Some(StatusReason::LearningBaseline),
        Verdict::NotApplicable => Some(context.rule.not_applicable_reason.unwrap_or(StatusReason::NotCheckedYet)),
        Verdict::Unavailable => why,
        Verdict::Clear | Verdict::Firing => None,
    };
    Ok(Judgement { verdict, reason, hits, values, is_learning })
}

fn is_open(finding: &Finding) -> bool {
    finding.status == FindingStatus::Open
}

fn closed(finding: Finding, status: FindingStatus, now: i64, recovery: Option<Message>) -> Result<Finding, StoreError> {
    Ok(Finding { unconfirmed_since: None, status, recovery, updated_at: iso(now)?, resolved_at: Some(iso(now)?), ..finding })
}

/// The sentence that goes with the title: "it is over", with the values of the title.
fn recovery_of(finding: &Finding) -> Message {
    let stem = finding.title.key.strip_suffix(".title").or_else(|| finding.title.key.strip_suffix(".title_learning"));
    Message { key: stem.map_or_else(|| finding.title.key.clone(), |stem| format!("{stem}.resolved")), params: finding.title.params.clone() }
}

/// Since when nobody could tell whether it is still there. The first such moment stays.
fn unconfirmed(finding: Finding, since: i64) -> Result<Finding, StoreError> {
    if !is_open(&finding) || finding.unconfirmed_since.is_some() {
        return Ok(finding);
    }
    Ok(Finding { unconfirmed_since: Some(iso(since)?), ..finding })
}

/// After a break an open problem is one "from before the app was off", and every length of time is counted anew.
fn resumed(entry: Entry, now: i64) -> Result<Entry, StoreError> {
    // A clock that was set back is a break too: what lies ahead of now has not lasted for any time.
    if (now - entry.at).abs() <= PAUSED {
        return Ok(entry);
    }
    let finding = entry.finding.map(|finding| unconfirmed(finding, entry.at)).transpose()?;
    Ok(Entry { pending: BTreeMap::new(), clear_since: None, finding, ..entry })
}

/// Closed so short a time ago that this is the same problem going on. Not if its place was gone or the user meant it to be so.
fn recently_closed(finding: Option<&Finding>, now: i64) -> Result<Option<Finding>, StoreError> {
    let Some(last) = finding.filter(|last| last.status == FindingStatus::Resolved && last.recovery.is_some()) else { return Ok(None) };
    let ended = last.resolved_at.as_ref().map(time).transpose()?;
    Ok(ended.is_some_and(|ended| now - ended <= REOPEN).then(|| last.clone()))
}

impl<'a> Context<'a> {
    fn noted(&self, judged: &Judgement<'_>, clear_since: Option<i64>, finding: Option<Finding>) -> Entry {
        Entry {
            verdict: judged.verdict,
            reason: judged.reason,
            at: self.world.now,
            measure: self.measure(&judged.values),
            pending: BTreeMap::new(),
            clear_since,
            finding,
            led_over: BTreeSet::new(),
            about: Vec::new(),
        }
    }

    /// Are the objects still there, but every one of them meant to be so?
    fn is_accepted(&self) -> Result<bool, StoreError> {
        let Some(def) = list_def(self.rule).filter(|_| self.rule.question.is_some()) else { return Ok(false) };
        Ok(self.listed(def)?.is_some_and(|objects| !objects.is_empty()))
    }

    /// The condition is not true. An open problem ends once that has lasted.
    fn settle(&self, before: Option<Entry>, judged: &Judgement<'_>) -> Result<Entry, StoreError> {
        let (rule, now) = (self.rule, self.world.now);
        let clear_since = before.as_ref().and_then(|entry| entry.clear_since).unwrap_or(now);
        let finding = before.and_then(|entry| entry.finding);
        let Some(open) = finding.clone().filter(is_open) else { return Ok(self.noted(judged, Some(clear_since), finding)) };
        // There is nothing to watch any more, so no value will come that could show an end. It closes without the claim that all is well.
        if judged.verdict == Verdict::NotApplicable {
            return Ok(self.noted(judged, Some(clear_since), Some(closed(open, FindingStatus::Resolved, now, None)?)));
        }
        // Quiet is only what was read. After one good answer and then none at all, nobody knows whether it lasted.
        let seen = if rule.recover_sec == 0 { now } else { self.seen_until()?.map_or(now, |until| until.min(now)) };
        let has_lasted = rule.recover_sec == 0 || seen - clear_since >= i64::from(rule.recover_sec) * 1000;
        if rule.recovered_by_success == Some(true) && !self.world.has_succeeded(self.target, clear_since)? {
            // No request comes that could show it. If that lasts, nobody says any more that it happens "now", however little of that time was read.
            let is_long_ago = now - clear_since >= i64::from(rule.recover_sec) * 1000;
            let finding = if is_long_ago { unconfirmed(open, clear_since)? } else { open };
            let entry = self.noted(judged, Some(clear_since), Some(finding));
            return Ok(Entry { verdict: Verdict::Insufficient, reason: Some(StatusReason::LowTraffic), ..entry });
        }
        if !has_lasted {
            return Ok(self.noted(judged, Some(clear_since), Some(open)));
        }
        let is_answered = self.is_accepted()?;
        let is_better = rule.recovered_when.as_ref().is_none_or(|condition| evaluate(condition, &judged.values) == Some(true));
        let recovery = (is_better && !is_answered).then(|| recovery_of(&open));
        let status = if is_answered { FindingStatus::Accepted } else { FindingStatus::Resolved };
        Ok(self.noted(judged, Some(clear_since), Some(closed(open, status, now, recovery)?)))
    }

    fn advance(self, before: Option<Entry>, ack: Option<Ack>) -> Result<Entry, StoreError> {
        let open = before.as_ref().filter(|entry| entry.finding.as_ref().is_some_and(is_open));
        let about = about_of(self.world, self.rule, self.target, open.map_or(&[], |entry| &entry.about));
        let context = Context { about, ..self };
        let after = context.advanced(before, ack)?;
        let is_open = after.finding.as_ref().is_some_and(is_open);
        Ok(Entry { about: if is_open { context.about } else { Vec::new() }, ..after })
    }

    fn advanced(&self, before: Option<Entry>, ack: Option<Ack>) -> Result<Entry, StoreError> {
        let now = self.world.now;
        let before = before.map(|entry| resumed(entry, now)).transpose()?;
        let known = before.as_ref().and_then(|entry| entry.finding.as_ref());
        let open = known.filter(|finding| is_open(finding));
        let judged = judge(self, open.is_some())?;
        // What can't be read closes nothing: a standstill must not look like a return to normal. Time not seen counts neither as lasting nor as quiet.
        let is_blind = matches!(judged.verdict, Verdict::Unavailable | Verdict::Learning) || (judged.verdict == Verdict::Insufficient && open.is_some());
        if is_blind {
            let last = before.as_ref().map_or(now, |entry| entry.at);
            let finding = before.and_then(|entry| entry.finding);
            // Too few requests is still seeing. Only what can't be read is "could not be confirmed".
            let finding = if judged.verdict == Verdict::Insufficient { finding } else { finding.map(|finding| unconfirmed(finding, last)).transpose()? };
            return Ok(self.noted(&judged, None, finding));
        }
        if judged.verdict != Verdict::Firing {
            return self.settle(before, &judged);
        }
        let since = |severity: Severity| before.as_ref().and_then(|entry| entry.pending.get(&severity).copied()).unwrap_or(now);
        let pending: BTreeMap<Severity, i64> = judged.hits.iter().map(|level| (level.severity, since(level.severity))).collect();
        let is_ready = |level: &&&Level| now - since(level.severity) >= i64::from(level.for_sec) * 1000;
        let ready = judged.hits.iter().find(is_ready).map(|level| level.severity);
        let finding = match ready.or_else(|| open.map(|finding| finding.severity)) {
            None => known.cloned(),
            Some(severity) => {
                // What was folded and ended comes back unfolded.
                let again = if open.is_some() { None } else { recently_closed(known, now)?.map(|finding| Finding { folded_at: None, ..finding }) };
                let previous = open.or(again.as_ref());
                let reopened = previous.map_or(0, |previous| previous.reopened) + u32::from(again.is_some());
                let started_at = pending.get(&severity).copied().unwrap_or(now);
                Some(self.build(&judged, &Opening { severity, previous, started_at, reopened, ack })?)
            }
        };
        Ok(Entry { pending, ..self.noted(&judged, None, finding) })
    }
}

fn contexts_for<'a>(input: &Input<'a>, rule: &'a Rule, before: &States) -> Result<Vec<Context<'a>>, StoreError> {
    let mut all = Vec::new();
    for kind in &rule.scope.kinds {
        for target in input.world.targets_of(*kind) {
            let base = Context { world: input.world, rule, kind: *kind, target, group: None, answers: input.answers, about: Vec::new() };
            let Some(def) = list_def(rule).filter(|_| rule.group_by.is_some()) else {
                all.push(base);
                continue;
            };
            let current = base.objects(def)?.unwrap_or_default().into_iter().map(|object| object.group_key);
            let prefix = format!("{}|", base.id());
            let earlier = before.iter().filter(|(_, entry)| entry.finding.as_ref().is_some_and(is_open));
            let earlier = earlier.filter_map(|(id, _)| id.strip_prefix(&prefix).map(ToOwned::to_owned));
            let groups: BTreeSet<String> = current.chain(earlier).collect();
            all.extend(groups.into_iter().map(|group| Context { group: Some(group), ..base.clone() }));
        }
    }
    Ok(all)
}

/// A place that is not judged any more: its open problem closes, without the claim that all is well. The end is remembered for a day.
fn left_over(entry: &Entry, now: i64) -> Result<Option<Entry>, StoreError> {
    let Some(finding) = entry.finding.clone() else { return Ok(None) };
    let finding = if is_open(&finding) { closed(finding, FindingStatus::Resolved, now, None)? } else { finding };
    let ended = finding.resolved_at.as_ref().map(time).transpose()?;
    let kept = Entry {
        verdict: Verdict::NotApplicable,
        reason: Some(StatusReason::NotCheckedYet),
        at: now,
        pending: BTreeMap::new(),
        finding: Some(finding),
        about: Vec::new(),
        ..entry.clone()
    };
    Ok(ended.is_some_and(|ended| now - ended <= KEEP_CLOSED).then_some(kept))
}

/// An open problem whose sentences were not made anew gets the answer too. Nobody can see whether it got worse, so the answer stays.
fn with_ack(entry: Entry, ack: Option<Ack>) -> Result<Entry, StoreError> {
    let Some(finding) = entry.finding.clone().filter(|finding| is_open(finding) && entry.verdict != Verdict::Firing) else { return Ok(entry) };
    let acknowledged_at = ack.map(|ack| iso(ack.at)).transpose()?;
    Ok(Entry { finding: Some(Finding { acknowledged_at, ..finding }), ..entry })
}

/// To be called once a minute.
pub fn tick(input: &Input<'_>, before: &States) -> Result<States, StoreError> {
    let mut after = States::new();
    for rule in input.rules.iter().filter(|rule| !is_off(input, rule)) {
        for context in contexts_for(input, rule, before)? {
            let id = context.id();
            let ack = ack_for(input, before, &id);
            let entry = context.advance(before.get(&id).cloned(), ack)?;
            after.insert(id, with_ack(entry, ack)?);
        }
    }
    for (id, entry) in before {
        if !after.contains_key(id) {
            after.extend(left_over(entry, input.world.now)?.map(|kept| (id.clone(), kept)));
        }
    }
    Ok(with_leads(input, before, after))
}

/// Notes which problems stand before those that would cover them, because they are worse. That stays until they close.
fn with_leads(input: &Input<'_>, before: &States, after: States) -> States {
    let open: Vec<Finding> = after.values().filter_map(|entry| entry.finding.clone().filter(is_open)).collect();
    let lead = |(id, entry): (String, Entry)| {
        let Some(finding) = entry.finding.as_ref().filter(|finding| is_open(finding)) else { return (id, entry) };
        let earlier = before.get(&id).map(|entry| entry.led_over.clone()).unwrap_or_default();
        let now = open.iter().filter(|other| finding.severity > other.severity && is_linked(input, other, finding)).map(|other| other.id.clone());
        let led_over = earlier.into_iter().chain(now).collect();
        (id, Entry { led_over, ..entry })
    };
    after.into_iter().map(lead).collect()
}

/// Folds a finding away or takes it out again. None if it can't be folded: only what can wait, is not critical and asks nothing.
pub fn fold(states: &States, id: &str, is_folded: bool, now: i64) -> Result<Option<States>, StoreError> {
    let can_fold =
        |finding: &&Finding| is_open(finding) && finding.nature == Nature::Preventive && finding.severity != Severity::Critical && finding.question.is_none();
    let Some((entry, finding)) = states.get(id).and_then(|entry| Some((entry, entry.finding.as_ref().filter(can_fold)?))) else { return Ok(None) };
    let folded_at = is_folded.then(|| iso(now)).transpose()?;
    let folded = Entry { finding: Some(Finding { folded_at, ..finding.clone() }), ..entry.clone() };
    Ok(Some(states.iter().map(|(id, entry)| (id.clone(), entry.clone())).chain([(id.to_owned(), folded)]).collect()))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const NOW: i64 = 1_797_314_400_000;

    fn states(changes: Value) -> States {
        let at = iso(NOW - 60_000).unwrap();
        let mut finding = json!({ "id": "a|b", "ruleId": "a", "source": "AP-4", "nature": "preventive", "severity": "warning", "peakSeverity": "warning",
            "confidence": "confirmed", "status": "open", "targets": ["b"], "title": { "key": "t" }, "recovery": null, "impact": { "key": "t" }, "doubt": null,
            "evidence": [], "docs": [], "question": null, "relatedEventIds": [], "startedAt": at, "beganAt": null, "updatedAt": at, "resolvedAt": null,
            "foldedAt": null, "unconfirmedSince": null, "acknowledgedAt": null, "reopened": 0 });
        finding.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
        let entry = Entry {
            verdict: Verdict::Firing,
            reason: None,
            at: NOW,
            measure: None,
            pending: BTreeMap::new(),
            clear_since: None,
            finding: Some(serde_json::from_value(finding).unwrap()),
            led_over: BTreeSet::new(),
            about: Vec::new(),
        };
        States::from([("a|b".to_owned(), entry)])
    }

    #[test]
    fn what_can_wait_is_folded_away_and_taken_out_again() {
        let folded = fold(&states(json!({})), "a|b", true, NOW).unwrap().unwrap();
        assert_eq!(folded["a|b"].finding.as_ref().unwrap().folded_at, Some(iso(NOW).unwrap()));
        assert_eq!(fold(&folded, "a|b", false, NOW + 1).unwrap().unwrap(), states(json!({})));
    }

    #[test]
    fn nothing_urgent_and_nothing_that_ended_is_folded_away() {
        for changes in [
            json!({ "nature": "incident" }),
            json!({ "severity": "critical" }),
            json!({ "status": "resolved" }),
            json!({ "question": { "mode": "group", "prompt": { "key": "q" }, "subjects": [] } }),
        ] {
            assert_eq!(fold(&states(changes.clone()), "a|b", true, NOW).unwrap(), None, "{changes}");
        }
        assert_eq!(fold(&states(json!({})), "a|c", true, NOW).unwrap(), None);
    }

    #[test]
    fn a_problem_is_the_same_one_going_on_up_to_an_hour_after_its_end() {
        let ended = |ago: i64| states(json!({ "status": "resolved", "recovery": { "key": "t" }, "resolvedAt": iso(NOW - ago).unwrap() }));
        let is_same = |ago: i64| recently_closed(ended(ago)["a|b"].finding.as_ref(), NOW).unwrap().is_some();
        assert_eq!([is_same(0), is_same(REOPEN), is_same(REOPEN + 1)], [true, true, false]);
    }
}
