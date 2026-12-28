//! Works out the map (places and roads) from what the collectors have seen. The rules are data: docs/stage1/registry/roads.json.
//!
//! The result depends only on the set of messages. Parts, late messages, repeats and any order give the same map.
//! The model is scripts/stage1/lib/map.ts.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::StoreError;
use super::convert::{HOUR, MINUTE, iso, json_of, millis};
use crate::contracts::common::{EdgeId, GroupId, Label, NodeId};
use crate::contracts::ingest::{Caller, EdgeEvidence, EventKind, FlowEdge, FlowGroup, FlowNode, NodeKind, Presence, Provider, TopologyUpdate};
use crate::contracts::registry::{DecidedBy, PlaceEntry, RoadEntry, RoadRegistry, RoadWhen};

const REGISTER: &str = include_str!("../../../docs/stage1/registry/roads.json");
/// The clock of the PC counts as right up to this much, so times of a provider are compared this loosely.
const TOLERATED: i64 = 2 * MINUTE;
/// So long after a deployment the look at it may take. Until then the answer from before it stays.
const LOOK: i64 = 10 * MINUTE;
/// A log that is a little behind the counts is not missing. It will answer in a moment.
const LOG_LATE: i64 = HOUR;

pub fn roads() -> Result<&'static RoadRegistry, StoreError> {
    static ROADS: OnceLock<Option<RoadRegistry>> = OnceLock::new();
    ROADS.get_or_init(|| serde_json::from_str(REGISTER).ok()).as_ref().ok_or_else(|| StoreError::Other("the register of roads can't be read".to_owned()))
}

/// The first and the last time something was seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Seen {
    pub first: i64,
    pub last: i64,
}

impl Seen {
    fn and(self, other: Self) -> Self {
        Self { first: self.first.min(other.first), last: self.last.max(other.last) }
    }
}

/// The two newest complete reads of one collector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Reads {
    pub newest: i64,
    pub before: Option<i64>,
}

impl Reads {
    fn with(self, at: i64) -> Self {
        match at.cmp(&self.newest) {
            Ordering::Greater => Self { newest: at, before: Some(self.newest) },
            Ordering::Equal => self,
            Ordering::Less => Self { before: self.before.max(Some(at)), ..self },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Named {
    pub as_of: i64,
    pub label: Label,
    pub region: Option<String>,
}

/// Everything known about one project.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Group {
    pub provider: Provider,
    pub named: Option<Named>,
    pub places: BTreeMap<NodeKind, Seen>,
    pub calls: BTreeMap<(NodeKind, Caller), Seen>,
    pub reads: BTreeMap<String, Reads>,
}

/// By the id of the group.
pub(super) type Memory = BTreeMap<String, Group>;

/// The map as the screen gets it.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowMap {
    pub groups: Vec<FlowGroup>,
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
}

/// The time of the screen, and what happened that can make an old "not in use" worthless.
pub(super) struct Moment {
    pub now: i64,
    pub changes: Vec<(EventKind, String, i64)>,
}

/// `supabase@r2` belongs to Supabase. None for anything else.
pub(super) fn provider_of(group: &str) -> Option<Provider> {
    match group.split_once('@')?.0 {
        "vercel" => Some(Provider::Vercel),
        "supabase" => Some(Provider::Supabase),
        _ => None,
    }
}

impl Group {
    pub fn new(provider: Provider) -> Self {
        Self { provider, named: None, places: BTreeMap::new(), calls: BTreeMap::new(), reads: BTreeMap::new() }
    }

