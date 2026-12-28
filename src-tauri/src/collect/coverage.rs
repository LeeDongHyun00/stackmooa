//! What can be said about each item after what its collectors came back with

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::timing::longest_pause;
use crate::connect::{place_of, read_by};
use crate::contracts::collectors::Collector;
use crate::contracts::common::{Capability, ItemId, Reading, StatusReason, TargetId};
use crate::contracts::ingest::{CoverageTag, CoverageUpdate, IngestItem};
use crate::store::{StoreError, iso};

const MINUTE_MS: i64 = 60_000;
/// One missed answer says little. Two in a row are no accident.
const ENOUGH_FAILURES: u32 = 2;
/// A reading is good for the longer of this and three pauses.
const SHORTEST_READING_MS: i64 = 10 * MINUTE_MS;
/// The live log. It is a piece of its own, and until it exists waiting for it leads nowhere.
const NOT_BUILT: &str = "vercel.runtime_logs";
/// What `probe` finds out from outside. It says itself how its looks went, and only the first row, before any look, comes from here.
const FROM_OUTSIDE: [ItemId; 4] = [ItemId::In1, ItemId::In2, ItemId::In3, ItemId::Se5];
const SITE_PROJECT: &str = "vercel.project";

/// How the last looks of one collector went
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Looks {
    pub attempt_ms: Option<i64>,
    pub success_ms: Option<i64>,
    /// When an earlier key read it last. It proves nothing about this key, but what was read once and can't be read now was lost.
    pub earlier_ms: Option<i64>,
    /// An earlier key tried it, and this one has not yet.
    pub is_swapped: bool,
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
        Self {
            attempt_ms: Some(at_ms),
            success_ms: self.success_ms,
            earlier_ms: self.earlier_ms,
            failures: self.failures.saturating_add(1),
            reason: Some(reason),
            missing,
            is_swapped: false,
        }
    }

    /// The same collector with another key
    #[must_use]
    pub fn with_new_key(&self) -> Self {
        Self { earlier_ms: self.last_read_ms(), is_swapped: self.is_swapped || self.attempt_ms.is_some(), ..Self::default() }
    }

    fn last_read_ms(&self) -> Option<i64> {
        self.success_ms.or(self.earlier_ms)
    }

    /// Why nothing can be said now. None if the last reading still counts.
    pub fn trouble(&self) -> Option<StatusReason> {
        let Some(reason) = self.reason else { return self.success_ms.is_none().then_some(StatusReason::NotCheckedYet) };
        let is_plain = matches!(reason, StatusReason::NotConnected | StatusReason::MissingPermission | StatusReason::TokenInvalid | StatusReason::TokenExpired);
        let is_sure = is_plain || self.failures >= ENOUGH_FAILURES || self.success_ms.is_none();
        is_sure.then_some(reason)
    }
}

/// What only the person can do something about comes first, or they may never hear of it. What was tried says more than what was not.
fn weight_of(reason: StatusReason) -> u8 {
    match reason {
        StatusReason::TokenInvalid | StatusReason::TokenExpired => 3,
        StatusReason::MissingPermission => 2,
        StatusReason::NotCheckedYet => 0,
        _ => 1,
    }
}

/// One collector of a project and how it went
pub type Read<'a> = (&'static Collector, &'a Looks);

