//! What may be said beside the headline: how many places are watched, which of them are fine, what could not be read, and the last hour
//! of one place. The model is scripts/stage1/lib/glance.ts.

use super::Home;
use super::flow::{Decided, rounded, whole};
use super::seen::{HOUR, MINUTE};
use crate::contracts::common::{MessageParam, NodeId, StatusReason, TargetId, Verdict};
use crate::contracts::ingest::{FlowNode, NodeKind, Presence};
use crate::contracts::rules::{TargetKind, UsualPick};
use crate::contracts::screen::{CountedHour, Finding, FindingStatus, Glance, Headline, HeadlineLink, Health, PlaceHour, TargetState, UnreadPlace};
use crate::rules::{Context, Value, World, evaluate, query, seconds};
use crate::store::{StoreError, iso};

const HALF_HOUR: i64 = 30 * MINUTE;
/// The place whose hour is shown. The order is fixed, so the chart does not jump from place to place.
const HOUR_OF: [NodeKind; 4] = [NodeKind::SupabaseDataApi, NodeKind::VercelFunctions, NodeKind::SupabaseEdgeFunctions, NodeKind::SupabaseAuth];
/// The rules that know what is too much or too little. Their limits stand in the rule files only.
const USUAL_RULES: [&str; 2] = ["sb-4.traffic-up", "sb-4.traffic-down"];
/// Below this those rules have no opinion, and neither has the app.
const ENOUGH_TO_COMPARE: f64 = 100.0;

/// The place was read, but it can't be judged yet.
pub const fn is_only_undecided(reason: Option<StatusReason>) -> bool {
    matches!(reason, Some(StatusReason::RequestsStopped | StatusReason::NoRule | StatusReason::WarmingUp | StatusReason::NotCheckedYet))
}

/// Judged, and nothing is wrong or needs a look.
pub fn is_fine(state: &TargetState) -> bool {
    state.health == Health::Ok && state.verdict == Verdict::Clear
}

fn node_id(target: &TargetId) -> NodeId {
    NodeId(target.0.clone())
}

/// The places that can have counts. The same list as `http.requests` has in vocabulary.json.
pub const fn is_counted(kind: NodeKind) -> bool {
    match kind {
        NodeKind::VercelFunctions
        | NodeKind::SupabaseDataApi
        | NodeKind::SupabaseAuth
        | NodeKind::SupabaseStorage
        | NodeKind::SupabaseRealtime
        | NodeKind::SupabaseEdgeFunctions => true,
        NodeKind::Client | NodeKind::VercelSite | NodeKind::SupabaseDatabase => false,
    }
}

/// The places a headline speaks of: those of its problem, or the one it names.
fn spoken_of(headline: &Headline, findings: &[Finding]) -> Vec<String> {
    let linked: Vec<String> = match &headline.link {
        Some(HeadlineLink::Finding { id, opened_at }) => {
            let found = findings.iter().find(|one| one.id == *id && one.started_at == *opened_at);
            found.into_iter().flat_map(|one| &one.targets).map(|target| target.0.clone()).collect()
        }
        Some(HeadlineLink::Time { target, .. }) => vec![target.0.clone()],
        None => Vec::new(),
    };
    let said = [Some(&headline.message), headline.detail.as_ref()];
    let params = said.into_iter().flatten().filter_map(|message| message.params.as_ref()).flat_map(|params| params.values());
    let named = params.filter_map(|param| if let MessageParam::Node(node) = param { Some(node.0.clone()) } else { None });
    linked.into_iter().chain(named).collect()
}

