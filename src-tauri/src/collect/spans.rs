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

/// A stretch that is still missing
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    from_ms: i64,
    to_ms: i64,
    /// The records take minutes over a longer cell they lie in, so next to minutes it goes on in minutes until the next seam.
    in_minutes: bool,
}

impl Part {
    /// What is left of it from this moment on
    fn since(self, from_ms: i64) -> Option<Self> {
        let left = Self { from_ms: self.from_ms.max(from_ms), ..self };
        (left.from_ms < left.to_ms).then_some(left)
    }

    /// What is left of it without the time from `from_ms` to `to_ms`
    fn without(self, (from_ms, to_ms): (i64, i64)) -> impl Iterator<Item = Self> {
        let sides = [Self { to_ms: self.to_ms.min(from_ms), ..self }, Self { from_ms: self.from_ms.max(to_ms), ..self }];
        sides.into_iter().filter(|part| part.from_ms < part.to_ms)
    }
}

/// Up to where a log was read, and what is still missing before that
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Reach {
    up_to_ms: Option<i64>,
    /// What lies before this was too long ago to be asked for when it was missing.
    from_ms: Option<i64>,
    /// The last one is asked for next: the newest, unless it failed.
    missing: Vec<Part>,
    /// Smaller than usual after an answer was cut off
    recent_at_most: Option<usize>,
    past_at_most: Option<usize>,
    past_not_before_ms: i64,
}

impl Reach {
    /// The minutes that are due. None if none has ended yet.
    pub fn recent(&self, now_ms: i64) -> Option<Cells> {
        let end = down_to(now_ms - SETTLES_MS, MINUTE_MS);
        // Where a cell of the past ends
        let newest = down_to(end - RECENT_MS, SEAM_MS);
        let from = self.up_to_ms.filter(|up_to| *up_to >= newest).map_or(newest, |up_to| up_to.min(end) - AGAIN_MS);
        let count = usize::try_from((end - from) / MINUTE_MS).ok()?.min(usize::try_from(MOST_MINUTES).ok()?);
        // The five minutes that are asked about again don't count: a smaller question has to get on too.
        let count = self.recent_at_most.map_or(count, |most| count.min(most.max(fewest_minutes())));
        (count > 0).then_some(Cells { from_ms: from, step_sec: MINUTE_SEC, count })
    }

    /// The part of the past that is asked for next. What the log no longer keeps is left out: its answer would look like silence.
    pub fn past(&self, now_ms: i64, plan: &BackfillDef) -> Option<Cells> {
        let kept = |part: &Part| part.since(oldest(now_ms, plan));
        let part = self.missing.iter().rev().find_map(kept).filter(|_| now_ms >= self.past_not_before_ms)?;
        let step_sec = if part.in_minutes { MINUTE_SEC } else { plan.step_sec };
        let step_ms = i64::from(step_sec) * 1000;
        let chunk_ms = i64::from(plan.chunk_sec.unwrap_or(plan.span_sec)) * 1000;
        let chunk_ms = self.past_at_most.map_or(chunk_ms, |most| chunk_ms.min(step_ms * i64::try_from(most).unwrap_or(1)));
        let cells = Cells::between((part.to_ms - chunk_ms).max(part.from_ms), part.to_ms, step_sec);
        (cells.count > 0).then_some(cells)
    }

    /// The minutes were read. What lies between them and the ones before becomes a part of the past.
    #[must_use]
    pub fn read_recent(&self, cells: Cells, now_ms: i64, plan: Option<&BackfillDef>) -> Self {
        let up_to = self.up_to_ms.map_or(cells.to_ms(), |old| old.max(cells.to_ms()));
        let kept = plan.map(|plan| {
            let oldest = oldest(now_ms, plan);
            let all = self.missing.iter().copied().chain(self.gap_before(cells, oldest)).collect();
            // An older version didn't note since when it reads. What it left out within the look back is in `missing`.
            Self { from_ms: self.from_ms.or(Some(oldest)), ..self.clone() }.only_since(oldest, all)
        });
        let kept = kept.unwrap_or_else(|| Self { missing: Vec::new(), ..self.clone() });
        Self { up_to_ms: Some(up_to), recent_at_most: None, ..kept }
    }

