//! One service at one moment, as the rules see it: the map, what could be read, and every question about what was measured.

use crate::contracts::common::Capability;
use crate::contracts::ingest::{Presence, Provider};
use crate::contracts::rules::{GroupKind, TargetKind};
use crate::store::{CoverageNow, FlowMap, Snapshot, StoreError};

pub struct World<'a> {
    pub view: &'a Snapshot<'a>,
    pub service: &'a str,
    pub now: i64,
    /// Since when the app has been running without a break. Time in which it was off does not count as "could not be read".
    pub running_since: Option<i64>,
    pub map: FlowMap,
    pub coverage: Vec<CoverageNow>,
}

impl<'a> World<'a> {
    pub fn read(view: &'a Snapshot<'a>, service: &'a str, now: i64, running_since: Option<i64>) -> Result<Self, StoreError> {
        Ok(Self { view, service, now, running_since, map: view.map(service, now)?, coverage: view.coverage(service, now)? })
    }

    /// The places of a kind that are on the map, or may be.
    pub fn targets_of(&self, kind: TargetKind) -> Vec<&str> {
        match kind {
            TargetKind::Group(kind) => {
                let provider = match kind {
                    GroupKind::Vercel => Provider::Vercel,
                    GroupKind::Supabase => Provider::Supabase,
                };
                self.map.groups.iter().filter(|group| group.provider == provider).map(|group| group.id.0.as_str()).collect()
            }
            TargetKind::Node(kind) => {
                let there = self.map.nodes.iter().filter(|node| node.kind == kind && node.presence != Presence::Absent);
                there.map(|node| node.id.0.as_str()).collect()
            }
        }
    }

    pub fn group_of(&self, id: &str) -> Option<&str> {
        self.map.nodes.iter().find(|node| node.id.0 == id)?.group_id.as_ref().map(|group| group.0.as_str())
    }

    /// The same place, or one of them is the project the other belongs to.
    pub fn is_related(&self, one: &str, other: &str) -> bool {
        one == other || self.group_of(one) == Some(other) || self.group_of(other) == Some(one)
    }

    /// The candidates of the same project, or all if there are none: with several projects nobody reads another one's deployments.
    pub fn nearest<'c>(&self, from: &str, candidates: Vec<&'c str>) -> Vec<&'c str> {
        let home = |id: &str| self.group_of(id).unwrap_or(id).to_owned();
        let mine = home(from);
        let near: Vec<&str> = candidates.iter().copied().filter(|one| home(one) == mine).collect();
        if near.is_empty() { candidates } else { near }
    }

    pub fn is_watched(row: &CoverageNow) -> bool {
        row.capability == Capability::On
    }
}
