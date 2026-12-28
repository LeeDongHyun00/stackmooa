//! Which troubles were told already. Only what is new opens the line.

use super::size::Happened;
use crate::contracts::common::{Message, MessageParam, Nature, Severity};
use crate::contracts::screen::{Finding, FindingStatus, HeadlineLink, HomeSnapshot};
use crate::home::now::{NOT_NOW, State, Truth};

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

#[derive(Debug, Clone)]
struct Known {
    trouble: Trouble,
    /// When it was last there
    last_ms: i64,
    /// It went out of sight before anybody had read it.
    is_unread: bool,
}

/// The troubles that were told
#[derive(Debug, Default)]
pub struct Told {
    known: Vec<Known>,
    /// Since when nobody can tell whether one of them goes on
    lost_since_ms: Option<i64>,
    loss_told_ms: Option<i64>,
    /// The line is open because of it.
    is_loss_open: bool,
}

impl Told {
    /// `has_news`: something was told, and nobody has read it yet.
    pub fn after(&mut self, truth: &Truth, snapshot: Option<&HomeSnapshot>, has_news: bool, steady_ms: i64) -> Option<Happened> {
        let fresh = snapshot.filter(|_| truth.sentence.key != NOT_NOW);
        match truth.state {
            State::Warning | State::Failing => self.see(truth, fresh, steady_ms),
            State::Unknown => self.lose(fresh, has_news, steady_ms),
            State::Fine | State::Changed | State::Nothing | State::Demo => {
                *self = Self::default();
                Some(Happened::IsOver)
            }
        }
    }

    fn see(&mut self, truth: &Truth, fresh: Option<&HomeSnapshot>, steady_ms: i64) -> Option<Happened> {
        let troubles = troubles(truth, fresh);
        self.lost_since_ms = None;
        let was_loss_open = std::mem::take(&mut self.is_loss_open);
        // One that can't be checked now is not over, only because another one holds the headline.
        let last_ms = |one: &Known| if fresh.is_some_and(|fresh| is_unsure(&one.trouble, fresh)) { steady_ms } else { one.last_ms };
        let dated = self.known.iter().map(|one| Known { last_ms: last_ms(one), ..one.clone() });
        let known: Vec<Known> = dated.filter(|one| steady_ms - one.last_ms <= one.trouble.told_ms()).collect();
        let is_told = |trouble: &Trouble| known.iter().any(|one| one.trouble == *trouble && !one.is_unread);
        let is_new = !troubles.iter().all(is_told);
        let there = troubles.iter().map(|trouble| Known { trouble: trouble.clone(), last_ms: steady_ms, is_unread: false });
        self.known = known.iter().filter(|one| !troubles.contains(&one.trouble)).cloned().chain(there).collect();
        if is_new {
            return Some(Happened::NeedsSomebody);
        }
        // It can be seen again, and it is the trouble that was told before.
        was_loss_open.then_some(Happened::IsOver)
    }

    fn lose(&mut self, fresh: Option<&HomeSnapshot>, has_news: bool, steady_ms: i64) -> Option<Happened> {
        let is_unread_now = has_news && !self.is_loss_open;
        let known = self.known.iter().map(|one| Known { is_unread: one.is_unread || is_unread_now, ..one.clone() });
        self.known = known.collect();
        // Without a picture of now nothing is sure. With one, only what it can't check: the rest is over or was set aside.
        if !self.known.iter().any(|one| fresh.is_none_or(|fresh| is_unsure(&one.trouble, fresh))) {
            (self.lost_since_ms, self.is_loss_open) = (None, false);
            return Some(Happened::IsOver);
        }
        if self.is_loss_open {
            return None;
        }
        let since_ms = *self.lost_since_ms.get_or_insert(steady_ms);
        let is_told = self.loss_told_ms.is_some_and(|told_ms| steady_ms - told_ms <= TOLD_MS);
        if steady_ms - since_ms >= LOST_MS && !is_told {
            (self.loss_told_ms, self.is_loss_open) = (Some(steady_ms), true);
            return Some(Happened::NeedsSomebody);
        }
        Some(Happened::IsOver)
    }
}

/// Nobody can check now whether it goes on.
fn is_unsure(trouble: &Trouble, fresh: &HomeSnapshot) -> bool {
    let Some(link) = &trouble.link else {
        let is_unread = |param: &MessageParam| matches!(param, MessageParam::Node(node) if fresh.glance.unread.iter().any(|one| one.place == *node));
        return trouble.about.iter().any(is_unread);
    };
    let is_set_aside = |one: &Finding| one.folded_at.is_some() || one.acknowledged_at.is_some();
    fresh.findings.iter().any(|one| link_to(one) == *link && one.status == FindingStatus::Open && !is_set_aside(one))
}

fn link_to(finding: &Finding) -> HeadlineLink {
    HeadlineLink::Finding { id: finding.id.clone(), opened_at: finding.started_at.clone() }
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
        link: Some(link_to(finding)),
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