    /// Leaves out what the log no longer keeps. From then on nothing before that moment counts as read.
    fn only_since(self, oldest: i64, missing: Vec<Part>) -> Self {
        let is_lost = missing.iter().any(|part| part.from_ms < oldest);
        let missing = missing.into_iter().filter_map(|part| part.since(oldest)).collect();
        Self { missing, from_ms: if is_lost { Some(oldest) } else { self.from_ms }, ..self }
    }

    /// Whether anything was read yet
    pub fn has_begun(&self) -> bool {
        self.up_to_ms.is_some()
    }

    /// Something else wrote minutes from this seam on, which would win over longer cells. So that part of the past is read in minutes.
    #[must_use]
    pub fn in_minutes_since(&self, seam_ms: i64) -> Self {
        let cut = |part: &Part| {
            let older = Part { to_ms: part.to_ms.min(seam_ms), ..*part };
            let newer = Part { from_ms: part.from_ms.max(seam_ms), in_minutes: true, ..*part };
            [older, newer].into_iter().filter(|part| part.from_ms < part.to_ms)
        };
        Self { missing: self.missing.iter().flat_map(cut).collect(), ..self.clone() }
    }

    /// The last minutes before a pause may have been read too early, so they are part of the gap.
    fn gap_before(&self, cells: Cells, oldest: i64) -> Vec<Part> {
        let Some(old) = self.up_to_ms else { return vec![Part { from_ms: oldest, to_ms: cells.from_ms, in_minutes: false }] };
        if old >= cells.from_ms {
            return Vec::new();
        }
        let seam = up_to(old, SEAM_MS).min(cells.from_ms);
        vec![Part { from_ms: old - AGAIN_MS, to_ms: seam, in_minutes: true }, Part { from_ms: seam, to_ms: cells.from_ms, in_minutes: false }]
    }

    #[must_use]
    pub fn read_past(&self, cells: Cells, now_ms: i64, plan: Option<&BackfillDef>) -> Self {
        let left = Self { past_at_most: None, ..self.clone() };
        left.only_since(plan.map_or(i64::MIN, |plan| oldest(now_ms, plan)), self.missing_without(cells))
    }

    fn missing_without(&self, cells: Cells) -> Vec<Part> {
        self.missing.iter().flat_map(|part| part.without((cells.from_ms, cells.to_ms()))).collect()
    }

    /// The answer was cut off, so the next question is about half as much. None if there is no smaller one.
    pub fn halved(&self, cells: Cells, is_past: bool) -> Option<Self> {
        let fewest = if is_past { 1 } else { fewest_minutes() };
        let half = Some((cells.count / 2).max(fewest));
        let smaller = if is_past { Self { past_at_most: half, ..self.clone() } } else { Self { recent_at_most: half, ..self.clone() } };
        (cells.count > fewest).then_some(smaller)
    }

    /// After a pause everything else has its turn before these cells: one part that can't be read must not keep the others waiting.
    #[must_use]
    pub fn past_failed(&self, cells: Cells, now_ms: i64) -> Self {
        let in_minutes = cells.step_sec == MINUTE_SEC;
        let failed = Part { from_ms: cells.from_ms, to_ms: cells.to_ms(), in_minutes };
        let missing = std::iter::once(failed).chain(self.missing_without(cells)).collect();
        Self { missing, past_at_most: None, past_not_before_ms: now_ms + PAUSE_MS, ..self.clone() }
    }

    /// As after any failure, but the next question is half as long.
    #[must_use]
    pub fn past_was_slow(&self, cells: Cells, now_ms: i64) -> Self {
        Self { past_at_most: Some((cells.count / 2).max(1)), ..self.past_failed(cells, now_ms) }
    }

    /// Much more than the next minute is still to be read, so nobody waits for the next regular look.
    pub fn is_behind(&self, now_ms: i64) -> bool {
        self.recent(now_ms).is_some_and(|cells| cells.count > fewest_minutes() + 1)
    }

    /// Up to when it was read
    pub fn up_to_ms(&self) -> Option<i64> {
        self.up_to_ms
    }

    /// Since when everything was read, without a gap
    pub fn whole_since_ms(&self) -> Option<i64> {
        self.missing.iter().map(|part| part.to_ms).chain(self.from_ms).max().filter(|_| self.from_ms.is_some())
    }

