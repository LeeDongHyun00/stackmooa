//! The one sentence at the top. The model is the second half of scripts/stage1/lib/home.ts.

use std::collections::BTreeSet;

use super::Home;
use super::flow::WINDOW;
use super::glance::is_fine;
use super::news::{NEWS, just_over, over_headline};
use super::say::{Param, count, how_many, node, plain, with};
use super::seen::{HOUR, LONG, MINUTE, ProbeTrouble};
use super::states::{is_alarm, is_open};
use super::verdict::reads;
use crate::contracts::common::{Message, MessageParam, Nature, Severity, StatusReason, SystemId, Verdict};
use crate::contracts::ingest::{EventKind, MonitorEvent, NodeKind, Provider};
use crate::contracts::rules::{Aggregation, GroupKind, SourceId, TargetKind};
use crate::contracts::screen::{Finding, Headline, HeadlineLink, TargetState, Tone, UnreadPlace};
use crate::rules::{Trouble, query, target_of};
use crate::store::{StoreError, name_of, time};

const SITE_OPEN: i64 = 5 * MINUTE;
const FAILURE_METRICS: [&str; 5] = ["http.server_errors", "http.timeouts", "db.errors", "probe.ok", "probe.health_ok"];
const UNDECIDED: &str = "headline.undecided";
const OFFLINE: &str = "headline.offline";
/// If only the reason were told why nothing can be said, nobody would know that there is something to take care of.
const REASONS_WITH_TODO: [&str; 10] = [
    "headline.as_before_where",
    "headline.over_what",
    "headline.few_requests",
    "headline.few_requests_rest",
    "headline.failing_few_where",
    "headline.failing_where",
    "headline.refused_few_where",
    "headline.refused_where",
    "headline.stopped_where",
    "headline.warming_up_where",
];

/// The same problem can open again, so the time it first opened stands beside its name.
fn link_to(finding: &Finding) -> HeadlineLink {
    HeadlineLink::Finding { id: finding.id.clone(), opened_at: finding.started_at.clone() }
}

/// Nothing could be decided. Each reason has a sentence of its own.
fn unsure(message: &str, detail: Message) -> Headline {
    unsure_because(plain(message), detail)
}

fn unsure_because(message: Message, detail: Message) -> Headline {
    Headline { tone: Tone::Unknown, message, detail: Some(detail), link: None }
}

fn offline() -> Headline {
    unsure(OFFLINE, plain("headline.offline_detail"))
}

fn change(message: Message, detail: Option<&Message>, link: Option<HeadlineLink>) -> Headline {
    Headline { tone: Tone::Change, message, detail: detail.cloned(), link }
}

/// Names the first place that can't be read, with its reason, and how many more there are.
fn first_unread(unread: &[UnreadPlace]) -> Result<Option<Message>, StoreError> {
    let Some((first, more)) = unread.split_first() else { return Ok(None) };
    let reason = MessageParam::Message(Box::new(plain(&format!("reason.{}", name_of(&first.reason)?))));
    let params: [Param; 2] = [node(&first.place.0), ("reason", reason)];
    Ok(Some(if more.is_empty() {
        with("headline.partly_unread", params)
    } else {
        with("headline.partly_unread_more", params.into_iter().chain([("count", how_many(more.len()))]))
    }))
}

/// What the parts of the headline look at.
#[derive(Clone, Copy)]
struct Looked<'a> {
    states: &'a [TargetState],
    /// The findings that are open and not folded away.
    open: &'a [&'a Finding],
    /// What is added to a sentence that says that all is fine, or that something changed.
    later: Option<&'a Message>,
    /// The problem that ended a few minutes ago.
    over: Option<&'a Finding>,
}

fn is_told_unread(finding: &Finding) -> bool {
    finding.source == SourceId::System(SystemId::A6)
}

fn with_todo(headline: Headline, todo: usize) -> Headline {
    let detail = headline.detail.clone().filter(|detail| todo > 0 && REASONS_WITH_TODO.contains(&detail.key.as_str()));
    let Some(detail) = detail else { return headline };
    let params = detail.params.unwrap_or_default().into_iter().chain([("count".to_owned(), how_many(todo))]).collect();
    Headline { detail: Some(Message { key: format!("{}_todo", detail.key), params: Some(params) }), ..headline }
}

