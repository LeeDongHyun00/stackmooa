//! Which troubles were told already. Only what is new opens the line.

use super::size::Happened;
use crate::contracts::common::{Message, MessageParam, Nature, Severity};
use crate::contracts::screen::{Finding, FindingStatus, HeadlineLink, HomeSnapshot};
use crate::home::now::{State, Truth};

/// A trouble that was away for longer than this is told again. Two that take turns are not.
const TOLD_MS: i64 = 1_800_000;
/// Without a finding nobody can tell whether a trouble that comes back is still the same one, so it is told again sooner.
const TOLD_WITHOUT_FINDING_MS: i64 = 300_000;
/// After a trouble nobody can see for this long how it is, and that is news too. A PC that wakes needs a moment to read again.
const LOST_MS: i64 = 60_000;

/// What makes a trouble another one: the finding, or without one the sentence and its places. Numbers and times change all the while.
#[derive(Debug, Clone, PartialEq)]
struct Trouble {
    state: State,
    link: Option<HeadlineLink>,
    key: String,
    about: Vec<MessageParam>,
}

/// The troubles that were told, and when each was last there
#[derive(Debug, Default)]
pub struct Told {
    known: Vec<(Trouble, i64)>,
    /// Since when nobody knows whether the last trouble goes on
    lost_since_ms: Option<i64>,
    is_loss_told: bool,
}

impl Told {
    /// `has_news`: something was told, and nobody has read it yet.
    pub fn after(&mut self, truth: &Truth, snapshot: Option<&HomeSnapshot>, has_news: bool, steady_ms: i64) -> Option<Happened> {
        match truth.state {
            State::Warning | State::Failing => self.see(troubles(truth, snapshot), steady_ms),
            State::Unknown => self.lose(has_news, steady_ms),
            State::Fine | State::Changed | State::Nothing | State::Demo => {
                *self = Self::default();
                Some(Happened::IsOver)
            }
        }
    }

    fn see(&mut self, troubles: Vec<Trouble>, steady_ms: i64) -> Option<Happened> {
        let was_loss_told = self.is_loss_told;
        (self.lost_since_ms, self.is_loss_told) = (None, false);
        let is_remembered = |(trouble, last_ms): &&(Trouble, i64)| steady_ms - last_ms <= trouble.told_ms();
        let known: Vec<_> = self.known.iter().filter(is_remembered).cloned().collect();
        let is_new = troubles.iter().any(|trouble| known.iter().all(|(told, _)| told != trouble));
        let away = known.into_iter().filter(|(told, _)| !troubles.contains(told));
        self.known = away.chain(troubles.iter().map(|trouble| (trouble.clone(), steady_ms))).collect();
        if is_new {
            return Some(Happened::NeedsSomebody);
        }
        // It can be seen again, and it is the trouble that was told before.
        was_loss_told.then_some(Happened::IsOver)
    }

    fn lose(&mut self, has_news: bool, steady_ms: i64) -> Option<Happened> {
        if self.known.is_empty() && self.lost_since_ms.is_none() {
            return Some(Happened::IsOver);
        }
        let since_ms = *self.lost_since_ms.get_or_insert(steady_ms);
        if self.is_loss_told {
            return None;
        }
        if steady_ms - since_ms >= LOST_MS {
            self.is_loss_told = true;
            return Some(Happened::NeedsSomebody);
        }
        if has_news {
            // Nobody has read it, so it is told again as soon as it can be seen.
            self.known.clear();
        }
        Some(Happened::IsOver)
    }
}

impl Trouble {
    fn told_ms(&self) -> i64 {
        if self.link.is_some() { TOLD_MS } else { TOLD_WITHOUT_FINDING_MS }
    }
}

/// The one of the headline, and those it only counts ("그 밖에 2개가 더 있어요")
fn troubles(truth: &Truth, snapshot: Option<&HomeSnapshot>) -> Vec<Trouble> {
    let Truth { state, sentence } = truth;
    // Another link leads only to a time, and that moves on.
    let link = snapshot.and_then(|one| one.headline.link.clone()).filter(|link| matches!(link, HeadlineLink::Finding { .. }));
    let (key, about) = if link.is_some() { Default::default() } else { (sentence.key.clone(), places_of(sentence)) };
    let first = Trouble { state: *state, link, key, about };
    let others = snapshot.into_iter().flat_map(|one| &one.findings).filter(|one| is_loud(one)).map(trouble_of);
    others.filter(|other| other.link != first.link).chain([first.clone()]).collect()
}

fn trouble_of(finding: &Finding) -> Trouble {
    Trouble {
        state: if finding.severity == Severity::Critical { State::Failing } else { State::Warning },
        link: Some(HeadlineLink::Finding { id: finding.id.clone(), opened_at: finding.started_at.clone() }),
        key: String::new(),
        about: Vec::new(),
    }
}

/// The headline speaks of these (`headline_of` in home/headline.rs).
fn is_loud(finding: &Finding) -> bool {
    let is_serious = finding.severity == Severity::Critical || (finding.severity == Severity::Warning && finding.nature == Nature::Incident);
    let is_set_aside = finding.folded_at.is_some() || finding.acknowledged_at.is_some() || finding.unconfirmed_since.is_some();
    finding.status == FindingStatus::Open && is_serious && !is_set_aside
}

fn places_of(message: &Message) -> Vec<MessageParam> {
    let is_place = |param: &&MessageParam| matches!(param, MessageParam::Node(_) | MessageParam::Text(_) | MessageParam::Term(_) | MessageParam::Message(_));
    message.params.iter().flat_map(|params| params.values()).filter(is_place).cloned().collect()
}
