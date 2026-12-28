//! How well it is being watched: the last check, how many items are read, and the days left to learn what is usual.
//! The model is scripts/stage1/lib/monitor.ts.

use super::Home;
use crate::contracts::common::{Capability, ItemId, Reading};
use crate::contracts::ingest::{NodeKind, Provider};
use crate::contracts::rules::{TargetKind, ValueDef};
use crate::contracts::screen::{CoverageCounts, MonitorStatus, ProviderCheck};
use crate::store::{CoverageNow, StoreError, iso};

/// With so many days of values at the same time of day the usual is known. The same number as in the store.
const LEARNING_DAYS: usize = 7;

impl Home<'_> {
    fn counts(&self) -> CoverageCounts {
        let count = |test: fn(&CoverageNow) -> bool| u32::try_from(self.world.coverage.iter().filter(|row| test(row)).count()).unwrap_or(u32::MAX);
        CoverageCounts {
            on: count(|row| row.capability == Capability::On && row.reading == Some(Reading::Ok)),
            unavailable: count(|row| row.capability == Capability::On && row.reading != Some(Reading::Ok)),
            needs_setup: count(|row| row.capability == Capability::NeedsSetup),
            unsupported: count(|row| row.capability == Capability::Unsupported),
            not_applicable: count(|row| row.capability == Capability::NotApplicable),
        }
    }

    /// The metric that is learned the latest decides. None if all are learned, or if no rule compares with the usual.
    fn learning_days_left(&self) -> Result<Option<u32>, StoreError> {
        let mut least = LEARNING_DAYS;
        for rule in self.input.rules {
            for value in rule.values.values() {
                let ValueDef::Usual { usual, .. } = value else { continue };
                let Some(ValueDef::Metric { metric, .. }) = rule.values.get(usual) else { continue };
                // Response times exist only while requests come. The days are counted by the requests, or a quiet place would learn forever.
                let metric = if metric == "http.latency_ms" { "http.requests" } else { metric };
                for target in rule.scope.kinds.iter().flat_map(|kind| self.world.targets_of(*kind)) {
                    least = least.min(self.world.view.days_seen(self.world.service, metric, target, self.world.now)?);
                }
            }
        }
        Ok(u32::try_from(LEARNING_DAYS - least).ok().filter(|left| *left > 0))
    }

    /// When each provider last answered, by the item it answered the longest ago. The app's own look at the site is no answer of a provider.
    fn providers(&self) -> Result<Vec<ProviderCheck>, StoreError> {
        let is_answer = |kind: &TargetKind| *kind != TargetKind::Node(NodeKind::VercelSite);
        let items: Vec<ItemId> = self.registry.items.iter().filter(|item| item.main_for.iter().any(is_answer)).map(|item| item.id).collect();
        let map = &self.world.map;
        let provider_of = |target: &str| {
            let group = map.nodes.iter().find(|node| node.id.0 == target).and_then(|node| node.group_id.as_ref()).map_or(target, |group| group.0.as_str());
            map.groups.iter().find(|one| one.id.0 == group).map(|one| one.provider)
        };
        let mut providers: Vec<Provider> = Vec::new();
        for group in &map.groups {
            if !providers.contains(&group.provider) {
                providers.push(group.provider);
            }
        }
        let check = |provider: Provider| {
            let its = |row: &&CoverageNow| row.capability == Capability::On && items.contains(&row.item_id) && provider_of(&row.target.0) == Some(provider);
            let successes: Option<Vec<i64>> = self.world.coverage.iter().filter(its).map(|row| row.success_ms).collect();
            let oldest = successes.and_then(|all| all.into_iter().min());
            Ok(ProviderCheck { provider, last_checked_at: oldest.map(iso).transpose()? })
        };
        providers.into_iter().map(check).collect()
    }

    pub fn monitor_of(&self) -> Result<MonitorStatus, StoreError> {
        let main: Vec<ItemId> = self.registry.items.iter().filter(|item| !item.main_for.is_empty()).map(|item| item.id).collect();
        let checked = self.world.view.last_checked_at(self.world.service, &main)?;
        Ok(MonitorStatus {
            last_checked_at: checked.map(iso).transpose()?,
            off_gap: None,
            clock_skew_sec: None,
            broken_channels: Vec::new(),
            learning_days_left: self.learning_days_left()?,
            counts: self.counts(),
            providers: self.providers()?,
        })
    }
}
