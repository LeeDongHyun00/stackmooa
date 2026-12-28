//! What is said about each place and each project. The model is the first half of scripts/stage1/lib/home.ts.

use std::cmp::Reverse;

use super::Home;
use super::glance::is_only_undecided;
use super::say::{count, how_many, lasting, plain, with};
use super::seen::{HOUR, MINUTE, ProbeTrouble};
use super::unread::unavailable;
use super::verdict::Ruling;
use crate::contracts::common::{Confidence, Message, MessageParam, Nature, Severity, StatusReason, TargetId, Verdict};
use crate::contracts::ingest::{EventKind, FlowGroup, FlowNode, NodeKind, Presence, Provider};
use crate::contracts::rules::{Aggregation, GroupKind, TargetKind};
use crate::contracts::screen::{Finding, FindingStatus, Health, TargetState};
use crate::rules::{Seen, Trouble, query, target_of};
use crate::store::{StoreError, time};

const FEW_REQUESTS: f64 = 100.0;
const RECENT: i64 = 10 * MINUTE;
/// The disk is read a few times a day.
const DISK: i64 = 48 * HOUR;
const GROUP_TEXT: &str = "summary.group";

/// Something to take care of in time (a warning) does not colour a place: the home screen answers whether all is fine now.
fn level_of(finding: &Finding) -> Severity {
    if finding.nature == Nature::Preventive && finding.severity == Severity::Warning { Severity::Info } else { finding.severity }
}

pub fn is_alarm(finding: &Finding) -> bool {
    finding.nature == Nature::Incident || finding.severity == Severity::Critical
}

pub fn is_open(finding: &Finding) -> bool {
    finding.status == FindingStatus::Open
}

/// The most serious one. Of two that are as serious: the one about the place itself, then one about a place inside it, and last one
/// that only touches them.
fn worst_of<'f>(findings: impl IntoIterator<Item = &'f Finding>, own: &str, inside: &[&str]) -> Option<&'f Finding> {
    let closeness = |finding: &Finding| match target_of(finding) {
        target if target == own => 2,
        target => u8::from(inside.contains(&target)),
    };
    findings.into_iter().min_by_key(|finding| (Reverse(level_of(finding)), Reverse(closeness(finding))))
}

const fn as_health(severity: Severity) -> Health {
    match severity {
        Severity::Info => Health::Info,
        Severity::Warning => Health::Warning,
        Severity::Critical => Health::Critical,
    }
}

fn health_of<'f>(findings: impl Iterator<Item = &'f Finding>, is_unsure: bool, has_failures: bool) -> Health {
    match findings.map(level_of).max() {
        Some(worst @ (Severity::Critical | Severity::Warning)) => as_health(worst),
        _ if is_unsure => Health::Unknown,
        Some(Severity::Info) => Health::Info,
        None if has_failures => Health::Info,
        None => Health::Ok,
    }
}

fn says_unread(message: &Message) -> bool {
    *message == unavailable()
}

/// Not "can't check right now": the app does not even know whether the place exists.
fn place_unknown() -> Message {
    plain("summary.place_unknown")
}

/// Refused requests (400-499) are not failures. A wrong password is refused, and nothing is broken.
fn refused(seen: Seen) -> Message {
    with("summary.refused", [("count", count(seen.requests)), ("refused", count(seen.client_errors))])
}

fn trouble_summary(trouble: Trouble, seen: Seen) -> Message {
    match trouble {
        Trouble::Failed => with("summary.failed", [("count", count(seen.requests)), ("failed", count(seen.server_errors))]),
        Trouble::Refused => refused(seen),
    }
}

/// A project follows the reason why its own item can't be read, or else the least certain of what is inside it.
fn group_verdict(own: Ruling, parts: &[&TargetState]) -> Ruling {
    if own.verdict == Verdict::Unavailable {
        return own;
    }
    let order = [Verdict::Firing, Verdict::Unavailable, Verdict::Insufficient, Verdict::Clear];
    let worst = order.into_iter().find_map(|verdict| parts.iter().find(|part| part.verdict == verdict));
    worst.map_or(Ruling { verdict: Verdict::Insufficient, reason: Some(StatusReason::LowTraffic) }, |part| Ruling::from(*part))
}

/// A project says the most serious thing that is open on it or inside it. `findings`: those; without the ones the user folded away.
fn like_worst(group: TargetState, findings: &[&Finding], inside: &[&str]) -> TargetState {
    let is_calm_text = group.summary.key == GROUP_TEXT;
    let confirmed = findings.iter().copied().filter(|one| one.unconfirmed_since.is_none());
    let Some(worst) = worst_of(confirmed, &group.target.0, inside) else {
        if is_calm_text && !findings.is_empty() {
            return TargetState { health: Health::Unknown, summary: plain("summary.unconfirmed"), ..group };
        }
        return group;
    };
    let level = level_of(worst);
    // Something to take care of in time does not hide that the project can't be read.
    if level == Severity::Info && !is_calm_text && says_unread(&group.summary) {
        return group;
    }
    let health = if level == Severity::Info && group.verdict == Verdict::Unavailable { Health::Unknown } else { as_health(level) };
    TargetState { health, summary: worst.title.clone(), confidence: worst.confidence, ..group }
}

