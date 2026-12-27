//! Which minutes of the log to ask about. A minute counts as read only once its answer is stored.

use serde::{Deserialize, Serialize};

use super::read::Cells;
use crate::contracts::collectors::BackfillDef;

const MINUTE_MS: i64 = 60_000;
const MINUTE_SEC: u32 = 60;
/// Entries can arrive late, so a minute is asked about once it is this old, and again for this long.
const SETTLES_MS: i64 = MINUTE_MS;
const AGAIN_MS: i64 = 5 * MINUTE_MS;
/// So many minutes, five callers and five places still fit into one answer of a thousand rows.
const MOST_MINUTES: i64 = 39;
/// What is older than this is asked for in larger cells.
const RECENT_MS: i64 = 30 * MINUTE_MS;
/// A whole number of the cells the past is read in. A test compares them.
const SEAM_MS: i64 = 5 * MINUTE_MS;
/// After a part of the past could not be read
const PAUSE_MS: i64 = 10 * MINUTE_MS;

/// Up to where a log was read, and what is still missing before that
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Reach {
    up_to_ms: Option<i64>,
    /// Oldest first. They don't touch each other.
    missing: Vec<(i64, i64)>,
    /// Smaller than usual after an answer was cut off
    at_most: Option<usize>,
    past_not_before_ms: i64,
}

impl Reach {
    /// The minutes that are due. None if none has ended yet.
    pub fn recent(&self, now_ms: i64) -> Option<Cells> {
        let end = (now_ms - SETTLES_MS).div_euclid(MINUTE_MS) * MINUTE_MS;
        // Where a cell of the past ends. The records take minutes over a longer cell they lie in, and its rest would be lost.
        let newest = down_to(end - RECENT_MS, SEAM_MS);
        let from = self.up_to_ms.filter(|up_to| *up_to >= newest).map_or(newest, |up_to| up_to.min(end) - AGAIN_MS);
        let count = usize::try_from((end - from) / MINUTE_MS).ok()?.min(usize::try_from(MOST_MINUTES).ok()?);
        // The five minutes that are asked about again don't count: a smaller question has to get on too.
        let again = usize::try_from(AGAIN_MS / MINUTE_MS).ok()?;
        let count = self.at_most.map_or(count, |most| count.min(most.max(again + 1)));
        (count > 0).then_some(Cells { from_ms: from, step_sec: MINUTE_SEC, count })
    }

    /// The newest part of the past that is still missing
    /// The few minutes before the first whole cell of a part are asked for one by one, at last.
    pub fn past(&self, now_ms: i64, plan: &BackfillDef) -> Option<Cells> {
        let step_ms = i64::from(plan.step_sec) * 1000;
        let (from, to) = *self.missing.last().filter(|_| now_ms >= self.past_not_before_ms)?;
        let chunk_ms = i64::from(plan.chunk_sec.unwrap_or(plan.span_sec)) * 1000;
        let chunk_ms = self.at_most.map_or(chunk_ms, |most| chunk_ms.min(step_ms * i64::try_from(most).unwrap_or(1)));
        let whole_from = up_to(from, step_ms);
        if to <= whole_from {
            return Some(Cells::between(from, to, MINUTE_SEC));
        }
        let cells = Cells::between((to - chunk_ms).max(whole_from), to, plan.step_sec);
        (cells.count > 0).then_some(cells)
    }

    /// The minutes were read. What lies between them and the ones before becomes a part of the past.
    #[must_use]
    pub fn read_recent(&self, cells: Cells, now_ms: i64, plan: Option<&BackfillDef>) -> Self {
        let up_to = self.up_to_ms.map_or(cells.to_ms(), |old| old.max(cells.to_ms()));
        let missing = plan.map(|plan| {
            let step_ms = i64::from(plan.step_sec) * 1000;
            let oldest = down_to(now_ms - i64::from(plan.span_sec) * 1000, step_ms) + step_ms;
            let gap = (self.up_to_ms.unwrap_or(oldest), cells.from_ms);
            let is_gap = self.up_to_ms.is_none_or(|old| old < cells.from_ms);
            let all = self.missing.iter().copied().chain(is_gap.then_some(gap));
            all.map(|(from, to)| (from.max(oldest), to)).filter(|(from, to)| from < to).collect()
        });
        Self { up_to_ms: Some(up_to), missing: missing.unwrap_or_default(), at_most: None, past_not_before_ms: self.past_not_before_ms }
    }

