//! The plain counts of requests: they name no stretch of time, so what they are about has to be worked out.

use super::read::Cells;
use super::spans;
use crate::contracts::ingest::IngestItem;
use crate::store::millis;

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
pub const RECENT_COUNTS: &str = "supabase.usage_recent";
const DAILY_COUNTS: &str = "supabase.usage_daily";
/// The newest cells of a count still grow. So much of the end is not taken for final.
const UNSETTLED_MS: i64 = 2 * MINUTE_MS;

/// The cells a count that names no stretch of time is about: `1hr` is the last hour, `7day` the last seven days. An answer can
/// take long, so what it knows goes from when it came to when it was asked for.
pub fn counted_cells(id: &str, (given_ms, now_ms): (i64, i64)) -> Option<Cells> {
    match id {
        // It writes about the same as the log, whose past is read in longer cells.
        RECENT_COUNTS => Some(Cells::between(spans::seam_after(now_ms - HOUR_MS), given_ms - UNSETTLED_MS, 60)),
        // The first of the seven may have begun before the answer does, and today is not over.
        DAILY_COUNTS => Some(Cells::between(now_ms - 7 * DAY_MS, given_ms, 86_400)),
        _ => None,
    }
}

pub fn first_cell(items: &[IngestItem]) -> Option<i64> {
    items.iter().filter_map(|item| if let IngestItem::Metric(series) = item { millis(&series.start) } else { None }).min()
}