/// The items `changed` has a part in. Which collectors decide about an item is written in `readBy` of the registry, and an item is only
/// as good as its worst part: half of an item is not the item. If one of the others fails, only its own values become unknown.
/// The model is `readingOf` in scripts/stage1/lib/reading.ts.
pub fn after(changed: &Collector, all: &[Read<'_>], absent: &BTreeMap<ItemId, StatusReason>, alias: &str, now_ms: i64) -> Result<Vec<IngestItem>, StoreError> {
    let mut items = Vec::new();
    for item in &changed.items {
        let Some((_, place)) = place_of(*item) else { continue };
        let parts: Vec<Read<'_>> = read_by(*item).iter().filter_map(|id| all.iter().copied().find(|(collector, _)| collector.id == *id)).collect();
        if parts.is_empty() {
            continue;
        }
        // Until the new key has tried all of it, what stood there before a swap stays. "Not checked yet" would end a problem as solved.
        let Some(update) = update_of(*item, &parts, absent.get(item).copied(), now_ms)? else { continue };
        items.push(IngestItem::Coverage(CoverageUpdate { target: TargetId(format!("{place}@{alias}")), ..update }));
    }
    Ok(items)
}

/// The items of a project that the records say nothing about yet. Another project may have been read, and that must not count for this one.
pub fn unlisted(
    all: &[Read<'_>],
    absent: &BTreeMap<ItemId, StatusReason>,
    listed: &BTreeSet<(ItemId, String)>,
    alias: &str,
    now_ms: i64,
) -> Result<Vec<IngestItem>, StoreError> {
    let mut items = BTreeMap::new();
    for (collector, _) in all {
        let from_outside = if collector.id == SITE_PROJECT { nobody_looked(alias, now_ms)? } else { Vec::new() };
        for item in after(collector, all, absent, alias, now_ms)?.into_iter().chain(from_outside) {
            let IngestItem::Coverage(update) = &item else { continue };
            let key = (update.item_id, update.target.0.clone());
            if !listed.contains(&key) {
                items.insert(key, item);
            }
        }
    }
    Ok(items.into_values().collect())
}

fn nobody_looked(alias: &str, now_ms: i64) -> Result<Vec<IngestItem>, StoreError> {
    let mut items = Vec::new();
    for item in FROM_OUTSIDE {
        let Some((_, place)) = place_of(item) else { continue };
        let Some(update) = update_of(item, &[], None, now_ms)? else { continue };
        items.push(IngestItem::Coverage(CoverageUpdate { target: TargetId(format!("{place}@{alias}")), ..update }));
    }
    Ok(items)
}

fn not_built(item_id: ItemId, target: TargetId) -> CoverageUpdate {
    CoverageUpdate {
        tag: CoverageTag,
        item_id,
        target,
        capability: Capability::Unsupported,
        reading: None,
        reason: Some(StatusReason::NotBuilt),
        missing_permissions: None,
        last_success_at: None,
        last_attempt_at: None,
        stale_after: None,
    }
}

fn update_of(item: ItemId, parts: &[Read<'_>], absent: Option<StatusReason>, now_ms: i64) -> Result<Option<CoverageUpdate>, StoreError> {
    let time = |ms: Option<i64>| ms.map(iso).transpose();
    let base = CoverageUpdate {
        tag: CoverageTag,
        item_id: item,
        target: TargetId(String::new()),
        capability: Capability::On,
        reading: None,
        reason: None,
        missing_permissions: None,
        last_success_at: time(parts.iter().map(|(_, looks)| looks.last_read_ms()).min().flatten())?,
        // Never without a time: the records count from it how long something has been unread.
        last_attempt_at: time(parts.iter().filter_map(|(_, looks)| looks.attempt_ms).max().or(Some(now_ms)))?,
        stale_after: None,
    };
    if let Some(reason) = absent {
        return Ok(Some(CoverageUpdate { capability: Capability::NotApplicable, reason: Some(reason), ..base }));
    }
    let Some(first) = parts.iter().filter_map(|(_, looks)| looks.trouble()).min_by_key(|reason| Reverse(weight_of(*reason))) else {
        let end = parts.iter().filter_map(|(collector, looks)| good_until(collector, looks)).min();
        let is_over = end.is_none_or(|end| end <= now_ms);
        let (reading, reason) = if is_over { (Reading::Unavailable, Some(StatusReason::NotCheckedYet)) } else { (Reading::Ok, None) };
        return Ok(Some(CoverageUpdate { reading: Some(reading), reason, stale_after: time(end)?, ..base }));
    };
    if first == StatusReason::NotCheckedYet && parts.iter().any(|(collector, _)| collector.id == NOT_BUILT) {
        return Ok(Some(not_built(item, base.target)));
    }
    if parts.iter().any(|(_, looks)| looks.is_swapped) {
        return Ok(None);
    }
    if first == StatusReason::MissingPermission {
        // What was read before is being watched and was lost, also if a new key lacks it. Only what was never read waits to be set up.
        let is_lost = parts.iter().any(|(_, looks)| looks.trouble() == Some(first) && looks.last_read_ms().is_some());
        let (capability, reading) = if is_lost { (Capability::On, Some(Reading::Unavailable)) } else { (Capability::NeedsSetup, None) };
        let mut names: Vec<String> = parts.iter().flat_map(|(_, looks)| looks.missing.clone()).collect();
        names.sort();
        names.dedup();
        return Ok(Some(CoverageUpdate { capability, reading, reason: Some(first), missing_permissions: Some(names), ..base }));
    }
    Ok(Some(CoverageUpdate { reading: Some(Reading::Unavailable), reason: Some(first), ..base }))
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

    /// SB-1 is decided by two collectors, SB-4 by one, and two more help it.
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
        let half = seen(ItemId::Sb1, &[("supabase.health", well.clone())]);
        assert_eq!((state(&half), half.last_success_at), (NOT_YET, None));
        let whole = seen(ItemId::Sb1, &[("supabase.project", well.clone()), ("supabase.health", Looks::went_well(NOW - MINUTE_MS))]);
        assert_eq!((state(&whole), whole.target.0.as_str()), (READ, "supabase@r2"));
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
        let (never, lost) = ((Capability::NeedsSetup, None), (Capability::On, Some(Reading::Unavailable)));
        for (before, (capability, reading)) in [(Looks::default(), never), (Looks::went_well(NOW), lost)] {
            let missing = before.failed(NOW, StatusReason::MissingPermission, vec!["Logs".to_owned()]);
            let update = seen(ItemId::Sb5, &[("supabase.logs.edge", missing.clone()), ("supabase.logs.auth", missing)]);
            assert_eq!(state(&update), (capability, reading, Some(StatusReason::MissingPermission)));
            assert_eq!(update.missing_permissions, Some(vec!["Logs".to_owned()]));
        }
    }

    #[test]
    fn what_only_the_person_can_do_something_about_is_told_first() {
        use StatusReason::{MissingPermission, NotCheckedYet, ProviderError, Timeout, TokenExpired, TokenInvalid};
        let failed = |reason| if reason == NotCheckedYet { Looks::default() } else { Looks::default().failed(NOW, reason, vec![]) };
        let told = |first, second| seen(ItemId::Sb1, &[("supabase.project", failed(first)), ("supabase.health", failed(second))]).reason;
        for (heavy, light) in [(TokenInvalid, MissingPermission), (TokenExpired, MissingPermission), (MissingPermission, Timeout), (Timeout, NotCheckedYet)] {
            assert_eq!([told(heavy, light), told(light, heavy)], [Some(heavy); 2], "{heavy:?} {light:?}");
        }
        assert_eq!(
            [told(Timeout, ProviderError), told(ProviderError, Timeout)],
            [Some(Timeout), Some(ProviderError)],
            "the first of those that weigh the same"
        );
    }

    #[test]
    fn a_new_key_changes_nothing_until_it_has_tried_every_part() {
        let after = |parts: &[(&str, Looks)]| {
            let all: Vec<Read<'_>> = parts.iter().map(|(id, looks)| (crate::connect::collector(id).unwrap(), looks)).collect();
            after(all[0].0, &all, &BTreeMap::new(), "r2", NOW).unwrap().len()
        };
        let well = Looks::went_well(NOW);
        let never_read = Looks::default().failed(NOW, StatusReason::MissingPermission, vec![]);
        for before in [&well, &never_read] {
            assert_eq!(after(&[("supabase.project", well.clone()), ("supabase.health", before.with_new_key().with_new_key())]), 0);
        }
        assert_eq!(after(&[("supabase.project", well.clone()), ("supabase.health", Looks::default().with_new_key())]), 1, "nobody ever asks for it");
        assert_eq!(after(&[("supabase.project", well.clone()), ("supabase.health", well)]), 1);
    }

    #[test]
    fn what_is_not_there_is_not_a_failure() {
        let absent = BTreeMap::from([(ItemId::Sb6, StatusReason::NoEdgeFunctions)]);
        assert_eq!(state(&with(ItemId::Sb6, &[], &absent)), (Capability::NotApplicable, None, Some(StatusReason::NoEdgeFunctions)));
    }

    #[test]
    fn who_only_helps_changes_nothing_about_an_item() {
        let (well, old) = (Looks::went_well(NOW), Looks::went_well(NOW - 60 * MINUTE_MS));
        let failed = Looks::default().failed(NOW, StatusReason::Timeout, vec![]);
        for (item, decides, helps) in [
            (ItemId::Sb5, "supabase.logs.edge", "supabase.logs.auth"),
            (ItemId::Sb6, "supabase.logs.edge", "supabase.logs.functions"),
            (ItemId::Sb6, "supabase.logs.edge", "supabase.functions"),
        ] {
            for other in [&failed, &old] {
                let update = seen(item, &[(decides, well.clone()), (helps, other.clone())]);
                assert_eq!((state(&update), update.last_success_at.as_ref().and_then(millis)), (READ, Some(NOW)), "{helps}");
            }
            assert_eq!(state(&seen(item, &[(helps, well.clone())])), NOT_YET, "{helps}");
        }
    }

    #[test]
    fn every_collector_that_decides_exists_and_knows_the_item() {
        for item in crate::connect::known_items() {
            for id in read_by(item).iter().filter(|id| !["probe.", "status."].iter().any(|start| id.starts_with(start))) {
                assert!(collectors().iter().any(|one| one.id == *id && one.items.contains(&item)), "{item:?} {id}");
            }
        }
    }
}
