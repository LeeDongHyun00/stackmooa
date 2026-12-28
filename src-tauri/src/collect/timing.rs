//! When a collector is due. All times are on a clock that never jumps.

use crate::contracts::collectors::{Collector, Phase, Schedule};
use crate::contracts::common::StatusReason;

const SECOND_MS: i64 = 1000;
const MINUTE_MS: i64 = 60 * SECOND_MS;
const HOUR_MS: i64 = 60 * MINUTE_MS;
/// The first screen comes first.
const SECOND_PHASE_MS: i64 = 3 * SECOND_MS;
const FIRST_RETRY_MS: i64 = 30 * SECOND_MS;
/// A permission that is added is noticed after this long at the latest, also by what is read once a day.
const PERMISSION_RETRY_MS: i64 = 10 * MINUTE_MS;
/// The same reason to look sooner can be seen again for a few minutes.
const SOONER_PAUSE_MS: i64 = 5 * MINUTE_MS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Timing {
    /// None until the first time
    last_start_ms: Option<i64>,
    /// Set after a failure, before the first time and when something should be looked at sooner. It wins over the usual pause.
    due_ms: Option<i64>,
}

impl Timing {
    /// `rest_ms`: how long what was read before the app started is still good for
    pub fn start(collector: &Collector, now_ms: i64, rest_ms: i64) -> Self {
        let due = match collector.schedule.phase {
            Phase::First => Some(now_ms),
            Phase::Second => Some(now_ms + SECOND_PHASE_MS),
            Phase::Demand => None,
        };
        Self { last_start_ms: None, due_ms: due.map(|due| due.max(now_ms + rest_ms)) }
    }

    pub fn is_due(&self, schedule: &Schedule, is_visible: bool, now_ms: i64) -> bool {
        let usual = || Some(self.last_start_ms? + pause(schedule, is_visible)?);
        self.due_ms.or_else(usual).is_some_and(|due| now_ms >= due)
    }

    pub fn started(now_ms: i64) -> Self {
        Self { last_start_ms: Some(now_ms), due_ms: None }
    }

    #[must_use]
    pub fn failed(self, schedule: &Schedule, failures: u32, reason: StatusReason, now_ms: i64) -> Self {
        Self { due_ms: Some(now_ms + retry(schedule, failures, reason)), ..self }
    }

    #[must_use]
    pub fn at_once(self, now_ms: i64) -> Self {
        Self { due_ms: Some(now_ms), ..self }
    }

    pub fn has_begun(&self) -> bool {
        self.last_start_ms.is_some()
    }

    pub fn is_older_than(&self, age_ms: i64, now_ms: i64) -> bool {
        self.last_start_ms.is_none_or(|last| now_ms - last >= age_ms)
    }

    /// Something was seen that this collector knows more about.
    #[must_use]
    pub fn sooner(self, now_ms: i64) -> Self {
        let is_fresh = !self.is_older_than(SOONER_PAUSE_MS, now_ms);
        if is_fresh { self } else { self.at_once(now_ms) }
    }
}

fn pause(schedule: &Schedule, is_visible: bool) -> Option<i64> {
    let seconds = if is_visible { schedule.visible_sec } else { schedule.hidden_sec };
    seconds.map(|seconds| i64::from(seconds) * SECOND_MS)
}

/// The longer of the two pauses. None for what is read once.
pub fn longest_pause(schedule: &Schedule) -> Option<i64> {
    pause(schedule, true).max(pause(schedule, false))
}

fn retry(schedule: &Schedule, failures: u32, reason: StatusReason) -> i64 {
    let usual = longest_pause(schedule).unwrap_or(HOUR_MS).min(HOUR_MS);
    match reason {
        // Only a day or a payment changes that.
        StatusReason::QuotaExceeded => HOUR_MS,
        StatusReason::MissingPermission => usual.min(PERMISSION_RETRY_MS),
        _ => (FIRST_RETRY_MS << failures.clamp(1, 8).saturating_sub(1)).min(usual),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::collector;

    fn one(id: &str) -> &'static Collector {
        collector(id).unwrap()
    }

    #[test]
    fn the_first_screen_comes_first_and_what_is_still_good_waits() {
        let due = |id: &str, rest, now| Timing::start(one(id), 0, rest).is_due(&one(id).schedule, true, now);
        assert!(due("supabase.project", 0, 0) && !due("supabase.metrics", 0, 0) && due("supabase.metrics", 0, SECOND_PHASE_MS));
        assert!(!due("supabase.advisors", HOUR_MS, HOUR_MS - 1) && due("supabase.advisors", HOUR_MS, HOUR_MS));
        assert!(!due("supabase.logs.functions", 0, HOUR_MS), "only when somebody asks");
    }

    #[test]
    fn a_hidden_window_asks_less() {
        let schedule = &one("supabase.project").schedule;
        let read = Timing::started(0);
        assert!(read.is_due(schedule, true, MINUTE_MS) && !read.is_due(schedule, false, MINUTE_MS) && read.is_due(schedule, false, 5 * MINUTE_MS));
        assert!(!Timing::started(0).is_due(&one("supabase.projects").schedule, true, 99 * HOUR_MS), "once is enough");
    }

    #[test]
    fn a_failure_is_tried_again_soon_and_then_less_often() {
        let wait = |id: &str, failures, reason| retry(&one(id).schedule, failures, reason);
        let timeout = StatusReason::Timeout;
        assert_eq!([1, 2, 3, 40].map(|failures| wait("supabase.disk", failures, timeout)), [30_000, 60_000, 120_000, HOUR_MS]);
        assert_eq!(wait("supabase.projects", 1, timeout), 30_000);
        assert_eq!(wait("supabase.health", 9, timeout), 5 * MINUTE_MS, "never later than usual");
        assert_eq!(wait("supabase.advisors", 1, StatusReason::MissingPermission), 10 * MINUTE_MS);
        assert_eq!(wait("supabase.logs.edge", 1, StatusReason::QuotaExceeded), HOUR_MS);
    }

    #[test]
    fn a_reason_to_look_sooner_counts_once() {
        let schedule = &one("supabase.readonly").schedule;
        let read = Timing::started(0);
        assert!(!read.sooner(MINUTE_MS).is_due(schedule, true, MINUTE_MS));
        assert!(read.sooner(6 * MINUTE_MS).is_due(schedule, true, 6 * MINUTE_MS));
    }
}