    /// Whether everything from then on was read
    pub fn is_whole_since(&self, from_ms: i64) -> bool {
        self.whole_since_ms().is_some_and(|since| since <= from_ms) && self.up_to_ms.is_some_and(|up_to| up_to > from_ms)
    }

    /// What will be asked about, also what is asked about again. The minutes in it can still change one by one.
    pub fn open(&self) -> Vec<(i64, i64)> {
        let newest = self.up_to_ms.map(|up_to| (up_to - AGAIN_MS, i64::MAX));
        self.missing.iter().map(|part| (part.from_ms, part.to_ms)).chain(newest).collect()
    }

    /// Whether all of this stretch was read
    pub fn has(&self, from_ms: i64, to_ms: i64) -> bool {
        let is_within = self.from_ms.is_some_and(|from| from <= from_ms) && self.up_to_ms.is_some_and(|up_to| up_to >= to_ms);
        is_within && self.missing.iter().all(|part| part.to_ms <= from_ms || part.from_ms >= to_ms)
    }

    /// The whole look back was read without a gap.
    pub fn is_whole(&self) -> bool {
        self.up_to_ms.is_some() && self.missing.is_empty()
    }
}

/// The first cell of the past that the log still keeps as a whole
fn oldest(now_ms: i64, plan: &BackfillDef) -> i64 {
    let step_ms = i64::from(plan.step_sec) * 1000;
    down_to(kept_since(now_ms, plan), step_ms) + step_ms
}

fn kept_since(now_ms: i64, plan: &BackfillDef) -> i64 {
    now_ms - i64::from(plan.span_sec) * 1000
}

/// Whether the log had already dropped a part of these cells when the answer came
pub fn is_gone(cells: Cells, now_ms: i64, plan: &BackfillDef) -> bool {
    cells.from_ms < kept_since(now_ms, plan)
}

