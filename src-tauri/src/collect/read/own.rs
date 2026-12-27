//! The requests the app itself makes. Each look at the health of a project shows up in the counts as if somebody had used it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::items::{Cells, MINUTE_MS};
use crate::contracts::ingest::NodeKind;
use crate::contracts::registry::{OwnCheckEntry, RoadRegistry};

const ROADS: &str = include_str!("../../../../docs/stage1/registry/roads.json");
const HEALTH: &str = "supabase.health";
/// Where a check may stand in the log, the nearest first. The clocks of this PC and of the provider may be this far apart.
const SLACKS: [i64; 5] = [0, MINUTE_MS, -MINUTE_MS, 2 * MINUTE_MS, -2 * MINUTE_MS];
/// Lines may come late. What lies in the last cells is not missing yet.
const LATE_CELLS: usize = 2;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
/// A little longer than the longest look back into the logs
const KEPT_MS: i64 = 26 * HOUR_MS;
const KEPT_DAYS: i64 = 9;

/// What the check itself was told
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckAnswer {
    Ok,
    Failed,
    /// The app gave up before an answer came. What the log says about it is not known, so no failure is put down to it.
    None,
}

/// All checks of the last day one by one, and how many there were on the days before
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OwnChecks {
    recent: Vec<(i64, CheckAnswer)>,
    /// By the start of the day in UTC milliseconds
    days: BTreeMap<i64, u32>,
}

/// A request of the app's own that was found in the counts
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Own {
    pub cell: usize,
    pub answer: CheckAnswer,
}

/// The requests without a label in each cell: those that went well and those the server failed at
pub struct Lines {
    pub well: Vec<f64>,
    pub failed: Vec<f64>,
}

/// What a log says about the checks
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InLog {
    Found(Vec<Own>),
    /// No check is old enough to tell. These lines could be some.
    Perhaps(Vec<Own>),
    /// One that got its answer is not there, so they are not written down. Every line belongs to the users.
    Not,
}

impl Lines {
    /// A check only takes a line that fits its answer, so it never hides what went wrong for somebody else.
    fn find(&self, checks: &[&(i64, CheckAnswer)], cells: Cells) -> Vec<Own> {
        let (mut well, mut failed) = (self.well.clone(), self.failed.clone());
        let mut found = Vec::new();
        for (at, answer) in checks {
            let is_failed = *answer == CheckAnswer::Failed;
            // The line of one before the first cell most likely lies there too. Better a check that counts as a user's failure.
            if is_failed && cells.index_of(*at).is_none() {
                continue;
            }
            let left = if is_failed { &mut failed } else { &mut well };
            if let Some(cell) = near(*at, left, cells) {
                left[cell] -= 1.0;
                found.push(Own { cell, answer: *answer });
            }
        }
        found
    }
}

/// The provider writes its own time. Near the edge of a cell the request may be in the next one or the one before.
fn near(at_ms: i64, left: &[f64], cells: Cells) -> Option<usize> {
    SLACKS.iter().filter_map(|slack| cells.index_of(at_ms + slack)).find(|cell| left[*cell] >= 1.0)
}

impl OwnChecks {
    #[must_use]
    pub fn with(&self, at_ms: i64, answer: CheckAnswer) -> Self {
        let recent = self.recent.iter().copied().filter(|(at, _)| *at > at_ms - KEPT_MS).chain([(at_ms, answer)]).collect();
        let today = day_of(at_ms);
        let mut days: BTreeMap<_, _> = self.days.iter().map(|(day, count)| (*day, *count)).filter(|(day, _)| *day > today - KEPT_DAYS * DAY_MS).collect();
        *days.entry(today).or_default() += 1;
        Self { recent, days }
    }

    /// Which requests of which cell were the app's own. Never more than there were.
    pub fn among(&self, counted_in: &str, place: NodeKind, counts: &[f64], cells: Cells) -> Vec<Own> {
        let mut left = counts.to_vec();
        let checks = self.recent.iter().flat_map(|check| (0..each(counted_in, place)).map(move |_| check));
        checks
            .filter_map(|(at, answer)| {
                let cell = near(*at, &left, cells)?;
                left[cell] -= 1.0;
                Some(Own { cell, answer: *answer })
            })
            .collect()
    }

    /// The same for a log that tells how each request went, and of which nobody knows whether it holds the checks at all.
    pub fn in_log(&self, counted_in: &str, place: NodeKind, log: &Lines, cells: Cells) -> InLog {
        let each = each(counted_in, place);
        let is_due = |at: i64| cells.index_of(at).is_some_and(|cell| cell + LATE_CELLS < cells.count);
        let due: Vec<_> =
            self.recent.iter().filter(|(at, answer)| *answer == CheckAnswer::Ok && is_due(*at)).flat_map(|check| (0..each).map(move |_| check)).collect();
        let all: Vec<_> = self.recent.iter().flat_map(|check| (0..each).map(move |_| check)).collect();
        if log.find(&due, cells).len() < due.len() {
            return InLog::Not;
        }
        let found = log.find(&all, cells);
        if due.is_empty() { InLog::Perhaps(found) } else { InLog::Found(found) }
    }

    /// The same for whole days
    pub fn on_days(&self, counted_in: &str, place: NodeKind, counts: &[f64], days: Cells) -> Vec<f64> {
        let each = f64::from(each(counted_in, place));
        let made = |index| f64::from(self.days.get(&days.start(index)).copied().unwrap_or(0));
        counts.iter().enumerate().map(|(index, count)| (made(index) * each).min(*count)).collect()
    }
}

fn day_of(at_ms: i64) -> i64 {
    at_ms.div_euclid(DAY_MS) * DAY_MS
}

/// How many requests one check leaves there
fn each(counted_in: &str, place: NodeKind) -> u32 {
    static OWN: OnceLock<Vec<OwnCheckEntry>> = OnceLock::new();
    let read = || serde_json::from_str::<RoadRegistry>(ROADS).map_err(|error| log::error!("the register of roads can't be read: {error}"));
    let all = OWN.get_or_init(|| read().map(|roads| roads.own_checks).unwrap_or_default());
    all.iter().filter(|one| one.by == HEALTH && one.counted_in == counted_in && one.place == place).map(|one| one.requests).sum()
}