    /// What is known after one more message. None if a time in it can't be read.
    pub fn with(mut self, message: &TopologyUpdate) -> Result<Option<Self>, StoreError> {
        let Some(as_of) = millis(&message.as_of) else { return Ok(None) };
        let by_project = roads()?.places.iter().filter(|place| place.decided_by == DecidedBy::Project && place.provider == Some(self.provider));
        for place in by_project {
            widen(&mut self.places, place.kind, Seen { first: as_of, last: as_of });
        }
        for place in &message.places {
            let (Some(first), Some(last)) = (millis(&place.first_seen_at), millis(&place.last_seen_at)) else { return Ok(None) };
            widen(&mut self.places, place.kind, Seen { first, last });
        }
        for call in &message.calls {
            let (Some(first), Some(last)) = (millis(&call.first_seen_at), millis(&call.last_seen_at)) else { return Ok(None) };
            widen(&mut self.calls, (call.to, call.caller), Seen { first, last });
        }
        if message.complete {
            let reads = self.reads.get(&message.collector).map_or(Reads { newest: as_of, before: None }, |reads| reads.with(as_of));
            self.reads.insert(message.collector.clone(), reads);
        }
        if let Some(label) = &message.group.label {
            let given = Named { as_of, label: label.clone(), region: message.group.region.clone() };
            let is_newer = self.named.as_ref().map_or(Ok(true), |before| is_newer(&given, before))?;
            self.named = if is_newer { Some(given) } else { self.named };
        }
        Ok(Some(self))
    }

    /// A place that was called is there, even if only the call was reported.
    fn seen(&self, kind: NodeKind) -> Option<Seen> {
        let calls = self.calls.iter().filter(|((to, _), _)| *to == kind).map(|(_, seen)| *seen);
        calls.chain(self.places.get(&kind).copied()).reduce(Seen::and)
    }
}

fn widen<K: Ord>(all: &mut BTreeMap<K, Seen>, key: K, seen: Seen) {
    all.entry(key).and_modify(|known| *known = known.and(seen)).or_insert(seen);
}

/// The newest name wins. Two names of the same moment are told apart by their text, so the order of arrival does not matter.
fn is_newer(given: &Named, before: &Named) -> Result<bool, StoreError> {
    let text = |named: &Named| json_of(&(&named.label, &named.region));
    Ok(given.as_of > before.as_of || (given.as_of == before.as_of && text(given)? > text(before)?))
}

/// One place of the map while it is worked out.
pub(super) struct Place<'a> {
    pub kind: NodeKind,
    pub id: String,
    pub presence: Presence,
    pub seen: Option<Seen>,
    /// None for the users.
    pub group: Option<(&'a str, &'a Group)>,
}

impl Place<'_> {
    fn is_on_map(&self) -> bool {
        self.presence != Presence::Absent
    }

    /// Two projects of the same provider do not share roads.
    fn can_meet(&self, other: &Self) -> bool {
        match (self.group, other.group) {
            (Some((id, group)), Some((other_id, other_group))) => id == other_id || group.provider != other_group.provider,
            _ => true,
        }
    }

    fn node(&self) -> Result<FlowNode, StoreError> {
        Ok(FlowNode {
            id: NodeId(self.id.clone()),
            kind: self.kind,
            group_id: self.group.map(|(id, _)| GroupId(id.to_owned())),
            label: Label::Key { key: format!("node.{}", name(self.kind)?) },
            presence: self.presence,
            first_seen_at: self.seen.map(|seen| iso(seen.first)).transpose()?,
            last_seen_at: self.seen.map(|seen| iso(seen.last)).transpose()?,
        })
    }
}

fn name(kind: NodeKind) -> Result<String, StoreError> {
    super::convert::name_of(&kind)
}

pub(super) fn alias_of(id: &str) -> &str {
    id.rsplit('@').next().unwrap_or(id)
}

/// `vercel@r1` and `supabase.data_api` give `data_api@r1`.
fn id_of(kind: NodeKind, group: &str) -> Result<String, StoreError> {
    let name = name(kind)?;
    Ok(format!("{}@{}", name.rsplit('.').next().unwrap_or(&name), alias_of(group)))
}