/// The minutes that are asked about again and a new one
fn fewest_minutes() -> usize {
    usize::try_from(AGAIN_MS / MINUTE_MS).unwrap_or(0) + 1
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
            reach = reach.read_past(cells, now, Some(&PLAN));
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
    fn where_minutes_were_written_the_past_is_read_in_minutes() {
        let (reach, first) = after_first(NOW);
        let since = first.from_ms - HOUR;
        let (whole, asked) = all_of_the_past(reach.in_minutes_since(since), NOW);
        assert!(whole.is_whole() && asked.windows(2).all(|two| two[1].to_ms() == two[0].from_ms), "without a hole");
        assert!(asked.iter().all(|cells| (cells.step_sec == 60) == (cells.from_ms >= since)));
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
        assert!(asked[0].to_ms() == next.from_ms && asked.windows(2).all(|two| two[1].to_ms() == two[0].from_ms), "neither a hole nor an overlap");
        let single = asked.last().unwrap();
        assert_eq!((single.step_sec, single.from_ms), (60, first.to_ms() - AGAIN_MS), "what came late before the pause is read too");
        assert!(single.to_ms() >= first.to_ms() && single.to_ms() % SEAM_MS == 0, "a longer cell never lies over a minute that is known");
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
    fn a_gap_from_before_a_long_pause_is_only_asked_for_as_far_as_the_log_goes_back() {
        let (reach, _) = after_first(NOW);
        let later = NOW + 23 * HOUR;
        let (_, asked) = all_of_the_past(reach.clone(), later);
        assert!(!asked.is_empty() && asked.iter().all(|cells| !is_gone(*cells, later, &PLAN)), "the rest of it is still there");
        assert_eq!(reach.past(NOW + 30 * HOUR, &PLAN), None);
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
        while let Some(half) = reach.halved(cells, false) {
            reach = half;
            cells = reach.recent(now).unwrap();
        }
        assert_eq!(cells.count, 6);
        let before = reach.clone();
        reach = reach.read_recent(cells, now, Some(&PLAN));
        now += MINUTE_MS;
        assert!(reach.recent(now).unwrap().from_ms > before.recent(now).unwrap().from_ms && reach.missing.len() == before.missing.len());
    }

    #[test]
    fn a_part_of_the_past_that_failed_waits() {
        let reach = after_first(NOW).0;
        let failed = reach.past(NOW, &PLAN).unwrap();
        let reach = reach.past_failed(failed, NOW);
        assert_eq!(reach.past(NOW + MINUTE_MS, &PLAN), None);
        let (whole, asked) = all_of_the_past(reach.clone(), NOW + PAUSE_MS);
        assert_eq!((asked[0].to_ms(), *asked.last().unwrap()), (failed.from_ms, failed), "the others come first");
        assert!(whole.is_whole());
        assert_eq!(serde_json::from_value::<Reach>(serde_json::to_value(&reach).unwrap()).unwrap(), reach);
    }

    #[test]
    fn the_newest_minutes_don_t_make_a_question_about_the_past_large_again() {
        let reach = after_first(NOW).0;
        let cells = reach.past(NOW, &PLAN).unwrap();
        let reach = reach.halved(cells, true).unwrap();
        let recent = reach.recent(NOW + MINUTE_MS).unwrap();
        assert_eq!(recent.count, 6);
        let reach = reach.read_recent(recent, NOW + MINUTE_MS, Some(&PLAN));
        assert_eq!(reach.past(NOW + MINUTE_MS, &PLAN).unwrap().count, cells.count / 2);
    }

    #[test]
    fn a_clock_that_was_set_back_asks_about_no_minute_twice_for_ever() {
        let (reach, _) = after_first(NOW);
        let earlier = reach.recent(NOW - 20 * MINUTE_MS).unwrap();
        assert_eq!(earlier.count, 5);
        assert_eq!(reach.read_recent(earlier, NOW, Some(&PLAN)).up_to_ms, reach.up_to_ms);
    }

    #[test]
    fn a_day_that_began_before_the_look_back_is_not_whole() {
        let first = Reach::default().read_recent(Reach::default().recent(NOW).unwrap(), NOW, Some(&PLAN));
        assert!(!first.is_whole_since(NOW - HOUR));
        let (whole, _) = all_of_the_past(first, NOW);
        assert!(whole.is_whole_since(NOW - 23 * HOUR) && !whole.is_whole_since(NOW - 24 * HOUR), "nobody asked about the first minutes");
        assert!(whole.has(NOW - 3 * HOUR, NOW - 2 * HOUR) && !whole.has(NOW - 25 * HOUR, NOW - 2 * HOUR) && !whole.has(NOW - HOUR, NOW));
        let next = whole.read_recent(whole.recent(NOW + MINUTE_MS).unwrap(), NOW + MINUTE_MS, Some(&PLAN));
        assert!(next.is_whole_since(NOW - 23 * HOUR), "what was read stays read");
        let slept = NOW + 30 * HOUR;
        let (slept, _) = all_of_the_past(next.read_recent(next.recent(slept).unwrap(), slept, Some(&PLAN)), slept);
        assert!(slept.is_whole_since(NOW + 7 * HOUR) && !slept.is_whole_since(NOW), "the night was longer than the look back");
    }

    #[test]
    fn what_an_older_version_wrote_counts_from_the_look_back_on() {
        let (reach, _) = after_first(NOW);
        let (reach, _) = all_of_the_past(reach, NOW);
        let mut old = serde_json::to_value(&reach).unwrap();
        old.as_object_mut().unwrap().remove("fromMs");
        let old: Reach = serde_json::from_value(old).unwrap();
        assert!(!old.has(NOW - 3 * HOUR, NOW - 2 * HOUR), "until something is read nobody knows");
        let next = old.read_recent(old.recent(NOW + MINUTE_MS).unwrap(), NOW + MINUTE_MS, Some(&PLAN));
        assert!(next.has(NOW - 3 * HOUR, NOW - 2 * HOUR) && !next.has(NOW - 25 * HOUR, NOW - 2 * HOUR));
    }

    #[test]
    fn a_slow_part_of_the_past_is_asked_for_in_halves() {
        let reach = Reach::default().read_recent(Reach::default().recent(NOW).unwrap(), NOW, Some(&PLAN));
        let cells = reach.past(NOW, &PLAN).unwrap();
        let slow = reach.past_was_slow(cells, NOW);
        assert_eq!(slow.past(NOW, &PLAN), None);
        assert_eq!(slow.past(NOW + PAUSE_MS, &PLAN).unwrap().count, cells.count / 2);
    }
}
