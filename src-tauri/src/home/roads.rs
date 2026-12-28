//! What the register of roads says about the places that are on the map now. The model is scripts/stage1/lib/map.ts.

use crate::contracts::ingest::{Caller, FlowEdge, FlowNode, NodeKind, Presence};
use crate::contracts::registry::{RoadEntry, RoadRegistry};
use crate::store::{StoreError, roads};

/// The places of the map, asked about their roads.
pub struct Roads<'a> {
    pub register: &'static RoadRegistry,
    pub nodes: &'a [FlowNode],
}

impl<'a> Roads<'a> {
    pub fn of(nodes: &'a [FlowNode]) -> Result<Self, StoreError> {
        Ok(Self { register: roads()?, nodes })
    }

    pub fn node(&self, id: &str) -> Option<&'a FlowNode> {
        self.nodes.iter().find(|node| node.id.0 == id)
    }

    pub fn entry(&self, edge: &FlowEdge) -> Option<&'static RoadEntry> {
        let (from, to) = (self.node(&edge.from.0)?.kind, self.node(&edge.to.0)?.kind);
        self.register.roads.iter().find(|road| road.from == from && road.to == to)
    }

    /// Two projects of the same provider do not share roads.
    fn can_meet(&self, one: &FlowNode, other: &FlowNode) -> bool {
        let provider = |kind: NodeKind| self.register.places.iter().find(|place| place.kind == kind).and_then(|place| place.provider);
        one.group_id.is_none() || other.group_id.is_none() || one.group_id == other.group_id || provider(one.kind) != provider(other.kind)
    }

    /// Where a request without a label may come from: every place with the owner's code that may exist and can reach this one.
    pub fn programs_for(&self, to: &FlowNode) -> Vec<&'a FlowNode> {
        let is_program = |kind: NodeKind| kind != NodeKind::Client && self.register.callers.iter().any(|caller| caller.place == Some(kind));
        self.nodes.iter().filter(|node| is_program(node.kind) && node.presence != Presence::Absent && self.can_meet(node, to)).collect()
    }

    /// The only place such a request can come from. None if there are more, or if it is not known whether that place exists.
    fn only_program(&self, to: &FlowNode) -> Option<&'a FlowNode> {
        match self.programs_for(to)[..] {
            [only] if only.presence == Presence::Present => Some(only),
            _ => None,
        }
    }

    fn labelled_from(&self, kind: NodeKind) -> impl Iterator<Item = Caller> {
        self.register.callers.iter().filter(move |entry| entry.place == Some(kind)).map(|entry| entry.caller)
    }

    /// The callers whose requests travel on the road between these places.
    pub fn callers_from(&self, from: &FlowNode, to: &FlowNode) -> Vec<Caller> {
        let is_only = self.only_program(to).is_some_and(|only| only.id == from.id);
        self.labelled_from(from.kind).chain(is_only.then_some(Caller::Unknown)).collect()
    }

    /// All callers of a place, those of one kind of sender together.
    pub fn caller_groups(&self, to: &FlowNode) -> Vec<Vec<Caller>> {
        let only = self.only_program(to).map(|node| node.kind);
        let mut kinds: Vec<NodeKind> = Vec::new();
        for kind in self.register.callers.iter().filter_map(|entry| entry.place) {
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        let labelled = kinds.into_iter().map(|kind| self.labelled_from(kind).chain((Some(kind) == only).then_some(Caller::Unknown)).collect());
        labelled.chain(only.is_none().then(|| vec![Caller::Unknown])).collect()
    }

    /// Two projects with functions carry the same label. The log does not say which of them asked.
    pub fn has_twin(&self, from: &FlowNode, to: &FlowNode) -> bool {
        self.nodes.iter().any(|node| node.kind == from.kind && node.id != from.id && node.presence != Presence::Absent && self.can_meet(node, to))
    }
}