fn in_order(memory: &Memory) -> Vec<(&str, &Group)> {
    let of = |provider: Provider| memory.iter().filter(move |(_, group)| group.provider == provider).map(|(id, group)| (id.as_str(), group));
    of(Provider::Vercel).chain(of(Provider::Supabase)).collect()
}

/// All places, those that are not there included. Without a moment "not in use" is taken as it was read.
pub(super) fn places_of<'a>(memory: &'a Memory, moment: Option<&Moment>) -> Result<Vec<Place<'a>>, StoreError> {
    let users = Place { kind: NodeKind::Client, id: name(NodeKind::Client)?, presence: Presence::Present, seen: None, group: None };
    let mut places = vec![users];
    for (id, group) in in_order(memory) {
        for entry in roads()?.places.iter().filter(|entry| entry.provider == Some(group.provider)) {
            let seen = group.seen(entry.kind);
            let found = presence_seen(group, entry, seen);
            // "Not in use" is an answer from the past: if nobody could look again for too long, it is not known any more.
            let is_old = found == Presence::Absent && moment.is_some_and(|moment| is_too_old(id, group, entry, moment));
            let presence = if is_old { Presence::Unknown } else { found };
            places.push(Place { kind: entry.kind, id: id_of(entry.kind, id)?, presence, seen, group: Some((id, group)) });
        }
    }
    Ok(places)
}

fn presence_seen(group: &Group, entry: &PlaceEntry, seen: Option<Seen>) -> Presence {
    if matches!(entry.decided_by, DecidedBy::Always | DecidedBy::Project) {
        return Presence::Present;
    }
    let mut reads = entry.collectors.iter().map(|collector| group.reads.get(collector));
    let Some(seen) = seen else { return if reads.all(|read| read.is_some()) { Presence::Absent } else { Presence::Unknown } };
    // Silence never takes a place away. Only the provider's own list can, when two complete reads in a row miss it.
    let is_gone = entry.decided_by == DecidedBy::List && reads.all(|read| read.and_then(|read| read.before).is_some_and(|before| before > seen.last));
    if is_gone { Presence::Absent } else { Presence::Present }
}

/// What was read of a deployment says nothing about the next one. If nobody could look at that one, it is not known what it has.
fn is_too_old(id: &str, group: &Group, entry: &PlaceEntry, Moment { now, changes }: &Moment) -> bool {
    let read_at = |collector: &String| group.reads.get(collector).map(|read| read.newest);
    // Whoever reads the project hears of the next deployment. If nobody can read that either, there may have been one.
    let project = entry.absent_while.as_ref().and_then(read_at);
    let is_forgotten = |read: i64| entry.absent_for_sec.is_some_and(|sec| now - project.map_or(read, |project| project.max(read)) > i64::from(sec) * 1000);
    // A time ahead of the clock was written by a wrong one, and says nothing about how long ago it was.
    let is_ahead = |read: i64| read - now > TOLERATED;
    let changed = |read: i64| {
        let mut mine = changes.iter().filter(|(kind, target, _)| Some(*kind) == entry.absent_until && alias_of(target) == alias_of(id));
        mine.any(|(_, _, at)| *at > read && now - at > LOOK)
    };
    entry.collectors.iter().filter_map(read_at).any(|read| is_forgotten(read) || is_ahead(read) || changed(read))
}

/// Where a request without a label may come from: a place that runs the owner's code.
fn is_program(kind: NodeKind) -> Result<bool, StoreError> {
    Ok(kind != NodeKind::Client && roads()?.callers.iter().any(|caller| caller.place == Some(kind)))
}

/// A road and when it was used. None in `seen` if that is not known.
struct Found {
    evidence: EdgeEvidence,
    seen: Option<Seen>,
}