impl Home<'_> {
    fn blind_headline(&self, blind: &TargetState) -> Result<Headline, StoreError> {
        let target = blind.target.0.as_str();
        let at = |key: &str| with(key, [node(target)]);
        Ok(match blind.reason {
            Some(StatusReason::NetworkDown) => offline(),
            Some(StatusReason::RequestsStopped) => unsure(UNDECIDED, at("headline.stopped_where")),
            Some(StatusReason::NoRule) if self.trouble_of(target)? == Some(Trouble::Refused) => unsure(UNDECIDED, at("headline.refused_where")),
            Some(StatusReason::NoRule) => unsure(UNDECIDED, at("headline.failing_where")),
            Some(StatusReason::WarmingUp | StatusReason::NotCheckedYet) => unsure(UNDECIDED, at("headline.warming_up_where")),
            // Nobody tried to read these. "We couldn't read" would say that something went wrong.
            Some(reason @ (StatusReason::NotBuilt | StatusReason::NotConnected)) => {
                let reason = MessageParam::Message(Box::new(plain(&format!("reason.{}", name_of(&reason)?))));
                unsure("headline.unknown", with("headline.partly_unread", [node(target), ("reason", reason)]))
            }
            _ => unsure("headline.unknown", at("headline.unknown_where")),
        })
    }

    /// All that can't be read belongs to one project, and for one reason. Then the title names that reason. "No answer" is only said
    /// if no place of the project answers. The site stands apart: the app opens it itself, without the provider.
    fn one_reason(&self, states: &[TargetState], unread: &[UnreadPlace]) -> Option<Message> {
        let group_of = |target: &str| {
            self.roads.node(target).filter(|node| node.kind != NodeKind::VercelSite).and_then(|node| node.group_id.as_ref()).map(|group| group.0.as_str())
        };
        let group = group_of(&unread.first()?.place.0)?;
        let is_all = |reason: StatusReason| unread.iter().all(|one| one.reason == reason && group_of(&one.place.0) == Some(group));
        if is_all(StatusReason::MissingPermission) {
            return Some(with("headline.no_permission", [node(group)]));
        }
        let watched = self.watched_places(states);
        let inside: Vec<_> = watched.into_iter().filter(|state| group_of(&state.target.0) == Some(group)).collect();
        let is_silent = !inside.is_empty() && inside.iter().all(|state| unread.iter().any(|one| one.place.0 == state.target.0));
        (is_silent && is_all(StatusReason::Timeout)).then(|| with("headline.silent", [node(group)]))
    }

    /// Everything that could be read is fine, but that is for the marks on the map to say. The headline says how many places nobody can check,
    /// and names the first with its reason.
    fn some_unread(&self, looked: Looked<'_>) -> Result<Option<Headline>, StoreError> {
        // That something can't be read is what this sentence says. Any other problem that is open, or a failure that is plain to see,
        // contradicts it.
        let others: Vec<&Finding> = looked.open.iter().copied().filter(|finding| !is_told_unread(finding)).collect();
        if others.iter().any(|one| is_alarm(one)) || self.visible_headline(Looked { open: &others, later: None, ..looked })?.is_some() {
            return Ok(None);
        }
        let unread = self.unread_places(looked.states)?;
        let watched = self.watched_places(looked.states);
        let read: Vec<_> = watched.into_iter().filter(|state| !unread.iter().any(|one| one.place.0 == state.target.0)).collect();
        let Some(first) = first_unread(&unread)? else { return Ok(None) };
        let counted = with("headline.some_unread", [("count", how_many(read.len() + unread.len())), ("unread", how_many(unread.len()))]);
        if let Some(message) = self.one_reason(looked.states, &unread) {
            return Ok(Some(unsure_because(message, counted)));
        }
        if read.is_empty() || !read.iter().all(|state| is_fine(state)) {
            return Ok(None);
        }
        Ok(Some(unsure_because(counted, first)))
    }

    fn is_site_open(&self) -> Result<bool, StoreError> {
        let sites = self.world.targets_of(TargetKind::Node(NodeKind::VercelSite));
        for site in &sites {
            if self.metric(&query("probe.ok", site, None), Aggregation::Min, SITE_OPEN)? != Some(1.0) {
                return Ok(false);
            }
        }
        Ok(!sites.is_empty())
    }

    fn is_few(&self, state: &TargetState) -> bool {
        state.verdict == Verdict::Insufficient && self.roads.node(&state.target.0).is_some()
    }

    /// Says in numbers how many failed where few requests come. `window`: the span that led to saying so.
    fn failing_few(&self, target: &str, window: i64) -> Result<Headline, StoreError> {
        let seen = self.seen(target, window)?;
        // A refused request can be one mistake of whoever sent it, so they only count if the server did not fail.
        Ok(if seen.server_errors > 0.0 {
            unsure(UNDECIDED, with("headline.failing_few_where", [node(target), ("failed", count(seen.server_errors))]))
        } else if seen.client_errors > 0.0 {
            unsure(UNDECIDED, with("headline.refused_few_where", [node(target), ("refused", count(seen.client_errors))]))
        } else {
            unsure(UNDECIDED, plain("headline.few_requests"))
        })
    }

    /// Too few requests came to judge any place. Only asked if no failure can be seen and no problem is open.
    fn few_headline(&self, states: &[TargetState]) -> Result<Option<Headline>, StoreError> {
        // That the site opens and that the database answers does not tell whether requests succeed.
        let by_requests = |target: &str| self.roads.node(target).is_some_and(|node| self.is_judged_by_requests(node.kind));
        let is_judged = states.iter().any(|state| state.verdict == Verdict::Clear && by_requests(&state.target.0));
        if is_judged || !states.iter().any(|state| self.is_few(state)) {
            return Ok(None);
        }
        // That the site opens is known. What is known comes first.
        Ok(Some(if self.is_site_open()? {
            unsure("headline.site_only", plain("headline.few_requests_rest"))
        } else {
            unsure(UNDECIDED, plain("headline.few_requests"))
        }))
    }

    /// Does whoever answers this problem know of the failures there? An answer to slowness or to fewer requests is none to failures.
    fn speaks_of_failure(&self, finding: &Finding, metrics: &[&str]) -> bool {
        let Some(rule) = self.input.rules.iter().find(|rule| rule.id == finding.rule_id) else { return false };
        if reads(rule, metrics) {
            return true;
        }
        // Rules that see no failure themselves but cover those that do speak of it only if they are critical: the warning about a domain
        // also comes while the site opens.
        let covers = |id: &String| rule.covers.as_ref().is_some_and(|covers| covers.contains(id));
        finding.severity == Severity::Critical && self.input.rules.iter().any(|one| covers(&one.id) && reads(one, metrics))
    }

    /// The places whose failures, as these metrics show them, the user answered. With the problem of a project come the places inside it that are judged by the rules
    /// it covers.
    fn answered_places<'f>(&'f self, open: impl IntoIterator<Item = &'f Finding>, metrics: &[&str]) -> BTreeSet<&'f str> {
        let mut places = BTreeSet::new();
        for finding in open.into_iter().filter(|one| one.acknowledged_at.is_some()) {
            let own = target_of(finding);
            let Some(mine) = self.input.rules.iter().find(|rule| rule.id == finding.rule_id) else { continue };
            if !self.speaks_of_failure(finding, metrics) {
                continue;
            }
            places.insert(own);
            let is_decided = |kind: NodeKind| self.decider_of(kind).is_some_and(|rule| mine.covers.as_ref().is_some_and(|covers| covers.contains(&rule.id)));
            let inside = self.roads.nodes.iter().filter(|one| one.group_id.as_ref().is_some_and(|group| group.0 == own));
            places.extend(inside.filter(|one| is_decided(one.kind)).map(|one| one.id.0.as_str()));
        }
        places
    }

    /// An address the app opened itself fails, and nobody answered that yet. The first page failing is news even if the health address
    /// was answered. An answer about another site is none about this one.
    fn new_probe_trouble(&self, looked: Looked<'_>, answered: &BTreeSet<&str>) -> Result<Option<ProbeTrouble>, StoreError> {
        let known_sites = self.answered_places(looked.open.iter().copied(), &["probe.ok"]);
        for state in looked.states {
            let target = state.target.0.as_str();
            let trouble = self.probe_trouble(target)?;
            if trouble.is_some() && (!answered.contains(target) || (trouble == Some(ProbeTrouble::Site) && !known_sites.contains(target))) {
                return Ok(trouble);
            }
        }
        Ok(None)
    }

    /// Failures that can be seen where nobody answered them. Even if no rule calls them a problem, neither "all is fine" nor "nothing
    /// new" is said while they show. The numbers are looked at whatever was decided: a rule may be off, or there may be none.
    fn visible_headline(&self, looked: Looked<'_>) -> Result<Option<Headline>, StoreError> {
        let answered = self.answered_places(looked.open.iter().copied().filter(|one| one.nature == Nature::Incident), &FAILURE_METRICS);
        let others: Vec<&TargetState> = looked.states.iter().filter(|state| !answered.contains(state.target.0.as_str())).collect();
        for state in others.iter().filter(|state| self.is_few(state)) {
            if self.trouble_of(&state.target.0)?.is_some() {
                return self.failing_few(&state.target.0, HOUR).map(Some);
            }
        }
        if let Some(news) = looked.open.iter().find(|one| one.nature == Nature::Incident && one.acknowledged_at.is_none()) {
            return Ok(Some(change(news.title.clone(), looked.later, Some(link_to(news)))));
        }
        if let Some(trouble) = self.new_probe_trouble(looked, &answered)? {
            let key = if trouble == ProbeTrouble::Site { "headline.site_failing" } else { "headline.health_failing" };
            return Ok(Some(change(plain(key), looked.later, None)));
        }
        let mut refusing = None;
        for state in &others {
            let target = state.target.0.as_str();
            let is_failing = self.has_failing_caller(target, WINDOW)?;
            match if is_failing { Some(Trouble::Failed) } else { self.world.trouble_now(target, self.world.now)? } {
                Some(Trouble::Failed) => return Ok(Some(change(with("headline.some_failing", [node(target)]), looked.later, None))),
                Some(Trouble::Refused) => refusing = refusing.or(Some(target)),
                None => {}
            }
        }
        if let Some(target) = refusing {
            return Ok(Some(change(with("headline.some_refused", [node(target)]), looked.later, None)));
        }
        for state in &others {
            if self.may_still_fail(&state.target.0)? {
                return self.failing_few(&state.target.0, LONG).map(Some);
            }
        }
        Ok(None)
    }

    /// A failure that shows now and that nobody answered: the first page, the health address, failed requests. Only places that are read
    /// now count. What a place showed before it went silent is not now. Refused requests are left out: many services have them every day.
    /// `missing` says what can't be read or confirmed. It stays in the second line, and the tone doesn't claim to know more.
    fn failing_now(&self, looked: Looked<'_>, missing: &Message) -> Result<Option<Headline>, StoreError> {
        let say = |message: Message| unsure_because(message, missing.clone());
        let answered = self.answered_places(looked.open.iter().copied().filter(|one| one.nature == Nature::Incident), &FAILURE_METRICS);
        let (mut opened, mut read) = (Vec::new(), Vec::new());
        for state in looked.states {
            let target = state.target.0.as_str();
            let Some(node) = self.roads.node(target) else { continue };
            let unread = self.unreadable(target, TargetKind::Node(node.kind));
            // Behind a login wall the first page can't be seen, but the health address can.
            if unread.is_none() || (unread == Some(StatusReason::SiteBlocksProbe) && self.probe_trouble(target)? == Some(ProbeTrouble::Health)) {
                opened.push(state.clone());
            }
            if unread.is_none() && !answered.contains(target) {
                read.push(state);
            }
        }
        if let Some(trouble) = self.new_probe_trouble(Looked { states: &opened, ..looked }, &answered)? {
            return Ok(Some(say(plain(if trouble == ProbeTrouble::Site { "headline.site_failing" } else { "headline.health_failing" }))));
        }
        let is_news = |one: &&&Finding| {
            let is_new = one.nature == Nature::Incident && one.acknowledged_at.is_none() && one.unconfirmed_since.is_none();
            is_new && self.speaks_of_failure(one, &FAILURE_METRICS) && read.iter().any(|state| state.target.0 == target_of(one))
        };
        if let Some(news) = looked.open.iter().find(is_news) {
            return Ok(Some(Headline { link: Some(link_to(news)), ..say(news.title.clone()) }));
        }
        let (few, enough): (Vec<&TargetState>, Vec<&TargetState>) = read.into_iter().partition(|state| self.is_few(state));
        for state in enough {
            let target = state.target.0.as_str();
            if self.has_failing_caller(target, WINDOW)? || self.world.trouble_now(target, self.world.now)? == Some(Trouble::Failed) {
                return Ok(Some(say(with("headline.some_failing", [node(target)]))));
            }
        }
        // This one says in its own second line how many of the few failed.
        for state in few {
            if self.trouble_of(&state.target.0)? == Some(Trouble::Failed) {
                return self.failing_few(&state.target.0, HOUR).map(Some);
            }
        }
        Ok(None)
    }

    /// What can't be read or confirmed right now, in one line.
    fn missing(&self, looked: Looked<'_>, blind: &[&TargetState]) -> Result<Option<Message>, StoreError> {
        if looked.open.iter().any(|one| is_alarm(one) && one.unconfirmed_since.is_some()) {
            return Ok(Some(plain("headline.unconfirmed")));
        }
        if let Some(unread) = first_unread(&self.unread_places(looked.states)?)? {
            return Ok(Some(unread));
        }
        let mut undecided = None;
        for state in blind {
            let told = self.blind_headline(state)?;
            if told.message.key != UNDECIDED {
                return Ok(told.detail);
            }
            // Where a failure shows but no rule is there to judge it, that sentence tells of the failure itself.
            if state.reason != Some(StatusReason::NoRule) {
                undecided = undecided.or(told.detail);
            }
        }
        Ok(undecided)
    }

    /// What is said while some place can't be judged. None if all of them can.
    fn unread_headline(&self, looked: Looked<'_>, visible: Option<&Headline>, blind: &[&TargetState]) -> Result<Option<Headline>, StoreError> {
        let mut told = Vec::new();
        for state in blind {
            told.push((*state, self.blind_headline(state)?));
        }
        let is_undecided = |headline: &Headline| headline.message.key == UNDECIDED;
        if let Some((_, unread)) = told.iter().find(|(_, headline)| !is_undecided(headline)) {
            // Only the login wall keeps the app from seeing the first page. All else is read.
            let is_only_walled = told.iter().all(|(state, headline)| state.reason == Some(StatusReason::SiteBlocksProbe) || is_undecided(headline));
            if let Some(visible) = visible.filter(|_| is_only_walled) {
                return Ok(Some(visible.clone()));
            }
            return Ok(Some(self.some_unread(looked)?.unwrap_or_else(|| unread.clone())));
        }
        let is_early = |state: &TargetState| matches!(state.reason, Some(StatusReason::WarmingUp | StatusReason::NotCheckedYet));
        Ok(told.iter().find(|(state, _)| !is_early(state)).or_else(|| told.first()).map(|(_, headline)| headline.clone()))
    }

    fn last_deployment(&self) -> Result<Option<MonitorEvent>, StoreError> {
        let mut last = None;
        for site in self.world.targets_of(TargetKind::Node(NodeKind::VercelSite)) {
            let live = self.world.view.events(self.world.service, EventKind::DeploymentLive, site, NEWS, self.world.now)?;
            last = live.into_iter().next_back().or(last);
        }
        Ok(last)
    }

    /// Without a problem that is loud enough to be the headline itself.
    fn quiet_headline(&self, looked: Looked<'_>) -> Result<Headline, StoreError> {
        if self.starting {
            return Ok(Headline { tone: Tone::Starting, message: plain("headline.starting"), detail: None, link: None });
        }
        let is_unavailable = |state: &&TargetState| state.verdict == Verdict::Unavailable && !self.is_unknown_place(&state.target.0);
        let unjudged: Vec<&TargetState> = looked.states.iter().filter(is_unavailable).collect();
        let blind: Vec<&TargetState> = unjudged.iter().copied().filter(|state| !self.is_only_inside(&state.target.0, &unjudged)).collect();
        if self.is_offline()? || self.is_cut_off(&blind) {
            return Ok(offline());
        }
        if let Some(missing) = self.missing(looked, &blind)?
            && let Some(failing) = self.failing_now(looked, &missing)?
        {
            return Ok(failing);
        }
        if let Some(old) = looked.open.iter().find(|one| is_alarm(one) && one.unconfirmed_since.is_some()) {
            return Ok(Headline { link: Some(link_to(old)), ..unsure("headline.unconfirmed", old.title.clone()) });
        }
        // No project was read yet. That there is no place to look at doesn't mean that all of them are fine.
        if self.world.map.groups.is_empty() {
            return Ok(unsure(UNDECIDED, plain("reason.not_checked_yet")));
        }
        let visible = self.visible_headline(looked)?;
        if let Some(unread) = self.unread_headline(looked, visible.as_ref(), &blind)? {
            return Ok(unread);
        }
        if let Some(visible) = visible {
            return Ok(visible);
        }
        let unknown = looked.states.iter().filter(|state| self.is_unknown_place(&state.target.0)).count();
        if unknown > 0 {
            let all = || unsure("headline.unknown", with("headline.places_unknown", [("count", how_many(unknown))]));
            return Ok(self.some_unread(looked)?.unwrap_or_else(all));
        }
        if let Some(known) = looked.open.iter().find(|one| one.acknowledged_at.is_some() && is_alarm(one)) {
            return Ok(change(plain("headline.acknowledged"), Some(&known.title), Some(link_to(known))));
        }
        if let Some(few) = self.few_headline(looked.states)? {
            return Ok(few);
        }
        // Good news speaks for all the time since. What was not read in it stays in the second line, under the sentence of before.
        let is_all_read = looked.later.is_none_or(|later| later.key == "headline.todo");
        if let Some(over) = looked.over.filter(|_| is_all_read) {
            return over_headline(over);
        }
        if let Some(deployment) = self.last_deployment()? {
            let same = if is_all_read { self.same_as_before(time(&deployment.at)?)? } else { 0 };
            let link = Some(HeadlineLink::Time { at: deployment.at, target: deployment.target });
            if same > 0 {
                let compared = with("headline.as_before_where", [("places", how_many(same))]);
                return Ok(change(plain("headline.as_before"), Some(&compared), link));
            }
            return Ok(change(plain("headline.deployed"), looked.later, link));
        }
        Ok(Headline { tone: Tone::Calm, message: plain("headline.calm"), detail: looked.later.cloned(), link: None })
    }

    /// A project that was read and is unsure only because of places in it. Those are named, not the project.
    fn is_only_inside(&self, target: &str, unjudged: &[&TargetState]) -> bool {
        let Some(group) = self.world.map.groups.iter().find(|group| group.id.0 == target) else { return false };
        let kind = match group.provider {
            Provider::Vercel => GroupKind::Vercel,
            Provider::Supabase => GroupKind::Supabase,
        };
        let is_in_it = |state: &&TargetState| self.world.group_of(&state.target.0) == Some(target);
        self.unreadable(target, TargetKind::Group(kind)).is_none() && unjudged.iter().any(is_in_it)
    }

    /// Is the missing internet the first reason why something could not be read?
    fn is_cut_off(&self, blind: &[&TargetState]) -> bool {
        use StatusReason::{NetworkDown, NoRule, NotCheckedYet, RequestsStopped, WarmingUp};
        let unread = blind.iter().find(|state| !matches!(state.reason, Some(RequestsStopped | NoRule | WarmingUp | NotCheckedYet)));
        unread.is_some_and(|state| state.reason == Some(NetworkDown))
    }

    /// What nobody can see for want of a key stands below a failure that shows, even one no rule names.
    fn failing_before_key(&self, looked: Looked<'_>, warning: &Finding) -> Result<Option<Headline>, StoreError> {
        if self.starting || self.is_offline()? {
            return Ok(None);
        }
        Ok(self.failing_now(looked, &warning.title)?.map(|failing| {
            // Where few requests come nothing can be decided, so the warning stays above and the line below holds how many failed.
            let message = if failing.message.key == UNDECIDED { warning.title.clone() } else { failing.message };
            Headline { tone: Tone::Warning, message, detail: failing.detail, link: failing.link.or_else(|| Some(link_to(warning))) }
        }))
    }

    pub fn headline_of(&self, findings: &[Finding], states: &[TargetState]) -> Result<Headline, StoreError> {
        let open: Vec<&Finding> = findings.iter().filter(|one| is_open(one) && one.folded_at.is_none()).collect();
        let is_loud = |one: &&&Finding| {
            let is_serious = one.severity == Severity::Critical || (one.severity == Severity::Warning && one.nature == Nature::Incident);
            is_serious && one.acknowledged_at.is_none() && one.unconfirmed_since.is_none()
        };
        let loud: Vec<&&Finding> = open.iter().filter(is_loud).collect();
        let todo = open.iter().filter(|one| one.nature == Nature::Preventive && one.severity != Severity::Critical).count();
        // The time that was not read tells how far "all is fine" is true, so it comes before what is to be taken care of.
        let later = match self.partly_unread()? {
            Some(unread) => Some(unread),
            None => (todo > 0).then(|| with("headline.todo", [("count", how_many(todo))])),
        };
        let Some((top, more)) = loud.split_first() else {
            return Ok(with_todo(
                self.quiet_headline(Looked { states, open: &open, later: later.as_ref(), over: just_over(findings, self.world.now)? })?,
                todo,
            ));
        };
        let looked = Looked { states, open: &open, later: later.as_ref(), over: None };
        if top.source == SourceId::System(SystemId::A6)
            && let Some(failing) = self.failing_before_key(looked, top)?
        {
            return Ok(failing);
        }
        Ok(Headline {
            tone: if top.severity == Severity::Critical { Tone::Critical } else { Tone::Warning },
            message: top.title.clone(),
            detail: if more.is_empty() { later } else { Some(with("headline.more", [("count", how_many(more.len()))])) },
            link: Some(link_to(top)),
        })
    }
}