impl Home<'_> {
    /// The visitors are on the map too, but no rule decides about them.
    fn is_place(&self, target: &str) -> bool {
        self.roads.node(target).is_some_and(|node| self.decider_of(node.kind).is_some())
    }

    /// Places with a rule that decides about them. A place that may not exist is not watched.
    pub fn watched_places<'s>(&self, states: &'s [TargetState]) -> Vec<&'s TargetState> {
        let is_watched =
            |state: &&TargetState| self.is_place(&state.target.0) && state.verdict != Verdict::NotApplicable && !self.is_unknown_place(&state.target.0);
        states.iter().filter(is_watched).collect()
    }

    pub fn unread_places(&self, states: &[TargetState]) -> Result<Vec<UnreadPlace>, StoreError> {
        let is_unread = |state: &&TargetState| {
            state.verdict == Verdict::Unavailable
                && self.is_place(&state.target.0)
                && (self.is_unknown_place(&state.target.0) || !is_only_undecided(state.reason))
        };
        let since = |target: &str| self.roads.node(target).and_then(|node| self.unread_since(target, TargetKind::Node(node.kind)));
        let told = |state: &TargetState| {
            Ok(UnreadPlace {
                place: node_id(&state.target),
                reason: state.reason.unwrap_or(StatusReason::NotCheckedYet),
                since: since(&state.target.0).map(iso).transpose()?,
            })
        };
        states.iter().filter(is_unread).map(told).collect()
    }

    /// Was the half hour before this time within the limits of the rules that watch for too many and too few requests?
    fn is_usual(&self, node: &FlowNode, now: i64) -> Result<bool, StoreError> {
        let world = World {
            view: self.world.view,
            service: self.world.service,
            now,
            running_since: self.world.running_since,
            map: self.world.map.clone(),
            coverage: self.world.coverage.clone(),
        };
        for id in USUAL_RULES {
            let Some(rule) = self.input.rules.iter().find(|rule| rule.id == id) else { return Ok(false) };
            let context = Context {
                world: &world,
                rule,
                kind: TargetKind::Node(node.kind),
                target: &node.id.0,
                group: None,
                answers: self.input.answers,
                about: Vec::new(),
            };
            let read = context.values()?;
            let is_enough = |name: &str| read.values.get(name).and_then(Value::number).is_some_and(|value| value >= ENOUGH_TO_COMPARE);
            let is_within = rule.levels.iter().all(|level| evaluate(&level.when, &read.values) == Some(false));
            if read.is_learning || !is_enough("requests") || !is_enough("usualRequests") || !is_within {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn hour_place(&self) -> Option<&FlowNode> {
        let of = |kind: NodeKind| self.roads.nodes.iter().filter(move |node| node.kind == kind && node.presence == Presence::Present);
        HOUR_OF.into_iter().flat_map(of).find(|node| self.unreadable(&node.id.0, TargetKind::Node(node.kind)).is_none())
    }

    /// The values of a span cell by cell. None where not all of a cell was read.
    fn cells_of(&self, metric: &str, target: &str, start: i64, step: i64) -> Result<Vec<Option<u32>>, StoreError> {
        let asked = query(metric, target, None);
        let found = self.world.view.known_sums(self.world.service, &asked, start, step, HOUR / step)?;
        Ok(found.iter().map(|one| (one.known_ms >= step).then(|| whole(one.sum))).collect())
    }

    /// The hour up to now. What nobody read stays None; `read_to` tells what can still come.
    fn counted_hour(&self, findings: &[Finding], node: &FlowNode) -> Result<Option<CountedHour>, StoreError> {
        let (view, service, target, now) = (self.world.view, self.world.service, node.id.0.as_str(), self.world.now);
        let asked = query("http.requests", target, None);
        let Some(read_to) = view.last_end(service, &asked, now)? else { return Ok(None) };
        // The cells can't be cut, so all are as long as the longest. The last one holds now.
        let step = view.longest_step(service, &asked, now - HOUR, now)?.unwrap_or(MINUTE).clamp(MINUTE, HOUR);
        let count = (HOUR / step).max(2);
        let start = (now.div_euclid(step) + i64::from(now.rem_euclid(step) > 0) - count) * step;
        let cells_of = |metric: &str| -> Result<Vec<Option<u32>>, StoreError> {
            let found = view.known_sums(service, &query(metric, target, None), start, step, count)?;
            let ends = (1..=count).map(|index| start + index * step);
            Ok(found.iter().zip(ends).map(|(one, end)| (end <= read_to && one.known_ms >= step).then(|| whole(one.sum))).collect())
        };
        let requests = cells_of("http.requests")?;
        let failed = cells_of("http.server_errors")?.into_iter().zip(&requests).map(|(failed, requests)| requests.and(failed)).collect();
        let usual = self.hour_of(findings, node)?;
        Ok(Some(CountedHour {
            place: node.id.clone(),
            start: iso(start)?,
            step_sec: u32::try_from(step / 1000).unwrap_or(u32::MAX),
            requests,
            failed,
            read_to: iso(read_to)?,
            usual_per_minute: usual.as_ref().and_then(|hour| hour.usual_per_minute),
            is_as_usual: usual.is_some_and(|hour| hour.is_as_usual),
        }))
    }

    fn hours_of(&self, findings: &[Finding]) -> Result<Vec<CountedHour>, StoreError> {
        let counted = self.world.map.nodes.iter().filter(|node| node.presence == Presence::Present && is_counted(node.kind));
        counted.filter_map(|node| self.counted_hour(findings, node).transpose()).collect()
    }

    fn ring_of(&self, hours: &[CountedHour], headline: &Headline, findings: &[Finding]) -> Option<NodeId> {
        let has_hour = |id: &str| hours.iter().map(|hour| &hour.place).find(|place| place.0 == id);
        let in_order = HOUR_OF.into_iter().flat_map(|kind| self.roads.nodes.iter().filter(move |node| node.kind == kind));
        spoken_of(headline, findings)
            .iter()
            .find_map(|id| has_hour(id))
            .or_else(|| self.hour_place().and_then(|node| has_hour(&node.id.0)))
            .or_else(|| in_order.map(|node| node.id.0.as_str()).find_map(has_hour))
            .or_else(|| hours.first().map(|hour| &hour.place))
            .cloned()
    }

    fn hour_of(&self, findings: &[Finding], node: &FlowNode) -> Result<Option<PlaceHour>, StoreError> {
        let (view, service, target) = (self.world.view, self.world.service, node.id.0.as_str());
        let asked = query("http.requests", target, None);
        let newest = view.read_until(service, &asked, self.world.now)?;
        // After a look back in time the hour holds longer cells beside the minutes. They can't be cut, so all are as long as the longest.
        let step = view.longest_step(service, &asked, newest - HOUR, newest)?.unwrap_or(MINUTE).clamp(MINUTE, HOUR);
        let end = newest.div_euclid(step) * step;
        let start = end - HOUR;
        let requests = self.cells_of("http.requests", target, start, step)?;
        if requests.iter().all(Option::is_none) {
            return Ok(None);
        }
        // Requests and failures can come from different reads. A number of failures belongs beside the requests only if it was read for the same time.
        let failed = self.cells_of("http.server_errors", target, start, step)?;
        let failures = failed.iter().zip(&requests).filter(|(_, requests)| requests.is_some()).map(|(failed, _)| *failed).sum();
        let is_told = findings
            .iter()
            .any(|one| one.status == FindingStatus::Open && USUAL_RULES.contains(&one.rule_id.as_str()) && one.targets.iter().any(|place| place.0 == target));
        let is_whole = !requests.contains(&None);
        let usual = view.usual(service, &asked, HALF_HOUR, end, UsualPick::Max)?;
        Ok(Some(PlaceHour {
            place: node.id.clone(),
            start: iso(start)?,
            step_sec: u32::try_from(step / 1000).unwrap_or(u32::MAX),
            requests,
            failures,
            usual_per_minute: usual.map(|usual| rounded(usual * 600.0 / seconds(HALF_HOUR)) / 10.0),
            is_as_usual: !is_told && is_whole && self.is_usual(node, end)? && self.is_usual(node, end - HALF_HOUR)?,
        }))
    }

    pub fn glance_of(&self, decided: Decided<'_>, headline: &Headline) -> Result<Glance, StoreError> {
        let watched = self.watched_places(decided.states);
        let (mut fine, mut opens) = (Vec::new(), Vec::new());
        for state in watched.iter().filter(|state| is_fine(state)) {
            // The site opens, but the requests that follow fail behind it.
            let is_site = self.roads.node(&state.target.0).is_some_and(|node| node.kind == NodeKind::VercelSite);
            let mut only_opens = false;
            for edge in self.world.map.edges.iter().filter(|edge| is_site && edge.to.0 == state.target.0) {
                only_opens = only_opens || self.flow_of(edge, decided)?.failing;
            }
            if only_opens { opens.push(node_id(&state.target)) } else { fine.push(node_id(&state.target)) }
        }
        let count = u32::try_from(watched.len()).unwrap_or(u32::MAX);
        let hour = self.hour_place().map(|node| self.hour_of(decided.findings, node)).transpose()?.flatten();
        let hours = self.hours_of(decided.findings)?;
        let ring = self.ring_of(&hours, headline, decided.findings);
        Ok(Glance { watched: count, fine, opens, unread: self.unread_places(decided.states)?, hour, hours, ring })
    }
}
