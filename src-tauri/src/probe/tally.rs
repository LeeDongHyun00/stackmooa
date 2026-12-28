//! What can be said about each item after what its last looks came to

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::contracts::common::{Capability, ItemId, Reading, StatusReason, TargetId};
use crate::contracts::ingest::{CoverageTag, CoverageUpdate, IngestItem};
use crate::store::{StoreError, iso};

/// One missed look says little. Two in a row are no accident.
const ENOUGH_FAILURES: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Tally {
    success_ms: Option<i64>,
    attempt_ms: Option<i64>,
    failures: u32,
    /// Since when nobody has answered, neither the site nor the pages that show whether there is internet
    silent_since_ms: Option<i64>,
    reason: Option<StatusReason>,
}

/// Survives a restart, stored together with what was seen
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tallies(BTreeMap<ItemId, Tally>);

impl Tallies {
    /// Starts anew if an older version wrote it, or nobody did.
    pub fn from_cursor(cursor: &Value) -> Self {
        serde_json::from_value(cursor.clone()).unwrap_or_default()
    }

    pub fn to_cursor(&self) -> Value {
        serde_json::to_value(self).unwrap_or_default()
    }

    /// `read`: whether the look could tell anything about the item. That the site is down is something, too.
    #[must_use]
    pub fn with(mut self, item: ItemId, read: Result<(), StatusReason>, now_ms: i64) -> Self {
        let before = self.0.remove(&item).unwrap_or_default();
        let after = match read {
            Ok(()) => Tally { success_ms: Some(now_ms), attempt_ms: Some(now_ms), failures: 0, silent_since_ms: None, reason: None },
            Err(reason) => {
                let is_silent = [StatusReason::NetworkDown, StatusReason::BlockedOnTheWay].contains(&reason);
                let silent_since_ms = is_silent.then(|| before.silent_since_ms.unwrap_or(now_ms));
                Tally { attempt_ms: Some(now_ms), failures: before.failures.saturating_add(1), silent_since_ms, reason: Some(reason), ..before }
            }
        };
        self.0.insert(item, after);
        self
    }

    /// Nobody will look any more, or not yet. That needs no second try to be sure.
    #[must_use]
    pub fn stopped(self, item: ItemId, reason: StatusReason, now_ms: i64) -> Self {
        (0..ENOUGH_FAILURES).fold(self, |tallies, _| tallies.with(item, Err(reason), now_ms))
    }

    pub fn is_stopped(&self, item: ItemId, reason: StatusReason) -> bool {
        self.0.get(&item).is_some_and(|tally| tally.failures >= ENOUGH_FAILURES && tally.reason == Some(reason))
    }

    pub fn failures(&self, item: ItemId) -> u32 {
        self.0.get(&item).map_or(0, |tally| tally.failures)
    }

    pub fn silent_since_ms(&self, item: ItemId) -> Option<i64> {
        self.0.get(&item)?.silent_since_ms
    }

    /// `good_for_ms`: how long a reading counts without a new one
    pub fn coverage(&self, item: ItemId, target: &TargetId, good_for_ms: i64, now_ms: i64) -> Result<IngestItem, StoreError> {
        let Tally { success_ms, attempt_ms, failures, reason, .. } = self.0.get(&item).cloned().unwrap_or_default();
        let good_until = success_ms.map(|at_ms| at_ms + good_for_ms).filter(|end| *end > now_ms && failures < ENOUGH_FAILURES);
        let (reading, reason) = match good_until {
            Some(_) => (Reading::Ok, None),
            None => (Reading::Unavailable, Some(reason.unwrap_or(StatusReason::NotCheckedYet))),
        };
        let base = update(item, target, Capability::On);
        Ok(IngestItem::Coverage(CoverageUpdate {
            reading: Some(reading),
            reason,
            last_success_at: success_ms.map(iso).transpose()?,
            last_attempt_at: attempt_ms.map(iso).transpose()?,
            stale_after: good_until.map(iso).transpose()?,
            ..base
        }))
    }
}

/// There is no domain that could be looked at.
pub fn no_domain(item: ItemId, target: &TargetId, now_ms: i64) -> Result<IngestItem, StoreError> {
    let last_attempt_at = Some(iso(now_ms)?);
    Ok(IngestItem::Coverage(CoverageUpdate { reason: Some(StatusReason::NoDomain), last_attempt_at, ..update(item, target, Capability::NotApplicable) }))
}

fn update(item: ItemId, target: &TargetId, capability: Capability) -> CoverageUpdate {
    CoverageUpdate {
        tag: CoverageTag,
        item_id: item,
        target: target.clone(),
        capability,
        reading: None,
        reason: None,
        missing_permissions: None,
        last_success_at: None,
        last_attempt_at: None,
        stale_after: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::millis;

    const NOW: i64 = 1_796_083_200_000;
    const MINUTE: i64 = 60_000;

    fn said(tallies: &Tallies, now: i64) -> (Option<Reading>, Option<StatusReason>, Option<i64>, Option<i64>) {
        let IngestItem::Coverage(one) = tallies.coverage(ItemId::In1, &TargetId("site@w".to_owned()), 10 * MINUTE, now).unwrap() else { panic!() };
        (one.reading, one.reason, one.last_success_at.as_ref().and_then(millis), one.stale_after.as_ref().and_then(millis))
    }

    #[test]
    fn one_missed_look_changes_nothing_and_two_do() {
        let blocked = Err(StatusReason::SiteBlocksProbe);
        let well = Tallies::default().with(ItemId::In1, Ok(()), NOW);
        assert_eq!(said(&well, NOW), (Some(Reading::Ok), None, Some(NOW), Some(NOW + 10 * MINUTE)));
        let once = well.with(ItemId::In1, blocked, NOW + MINUTE);
        assert_eq!(said(&once, NOW + MINUTE), (Some(Reading::Ok), None, Some(NOW), Some(NOW + 10 * MINUTE)));
        let twice = Tallies::from_cursor(&once.to_cursor()).with(ItemId::In1, blocked, NOW + 2 * MINUTE);
        assert_eq!(said(&twice, NOW + 2 * MINUTE), (Some(Reading::Unavailable), Some(StatusReason::SiteBlocksProbe), Some(NOW), None));
        assert_eq!(twice.with(ItemId::In1, Ok(()), NOW).failures(ItemId::In1), 0);
    }

    #[test]
    fn nothing_is_read_before_the_first_look_and_after_a_long_break() {
        assert_eq!(said(&Tallies::default(), NOW), (Some(Reading::Unavailable), Some(StatusReason::NotCheckedYet), None, None));
        let first = Tallies::default().with(ItemId::In1, Err(StatusReason::NetworkDown), NOW);
        assert_eq!(said(&first, NOW), (Some(Reading::Unavailable), Some(StatusReason::NetworkDown), None, None));
        let old = Tallies::default().with(ItemId::In1, Ok(()), NOW).with(ItemId::In1, Err(StatusReason::Timeout), NOW + 10 * MINUTE);
        assert_eq!(said(&old, NOW + 10 * MINUTE).1, Some(StatusReason::Timeout));
        assert_eq!(Tallies::from_cursor(&serde_json::json!({ "of": 1 })), Tallies::default());
    }
}
