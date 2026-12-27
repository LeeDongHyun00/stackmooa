//! What can be said about each item after what its collectors came back with

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::timing::longest_pause;
use crate::connect::place_of;
use crate::contracts::collectors::{Collector, Phase};
use crate::contracts::common::{Capability, ItemId, Reading, StatusReason, TargetId};
use crate::contracts::ingest::{CoverageTag, CoverageUpdate, IngestItem};
use crate::store::{StoreError, iso};

const MINUTE_MS: i64 = 60_000;
/// One missed answer says little. Two in a row are no accident.
const ENOUGH_FAILURES: u32 = 2;
/// A reading is good for the longer of this and three pauses.
const SHORTEST_READING_MS: i64 = 10 * MINUTE_MS;
/// They add to an item another collector carries: counts without failures, and a hint nobody misses.
/// Which domains there are doesn't say whether one of them opens. That takes a look from outside.
const ONLY_HELP: [(&str, ItemId); 4] =
    [("supabase.usage_recent", ItemId::Sb4), ("supabase.logs.repeats", ItemId::Sb4), ("vercel.domains", ItemId::In1), ("vercel.domains", ItemId::In3)];

/// How the last looks of one collector went
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Looks {
    pub attempt_ms: Option<i64>,
    pub success_ms: Option<i64>,
    pub failures: u32,
    /// Why the last one failed
    pub reason: Option<StatusReason>,
    /// The permissions that are missing, if that is why
    pub missing: Vec<String>,
}

impl Looks {
    #[must_use]
    pub fn went_well(at_ms: i64) -> Self {
        Self { attempt_ms: Some(at_ms), success_ms: Some(at_ms), ..Self::default() }
    }

    #[must_use]
    pub fn failed(&self, at_ms: i64, reason: StatusReason, missing: Vec<String>) -> Self {
        Self { attempt_ms: Some(at_ms), success_ms: self.success_ms, failures: self.failures.saturating_add(1), reason: Some(reason), missing }
    }

    /// Why nothing can be said now. None if the last reading still counts.
    fn trouble(&self) -> Option<StatusReason> {
        let Some(reason) = self.reason else { return self.success_ms.is_none().then_some(StatusReason::NotCheckedYet) };
        let is_plain = matches!(reason, StatusReason::MissingPermission | StatusReason::TokenInvalid | StatusReason::TokenExpired);
        let is_sure = is_plain || self.failures >= ENOUGH_FAILURES || self.success_ms.is_none();
        is_sure.then_some(reason)
    }
}

/// One collector of a project and how it went
pub type Read<'a> = (&'static Collector, &'a Looks);

