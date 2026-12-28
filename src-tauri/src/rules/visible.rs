//! Which findings are shown, and in which order. One cause is not shown twice.

use std::cmp::Reverse;

use super::engine::Input;
use super::seen::is_long;
use crate::contracts::common::{Nature, Verdict};
use crate::contracts::rules::{Rule, SourceId, ValueDef};
use crate::contracts::screen::{Finding, FindingStatus};
use crate::store::{States, StoreError, parts_of, time};

/// After what covered it closed, a problem stays hidden this long: the same failure must not come back under another name.
const COVER_AFTER: i64 = 30 * 60_000;

fn rule_of<'a>(input: &Input<'a>, finding: &Finding) -> Option<&'a Rule> {
    input.rules.iter().find(|rule| rule.id == finding.rule_id).copied()
}

/// The place a finding was found at. `targets` can hold others that it touches too.
pub fn target_of(finding: &Finding) -> &str {
    parts_of(&finding.id).map_or("", |(_, target, _)| target)
}

/// Does the rule of `cover` name the rule of the other, and are both about the same place or project? The time is looked at elsewhere.
pub fn is_linked(input: &Input<'_>, cover: &Finding, finding: &Finding) -> bool {
    let covers = rule_of(input, cover).and_then(|rule| rule.covers.as_ref());
    covers.is_some_and(|covers| covers.contains(&finding.rule_id)) && input.world.is_related(target_of(cover), target_of(finding))
}

fn is_open(finding: &Finding) -> bool {
    finding.status == FindingStatus::Open
}

struct Shown<'a> {
    input: &'a Input<'a>,
    states: &'a States,
}

impl Shown<'_> {
    fn has(&self, finding: &Finding, test: impl Fn(&ValueDef) -> bool) -> bool {
        rule_of(self.input, finding).is_some_and(|rule| rule.values.values().any(test))
    }

    /// Rules that count requests over a long span stay true for a while after the failures have ended.
    fn counts_long(&self, finding: &Finding) -> bool {
        self.has(finding, |def| matches!(def, ValueDef::Metric { metric, window_sec, .. } if metric.starts_with("http.") && is_long(*window_sec)))
    }

    /// Does it really go on after what covered it closed? Lists are read a few times a day, so they speak of the past.
    fn is_still_happening(&self, finding: &Finding) -> Result<bool, StoreError> {
        let Some(entry) = self.states.get(&finding.id) else { return Ok(false) };
        if !is_open(finding) || entry.verdict != Verdict::Firing || self.has(finding, |def| matches!(def, ValueDef::Objects { .. })) {
            return Ok(false);
        }
        Ok(!self.counts_long(finding) || self.input.world.trouble_now(target_of(finding), entry.at)?.is_some())
    }

    fn stays_covered(&self, finding: &Finding, cover_end: i64) -> Result<bool, StoreError> {
        if self.is_still_happening(finding)? {
            return Ok(false);
        }
        let is_leftover = is_open(finding) && self.counts_long(finding) && time(&finding.started_at)? <= cover_end;
        Ok(is_leftover || time(&finding.updated_at)? - cover_end <= COVER_AFTER)
    }

    fn covers(&self, cover: &Finding, finding: &Finding) -> Result<bool, StoreError> {
        if !is_linked(self.input, cover, finding) || time(&finding.updated_at)? < time(&cover.started_at)? {
            return Ok(false);
        }
        cover.resolved_at.as_ref().map_or(Ok(true), |end| self.stays_covered(finding, time(end)?))
    }

    /// Is the covered one worse? Having been so once is enough while they are equal: the name of a failure must not change with every step.
    fn leads(&self, finding: &Finding, cover: &Finding) -> bool {
        let has_led = || self.states.get(&finding.id).is_some_and(|entry| entry.led_over.contains(&cover.id));
        is_open(finding) && is_open(cover) && (finding.severity > cover.severity || (finding.severity == cover.severity && has_led()))
    }

    /// What nobody can confirm hides nothing that happens now, or a new problem would be seen nowhere.
    fn can_hide(&self, cover: &Finding, finding: &Finding) -> Result<bool, StoreError> {
        Ok(cover.unconfirmed_since.is_none() || finding.unconfirmed_since.is_some() || !self.is_still_happening(finding)?)
    }

    fn is_hidden_by(&self, finding: &Finding, other: &Finding) -> Result<bool, StoreError> {
        if other.folded_at.is_some() {
            return Ok(false);
        }
        if self.covers(other, finding)? && !self.leads(finding, other) && self.can_hide(other, finding)? {
            return Ok(true);
        }
        Ok(other.unconfirmed_since.is_none() && self.leads(other, finding) && self.covers(finding, other)?)
    }
}

/// The findings to show, the most urgent first.
pub fn visible(input: &Input<'_>, states: &States) -> Result<Vec<Finding>, StoreError> {
    let shown = Shown { input, states };
    let all: Vec<&Finding> = states.values().filter_map(|entry| entry.finding.as_ref()).collect();
    let mut left = Vec::new();
    for finding in &all {
        let mut is_hidden = false;
        for other in &all {
            is_hidden = is_hidden || shown.is_hidden_by(finding, other)?;
        }
        if !is_hidden {
            left.push((time(&finding.started_at)?, (*finding).clone()));
        }
    }
    left.sort_by_cached_key(|(started, finding)| {
        // A check binds several signals together, so it stands before a single one.
        let is_check = matches!(finding.source, SourceId::Check(_));
        let kind = (Reverse(is_open(finding)), Reverse(finding.severity), Reverse(finding.nature == Nature::Incident), Reverse(is_check));
        (kind, Reverse(*started), finding.id.clone())
    });
    Ok(left.into_iter().map(|(_, finding)| finding).collect())
}