impl Home<'_> {
    /// The first request came today, and the app knows that there was none before.
    fn first_request(&self, target: &str) -> Result<Option<Message>, StoreError> {
        let now = self.world.now;
        let events = self.world.view.events(self.world.service, EventKind::PlaceFirstSeen, target, i64::MAX, now)?;
        let Some(first) = events.first() else { return Ok(None) };
        let is_today = time(&first.at)? >= self.day_start;
        Ok(is_today.then(|| with("summary.first_request", [("time", MessageParam::Time(first.at.clone()))])))
    }

    /// If part of the last hour was not read, only as much is said as was read.
    fn of_last_hour(&self, target: &str, message: Message) -> Result<Message, StoreError> {
        let hour = self.last_hour(target)?;
        if hour.read == 0 {
            return Ok(unavailable());
        }
        if !hour.is_part {
            return Ok(message);
        }
        let params = message.params.unwrap_or_default().into_iter().chain([("duration".to_owned(), lasting(hour.read))]).collect();
        Ok(Message { key: format!("{}_part", message.key), params: Some(params) })
    }

    /// "No problems" is only said when the judgement is made (clear) and no failure can be seen either.
    fn request_summary(&self, node: &FlowNode, ruling: Ruling) -> Result<Message, StoreError> {
        let target = node.id.0.as_str();
        if ruling.reason == Some(StatusReason::RequestsStopped) {
            return Ok(plain("summary.stopped"));
        }
        let hour = self.seen(target, HOUR)?;
        if let Some(trouble) = self.trouble_of(target)? {
            return self.of_last_hour(target, trouble_summary(trouble, hour));
        }
        let all = || ("count", count(hour.requests));
        // Even one or two failures are told, whatever was decided. "No problems", or only the number of requests, would hide them.
        if hour.server_errors > 0.0 {
            return self.of_last_hour(target, with("summary.requests_failed", [all(), ("failed", count(hour.server_errors))]));
        }
        if self.misses_failures(target)? {
            return Ok(unavailable());
        }
        // Only now: failures that can be seen already are told while the rest is still being collected.
        if matches!(ruling.reason, Some(StatusReason::WarmingUp | StatusReason::NotCheckedYet)) {
            return Ok(plain("summary.warming_up"));
        }
        let is_clear = ruling.verdict == Verdict::Clear;
        if !(is_clear && self.is_judged_by_requests(node.kind))
            && let Some(first) = self.first_request(target)?
        {
            return Ok(first);
        }
        if hour.requests == 0.0 {
            return self.of_last_hour(target, plain("summary.quiet"));
        }
        if ruling.verdict == Verdict::Insufficient {
            return self.of_last_hour(target, with("summary.undecided", [all()]));
        }
        if !is_clear || hour.requests < FEW_REQUESTS {
            return self.of_last_hour(target, with("summary.few", [all()]));
        }
        // Refused requests are ordinary answers, but the card counts them. "No problems" beside that number would contradict it.
        if hour.client_errors > 0.0 {
            return self.of_last_hour(target, refused(hour));
        }
        let failed_sign_ins = self.failed_sign_ins(target)?;
        if failed_sign_ins > 0.0 {
            return self.of_last_hour(target, with("summary.sign_ins_failed", [all(), ("failed", count(failed_sign_ins))]));
        }
        self.of_last_hour(target, with("summary.requests", [all()]))
    }

    fn last(&self, metric: &str, target: &str, window: i64) -> Result<Option<f64>, StoreError> {
        self.metric(&query(metric, target, None), Aggregation::Last, window)
    }

    fn database_summary(&self, target: &str, ruling: Ruling) -> Result<Message, StoreError> {
        if ruling == Ruling::unavailable(StatusReason::NoRule) {
            return Ok(plain("summary.database_errors"));
        }
        let (disk, connections) = (self.last("disk.used_ratio", target, DISK)?, self.last("db.connection_ratio", target, RECENT)?);
        let (Some(disk), Some(connections)) = (disk, connections) else { return Ok(unavailable()) };
        Ok(with("summary.database", [("disk", MessageParam::Percent(disk)), ("connections", MessageParam::Percent(connections))]))
    }

    fn site_summary(&self, target: &str) -> Result<Message, StoreError> {
        if self.is_offline()? {
            return Ok(unavailable());
        }
        match self.probe_trouble(target)? {
            Some(ProbeTrouble::Site) => return Ok(plain("summary.site_failing")),
            Some(ProbeTrouble::Health) => return Ok(plain("summary.health_failing")),
            None => {}
        }
        let load = self.last("probe.total_ms", target, RECENT)?;
        Ok(load.map_or_else(|| plain("summary.probe_only"), |load| with("summary.site", [("load", MessageParam::Ms(load))])))
    }

    fn summary_of(&self, node: &FlowNode, ruling: Ruling) -> Result<Message, StoreError> {
        if node.presence == Presence::Unknown {
            return Ok(place_unknown());
        }
        match node.kind {
            NodeKind::Client => Ok(plain("summary.client")),
            NodeKind::SupabaseDatabase => self.database_summary(&node.id.0, ruling),
            NodeKind::VercelSite => self.site_summary(&node.id.0),
            _ => self.request_summary(node, ruling),
        }
    }

    /// The rules may say it is fine, but if the value for the screen could not be read it is not called fine. So it is for a site while
    /// the internet is gone.
    fn unless_unread(&self, ruling: Ruling, calm: &Message) -> Result<Ruling, StoreError> {
        if ruling.verdict != Verdict::Clear || !says_unread(calm) {
            return Ok(ruling);
        }
        Ok(Ruling::unavailable(if self.is_offline()? { StatusReason::NetworkDown } else { StatusReason::NoNewData }))
    }

    fn state_for(&self, target: &str, ruling: Ruling, calm: Message, findings: &[Finding]) -> Result<TargetState, StoreError> {
        let mine: Vec<&Finding> = findings.iter().filter(|one| is_open(one) && one.targets.iter().any(|place| place.0 == target)).collect();
        let confirmed = || mine.iter().copied().filter(|one| one.unconfirmed_since.is_none());
        let loud = worst_of(confirmed().filter(|one| is_alarm(one)), target, &[]);
        let has_old = mine.iter().any(|one| is_alarm(one) && one.unconfirmed_since.is_some());
        let last = if confirmed().any(|one| one.nature == Nature::Incident) {
            Ruling { verdict: Verdict::Firing, reason: None }
        } else if has_old && !ruling.is_unsure() {
            Ruling::unavailable(StatusReason::WarmingUp)
        } else {
            self.unless_unread(ruling, &calm)?
        };
        let is_unread = last.verdict == Verdict::Unavailable && !is_only_undecided(last.reason);
        let summary = match loud {
            Some(finding) => finding.title.clone(),
            None if is_unread && calm != place_unknown() => unavailable(),
            None if has_old => plain("summary.unconfirmed"),
            None => calm,
        };
        let has_failures = self.trouble_of(target)?.is_some() || self.probe_trouble(target)?.is_some();
        Ok(TargetState {
            target: TargetId(target.to_owned()),
            health: health_of(confirmed().filter(|one| one.folded_at.is_none()), last.is_unsure() || says_unread(&summary), has_failures),
            verdict: last.verdict,
            reason: last.reason,
            confidence: loud.map_or(Confidence::Confirmed, |finding| finding.confidence),
            summary,
            finding_ids: mine.iter().map(|finding| finding.id.clone()).collect(),
        })
    }

    fn group_state(&self, group: &FlowGroup, parts: &[TargetState], findings: &[Finding]) -> Result<TargetState, StoreError> {
        let id = group.id.0.as_str();
        let inside: Vec<&TargetState> = parts.iter().filter(|part| self.world.group_of(&part.target.0) == Some(id)).collect();
        // Nobody watches a place that may not exist. It is not counted and does not make the project unsure.
        let known: Vec<&TargetState> = inside.iter().copied().filter(|part| !self.is_unknown_place(&part.target.0)).collect();
        let kind = match group.provider {
            Provider::Vercel => GroupKind::Vercel,
            Provider::Supabase => GroupKind::Supabase,
        };
        let watched = known.iter().filter(|part| part.verdict != Verdict::NotApplicable).count();
        let ruling = group_verdict(self.judge_target(id, TargetKind::Group(kind))?, &known);
        let own = self.state_for(id, ruling, with(GROUP_TEXT, [("count", how_many(watched))]), findings)?;
        let places: Vec<&str> = inside.iter().map(|part| part.target.0.as_str()).collect();
        let is_here =
            |one: &&Finding| is_open(one) && one.folded_at.is_none() && one.targets.iter().any(|place| place.0 == id || places.contains(&place.0.as_str()));
        Ok(like_worst(own, &findings.iter().filter(is_here).collect::<Vec<_>>(), &places))
    }

    /// The projects first, then the places.
    pub fn states_of(&self, findings: &[Finding]) -> Result<Vec<TargetState>, StoreError> {
        let mut parts = Vec::new();
        for node in self.roads.nodes.iter().filter(|node| node.presence != Presence::Absent) {
            let ruling = self.judge_target(&node.id.0, TargetKind::Node(node.kind))?;
            parts.push(self.state_for(&node.id.0, ruling, self.summary_of(node, ruling)?, findings)?);
        }
        let tops = self.world.map.groups.iter().map(|group| self.group_state(group, &parts, findings)).collect::<Result<Vec<_>, _>>()?;
        Ok(tops.into_iter().chain(parts).collect())
    }
}