/// The items `collector` has a part in, seen together with all others that bring something for them. An item is only as good as
/// its worst part: half of an item is not the item.
pub fn after(changed: &Collector, all: &[Read<'_>], absent: &BTreeMap<ItemId, StatusReason>, alias: &str, now_ms: i64) -> Result<Vec<IngestItem>, StoreError> {
    let mut items = Vec::new();
    for item in &changed.items {
        let Some((_, place)) = place_of(*item) else { continue };
        let parts: Vec<Read<'_>> = all.iter().copied().filter(|(collector, looks)| has_part(collector, looks, *item)).collect();
        if parts.is_empty() {
            continue;
        }
        let update = update_of(*item, &parts, absent.get(item).copied(), now_ms)?;
        items.push(IngestItem::Coverage(CoverageUpdate { target: TargetId(format!("{place}@{alias}")), ..update }));
    }
    Ok(items)
}

fn has_part(collector: &Collector, looks: &Looks, item: ItemId) -> bool {
    // What is only read when there is a reason has nothing to say before.
    let is_asked = collector.schedule.phase != Phase::Demand || looks.attempt_ms.is_some();
    is_asked && collector.items.contains(&item) && !ONLY_HELP.contains(&(collector.id.as_str(), item))
}

fn update_of(item: ItemId, parts: &[Read<'_>], absent: Option<StatusReason>, now_ms: i64) -> Result<CoverageUpdate, StoreError> {
    let time = |ms: Option<i64>| ms.map(iso).transpose();
    let base = CoverageUpdate {
        tag: CoverageTag,
        item_id: item,
        target: TargetId(String::new()),
        capability: Capability::On,
        reading: None,
        reason: None,
        missing_permissions: None,
        last_success_at: time(parts.iter().map(|(_, looks)| looks.success_ms).min().flatten())?,
        last_attempt_at: time(parts.iter().filter_map(|(_, looks)| looks.attempt_ms).max().or(Some(now_ms)))?,
        stale_after: None,
    };
    if let Some(reason) = absent {
        return Ok(CoverageUpdate { capability: Capability::NotApplicable, reason: Some(reason), ..base });
    }
    let troubles: Vec<StatusReason> = parts.iter().filter_map(|(_, looks)| looks.trouble()).collect();
    let Some(worst) = troubles.iter().copied().max_by_key(|reason| weight(*reason)) else {
        let end = parts.iter().filter_map(|(collector, looks)| good_until(collector, looks)).min();
        let is_over = end.is_none_or(|end| end <= now_ms);
        let (reading, reason) = if is_over { (Reading::Unavailable, Some(StatusReason::NotCheckedYet)) } else { (Reading::Ok, None) };
        return Ok(CoverageUpdate { reading: Some(reading), reason, stale_after: time(end)?, ..base });
    };
    if worst == StatusReason::MissingPermission {
        let mut names: Vec<String> = parts.iter().flat_map(|(_, looks)| looks.missing.clone()).collect();
        names.sort();
        names.dedup();
        return Ok(CoverageUpdate { capability: Capability::NeedsSetup, reason: Some(worst), missing_permissions: Some(names), ..base });
    }
    Ok(CoverageUpdate { reading: Some(Reading::Unavailable), reason: Some(worst), ..base })
}

/// What a person can do something about wins, and what was tried wins over what was not.
fn weight(reason: StatusReason) -> u8 {
    match reason {
        StatusReason::TokenInvalid | StatusReason::TokenExpired => 3,
        StatusReason::MissingPermission => 2,
        StatusReason::NotCheckedYet => 0,
        _ => 1,
    }
}

/// Whether what was read still counts. It doesn't after a failure that is sure, with another key, or once it has grown old.
pub fn is_good(collector: &Collector, looks: &Looks, now_ms: i64) -> bool {
    looks.trouble().is_none() && good_until(collector, looks).is_none_or(|end| end > now_ms)
}

/// None for what is read only once: it doesn't grow old.
fn good_until(collector: &Collector, looks: &Looks) -> Option<i64> {
    Some(looks.success_ms? + (3 * longest_pause(&collector.schedule)?).max(SHORTEST_READING_MS))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::collectors;
    use crate::store::millis;

    const NOW: i64 = 1_796_083_200_000;

    /// SB-5 is carried by two collectors, SB-4 by one with two helpers.
    fn seen(item: ItemId, looks: &[(&str, Looks)]) -> CoverageUpdate {
        with(item, looks, &BTreeMap::new())
    }

    fn with(item: ItemId, looks: &[(&str, Looks)], absent: &BTreeMap<ItemId, StatusReason>) -> CoverageUpdate {
        let never = Looks::default();
        let look = |id: &str| looks.iter().find(|(name, _)| *name == id).map_or(&never, |(_, looks)| looks);
        let all: Vec<Read<'_>> = collectors().iter().filter(|one| one.id.starts_with("supabase.")).map(|one| (one, look(&one.id))).collect();
        let changed = all.iter().find(|(one, _)| one.items.contains(&item)).unwrap().0;
        let updates = after(changed, &all, absent, "r2", NOW).unwrap().into_iter();
        let mut updates = updates.filter_map(|one| if let IngestItem::Coverage(one) = one { Some(one) } else { None });
        updates.find(|one| one.item_id == item).unwrap()
    }

    fn state(update: &CoverageUpdate) -> (Capability, Option<Reading>, Option<StatusReason>) {
        (update.capability, update.reading, update.reason)
    }

    const NOT_YET: (Capability, Option<Reading>, Option<StatusReason>) = (Capability::On, Some(Reading::Unavailable), Some(StatusReason::NotCheckedYet));
    const READ: (Capability, Option<Reading>, Option<StatusReason>) = (Capability::On, Some(Reading::Ok), None);

    #[test]
    fn an_item_is_read_once_all_its_parts_are() {
        let well = Looks::went_well(NOW);
        let half = seen(ItemId::Sb5, &[("supabase.logs.edge", well.clone())]);
        assert_eq!((state(&half), half.last_success_at), (NOT_YET, None));
        let whole = seen(ItemId::Sb5, &[("supabase.logs.edge", well.clone()), ("supabase.logs.auth", Looks::went_well(NOW - MINUTE_MS))]);
        assert_eq!((state(&whole), whole.target.0.as_str()), (READ, "auth@r2"));
        assert_eq!(whole.stale_after.as_ref().and_then(millis), Some(NOW + 14 * MINUTE_MS), "as old as its oldest part");
        assert_eq!(state(&seen(ItemId::Sb4, &[("supabase.usage_recent", well)])), NOT_YET, "counts alone don't show a failure");
    }

    #[test]
    fn one_missed_answer_is_nothing_yet() {
        let once = Looks::went_well(NOW - MINUTE_MS).failed(NOW, StatusReason::Timeout, vec![]);
        assert_eq!(state(&seen(ItemId::Db5, &[("supabase.logs.db_errors", once.clone())])), READ);
        let twice = once.failed(NOW, StatusReason::Timeout, vec![]);
        assert_eq!(state(&seen(ItemId::Db5, &[("supabase.logs.db_errors", twice)])).2, Some(StatusReason::Timeout));
        let first = Looks::default().failed(NOW, StatusReason::Timeout, vec![]);
        assert_eq!(state(&seen(ItemId::Db5, &[("supabase.logs.db_errors", first)])).2, Some(StatusReason::Timeout));
        let old = Looks::went_well(NOW - 60 * MINUTE_MS).failed(NOW, StatusReason::Timeout, vec![]);
        assert_eq!(state(&seen(ItemId::Db5, &[("supabase.logs.db_errors", old)])), NOT_YET, "an old reading is no reading");
    }

    #[test]
    fn a_missing_permission_is_named_at_once() {
        let missing = Looks::went_well(NOW).failed(NOW, StatusReason::MissingPermission, vec!["Logs".to_owned()]);
        let update = seen(ItemId::Sb5, &[("supabase.logs.edge", missing.clone()), ("supabase.logs.auth", missing)]);
        assert_eq!(state(&update), (Capability::NeedsSetup, None, Some(StatusReason::MissingPermission)));
        assert_eq!(update.missing_permissions, Some(vec!["Logs".to_owned()]));
    }

    #[test]
    fn what_is_not_there_is_not_a_failure() {
        let absent = BTreeMap::from([(ItemId::Sb6, StatusReason::NoEdgeFunctions)]);
        assert_eq!(state(&with(ItemId::Sb6, &[], &absent)), (Capability::NotApplicable, None, Some(StatusReason::NoEdgeFunctions)));
    }

    #[test]
    fn what_is_read_only_on_demand_counts_once_it_was_asked() {
        let well = Looks::went_well(NOW);
        let usual = [("supabase.functions", well.clone()), ("supabase.function_stats", well)];
        assert_eq!(state(&seen(ItemId::Sb6, &usual)), READ);
        let failed = Looks::default().failed(NOW, StatusReason::Timeout, vec![]);
        let asked = [usual[0].clone(), usual[1].clone(), ("supabase.logs.functions", failed)];
        assert_eq!(state(&seen(ItemId::Sb6, &asked)).2, Some(StatusReason::Timeout));
    }
}