    #[must_use]
    pub fn read_past(&self, cells: Cells) -> Self {
        let left = self.missing.iter().flat_map(|(from, to)| [(*from, (*to).min(cells.from_ms)), ((*from).max(cells.to_ms()), *to)]);
        Self { missing: left.filter(|(from, to)| from < to).collect(), at_most: None, ..self.clone() }
    }

    /// The answer was cut off, so the next question is about half as much. None if there is no smaller one.
    pub fn halved(&self, cells: Cells) -> Option<Self> {
        let again = if cells.step_sec == MINUTE_SEC { usize::try_from(AGAIN_MS / MINUTE_MS).unwrap_or(0) + 1 } else { 1 };
        (cells.count > again).then(|| Self { at_most: Some((cells.count / 2).max(again)), ..self.clone() })
    }

    #[must_use]
    pub fn past_later(&self, now_ms: i64) -> Self {
        Self { past_not_before_ms: now_ms + PAUSE_MS, ..self.clone() }
    }

    /// The whole look back was read without a gap.
    pub fn is_whole(&self) -> bool {
        self.up_to_ms.is_some() && self.missing.is_empty()
    }
}

/// The next moment at which cells of the past can end
pub fn seam_after(at_ms: i64) -> i64 {
    down_to(at_ms, SEAM_MS) + SEAM_MS
}

fn down_to(at_ms: i64, step_ms: i64) -> i64 {
    at_ms.div_euclid(step_ms) * step_ms
}