/// A road that needs a request to be seen. None if nothing speaks for it.
fn called_road(places: &[Place<'_>], from: &Place<'_>, to: &Place<'_>) -> Result<Option<Found>, StoreError> {
    let Some((_, group)) = to.group else { return Ok(None) };
    let roads = roads()?;
    let calls = |caller: Caller| group.calls.get(&(to.kind, caller)).copied();
    if let Some(seen) = roads.callers.iter().filter(|entry| entry.place == Some(from.kind)).filter_map(|entry| calls(entry.caller)).reduce(Seen::and) {
        // Two projects with functions carry the same label. The log does not say which of them asked.
        let has_twin = places.iter().any(|place| place.kind == from.kind && place.id != from.id && place.is_on_map() && place.can_meet(to));
        return Ok(Some(Found { evidence: if has_twin { EdgeEvidence::Assumed } else { EdgeEvidence::Observed }, seen: Some(seen) }));
    }
    let may_be_unlabelled = is_program(from.kind)?;
    if let Some(seen) = calls(Caller::Unknown).filter(|_| may_be_unlabelled) {
        return Ok(Some(Found { evidence: EdgeEvidence::Assumed, seen: Some(seen) }));
    }
    // The place is in use but the log that says who asked has not answered for that time: most likely the users. Withdrawn when the log answers.
    let read = group.reads.get(&roads.calls_from).map(|read| read.newest);
    let is_log_missing = read.is_none_or(|read| to.seen.is_some_and(|seen| seen.last - read > LOG_LATE));
    let has_calls = group.calls.keys().any(|(kind, _)| *kind == to.kind);
    let is_likely = from.kind == NodeKind::Client && to.presence == Presence::Present && !has_calls && is_log_missing;
    Ok(is_likely.then_some(Found { evidence: EdgeEvidence::Assumed, seen: None }))
}

fn edge_of(places: &[Place<'_>], road: &RoadEntry, from: &Place<'_>, to: &Place<'_>) -> Result<Option<FlowEdge>, StoreError> {
    let found = match road.when {
        RoadWhen::Always => Some(Found { evidence: road.evidence, seen: None }),
        RoadWhen::Called => called_road(places, from, to)?,
    };
    let Some(Found { evidence, seen }) = found else { return Ok(None) };
    let is_sure = from.presence == Presence::Present && to.presence == Presence::Present;
    Ok(Some(FlowEdge {
        id: EdgeId(format!("{}>{}", from.id, to.id)),
        from: NodeId(from.id.clone()),
        to: NodeId(to.id.clone()),
        evidence: if is_sure { evidence } else { EdgeEvidence::Assumed },
        first_seen_at: seen.map(|seen| iso(seen.first)).transpose()?,
        last_seen_at: seen.map(|seen| iso(seen.last)).transpose()?,
    }))
}

fn group_of(id: &str, group: &Group) -> Result<FlowGroup, StoreError> {
    let named = group.named.as_ref();
    let unnamed = Label::Key { key: format!("node.group.{}", super::convert::name_of(&group.provider)?) };
    Ok(FlowGroup {
        id: GroupId(id.to_owned()),
        provider: group.provider,
        label: named.map_or(unnamed, |named| named.label.clone()),
        region: named.and_then(|named| named.region.clone()).filter(|region| !region.is_empty()),
    })
}

pub(super) fn map_of(memory: &Memory, moment: &Moment) -> Result<FlowMap, StoreError> {
    let places = places_of(memory, Some(moment))?;
    let shown = |kind: NodeKind| places.iter().filter(move |place| place.kind == kind && place.is_on_map());
    let mut edges = Vec::new();
    for road in &roads()?.roads {
        for from in shown(road.from) {
            for to in shown(road.to).filter(|to| from.can_meet(to)) {
                edges.extend(edge_of(&places, road, from, to)?);
            }
        }
    }
    let groups = in_order(memory).into_iter().map(|(id, group)| group_of(id, group)).collect::<Result<_, _>>()?;
    Ok(FlowMap { groups, nodes: places.iter().map(Place::node).collect::<Result<_, _>>()?, edges })
}
