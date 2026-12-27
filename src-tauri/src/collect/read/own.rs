//! The requests the app itself makes. Each look at the health of a project shows up in the counts
//! of the usage as if somebody had used it. The question to the log leaves these requests out by itself.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::items::{Cells, MINUTE_MS};
use crate::contracts::ingest::NodeKind;
use crate::contracts::registry::{OwnCheckEntry, RoadRegistry};

const ROADS: &str = include_str!("../../../../docs/stage1/registry/roads.json");
const HEALTH: &str = "supabase.health";
/// Where a check may stand in the counts, the nearest first. The clocks of this PC and of the provider may be this far apart.
const SLACKS: [i64; 5] = [0, MINUTE_MS, -MINUTE_MS, 2 * MINUTE_MS, -2 * MINUTE_MS];
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
/// A little longer than the longest look back into the logs
const KEPT_MS: i64 = 26 * HOUR_MS;
const KEPT_DAYS: i64 = 9;

/// All checks of the last day one by one, and how many there were on the days before
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OwnChecks {
    recent: Vec<i64>,
    /// By the start of the day in UTC milliseconds
    days: BTreeMap<i64, u32>,
}

/// The provider writes its own time. Near the edge of a cell the request may be in the next one or the one before.
fn near(at_ms: i64, left: &[f64], cells: Cells) -> Option<usize> {
    SLACKS.iter().filter_map(|slack| cells.index_of(at_ms + slack)).find(|cell| left[*cell] >= 1.0)
}

impl OwnChecks {
    #[must_use]
    pub fn with(&self, at_ms: i64) -> Self {
        let recent = self.recent.iter().copied().filter(|at| *at > at_ms - KEPT_MS).chain([at_ms]).collect();
        let today = day_of(at_ms);
        let mut days: BTreeMap<_, _> = self.days.iter().map(|(day, count)| (*day, *count)).filter(|(day, _)| *day > today - KEPT_DAYS * DAY_MS).collect();
        *days.entry(today).or_default() += 1;
        Self { recent, days }
    }

    /// How many requests of each cell were the app's own. Never more than there were.
    pub fn among(&self, counted_in: &str, place: NodeKind, counts: &[f64], cells: Cells) -> Vec<f64> {
        let mut left = counts.to_vec();
        let mut own = cells.zeros();
        for at in self.recent.iter().flat_map(|at| (0..each(counted_in, place)).map(move |_| *at)) {
            if let Some(cell) = near(at, &left, cells) {
                left[cell] -= 1.0;
                own[cell] += 1.0;
            }
        }
        own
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