fn up_to(at_ms: i64, step_ms: i64) -> i64 {
    -down_to(-at_ms, step_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::collectors::CollectorRequest;

    /// A full five minutes
    const NOW: i64 = 1_796_083_200_000;
    const HOUR: i64 = 60 * MINUTE_MS;
    const PLAN: BackfillDef = BackfillDef { span_sec: 86_400, step_sec: 300, chunk_sec: Some(10_800), query: None };

    /// Reads everything that is missing and says which cells were asked for.
    fn all_of_the_past(mut reach: Reach, now: i64) -> (Reach, Vec<Cells>) {
        let mut asked = Vec::new();
        while let Some(cells) = reach.past(now, &PLAN) {
            asked.push(cells);
            reach = reach.read_past(cells);
        }
        (reach, asked)
    }

    fn after_first(now: i64) -> (Reach, Cells) {
        let cells = Reach::default().recent(now).unwrap();
        (Reach::default().read_recent(cells, now, Some(&PLAN)), cells)
    }

    #[test]
    fn the_first_look_takes_the_newest_minutes_and_then_the_day_before() {
        let now = NOW + 2 * MINUTE_MS + 30_000;
        let (reach, first) = after_first(now);
        assert_eq!((first.to_ms(), first.count), (NOW + MINUTE_MS, 31), "the last whole minute has just ended");
        assert!(!reach.is_whole());
        let (reach, asked) = all_of_the_past(reach, now);
        assert!(reach.is_whole());
        assert!(asked[0].to_ms() == first.from_ms && asked.windows(2).all(|two| two[1].to_ms() == two[0].from_ms), "newest first and without a hole");
        assert_eq!(asked.last().unwrap().from_ms, NOW - 24 * HOUR + 5 * MINUTE_MS);
        assert!(asked.iter().all(|cells| cells.step_sec == 300 && cells.count <= 36));
    }

    #[test]
    fn the_last_five_minutes_are_asked_about_again() {
        let (reach, first) = after_first(NOW);
        let next = reach.recent(NOW + MINUTE_MS).unwrap();
        assert_eq!((next.from_ms, next.to_ms()), (first.to_ms() - AGAIN_MS, first.to_ms() + MINUTE_MS));
    }

    #[test]
    fn a_pause_leaves_no_minute_out() {
        let (reach, first) = after_first(NOW);
        let (reach, _) = all_of_the_past(reach, NOW);
        let later = NOW + 3 * HOUR;
        let next = reach.recent(later).unwrap();
        let reach = reach.read_recent(next, later, Some(&PLAN));
        let (reach, asked) = all_of_the_past(reach, later);
        assert_eq!((asked[0].to_ms(), asked.last().unwrap().from_ms), (next.from_ms, first.to_ms()), "neither a hole nor an overlap");
        let single = asked.last().unwrap();
        assert!(single.step_sec == 60 && single.count < 5 && single.to_ms() % SEAM_MS == 0, "the minutes before the first whole cell");
        assert!(reach.is_whole());
        let short = NOW + 25 * MINUTE_MS;
        assert_eq!(after_first(NOW).0.recent(short).unwrap().from_ms, first.to_ms() - AGAIN_MS, "a short one is read in minutes");
    }

    #[test]
    fn what_is_older_than_a_day_is_not_asked_for() {
        let (reach, _) = after_first(NOW);
        let later = NOW + 30 * HOUR;
        let reach = reach.read_recent(reach.recent(later).unwrap(), later, Some(&PLAN));
        let (_, asked) = all_of_the_past(reach, later);
        assert!(asked.iter().all(|cells| cells.from_ms > later - 24 * HOUR));
    }

    #[test]
    fn a_part_of_the_past_ends_where_a_cell_ends() {
        for collector in crate::connect::collectors() {
            let CollectorRequest::Logs { .. } = &collector.request else { continue };
            let Some(plan) = &collector.backfill else { continue };
            let cells = i64::from(plan.chunk_sec.unwrap_or(plan.span_sec) / plan.step_sec);
            assert!(collector.id != "supabase.logs.edge" || cells * 25 < 1000 && MOST_MINUTES * 25 < 1000, "whoever calls whatever place fits into one answer");
            assert_eq!(SEAM_MS % (i64::from(plan.step_sec) * 1000), 0, "{}", collector.id);
        }
    }

    #[test]
    fn a_smaller_question_still_gets_on() {
        let (mut reach, mut cells) = after_first(NOW);
        let mut now = NOW + 25 * MINUTE_MS;
        cells = reach.recent(now).unwrap_or(cells);
        while let Some(half) = reach.halved(cells) {
            reach = half;
            cells = reach.recent(now).unwrap();
        }
        assert_eq!(cells.count, 6);
        let before = reach.clone();
        reach = reach.read_recent(cells, now, Some(&PLAN));
        now += MINUTE_MS;
        assert!(
            reach.recent(now).unwrap().from_ms > before.recent(now).unwrap().from_ms
                && reach.missing.last().map(|one| one.1) == before.missing.last().map(|one| one.1)
        );
    }

    #[test]
    fn a_part_of_the_past_that_failed_waits() {
        let reach = after_first(NOW).0.past_later(NOW);
        assert_eq!(reach.past(NOW + MINUTE_MS, &PLAN), None);
        assert!(reach.past(NOW + PAUSE_MS, &PLAN).is_some());
        assert_eq!(serde_json::from_value::<Reach>(serde_json::to_value(&reach).unwrap()).unwrap(), reach);
    }

    #[test]
    fn a_clock_that_was_set_back_asks_about_no_minute_twice_for_ever() {
        let (reach, _) = after_first(NOW);
        let earlier = reach.recent(NOW - 20 * MINUTE_MS).unwrap();
        assert_eq!(earlier.count, 5);
        assert_eq!(reach.read_recent(earlier, NOW, Some(&PLAN)).up_to_ms, reach.up_to_ms);
    }
}
