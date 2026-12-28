//! Reading metrics. Every function means the same as its counterpart in scripts/stage1/lib/world.ts; model.rs compares the two.

use std::collections::BTreeSet;
use std::rc::Rc;

use super::StoreError;
use super::cells::{Cell, Labels, STEPS as CELLS, Series, USUAL_STEP, every, labelled, length, part, whole};
use super::convert::{DAY, MINUTE};
use super::snapshot::Snapshot;
use super::vocabulary::{Kind, kind_of};
use crate::contracts::rules::{Aggregation, SplitSide, UsualPick};

/// How much of a span has to be known, unless the question says otherwise.
pub const MIN_KNOWN_RATIO: f64 = 0.8;
/// Without a new value for this long (or for three cells) nothing is known any more.
const STALE_FLOOR: i64 = 10 * MINUTE;
const STALE_STEPS: i64 = 3;
const LEARNING_DAYS: usize = 7;
const WEEKDAY_DAYS: usize = 28;
const WEEKDAY_SAMPLES: usize = 4;
const WEEK: i64 = 7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricQuery {
    pub metric: String,
    pub target: String,
    /// Empty: the whole.
    pub dims: Labels,
}

/// Which part of the time to look at. All lengths and times in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub agg: Aggregation,
    pub window: i64,
    pub offset: i64,
    pub now: i64,
    pub min_known: f64,
    /// Only the time before or after this moment.
    pub split: Option<(i64, SplitSide)>,
}

/// A number, or why there is none. Something that wasn't read is never a zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    Known(f64),
    Unknown(Why),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    NotCheckedYet,
    NoNewData,
    /// Too little of the span was read.
    PartlyRead,
    /// The cells are too long for the question, for example "in how many minutes".
    TooCoarse,
}

/// The share of `part` in `whole` among the last `at_least` that came more than `before` ahead of the end of what was read.
#[derive(Debug, Clone, PartialEq)]
pub struct ShareQuery {
    pub part: String,
    pub whole: String,
    pub target: String,
    pub dims: Labels,
    pub before: i64,
    pub at_least: f64,
    pub within: i64,
    pub now: i64,
}

/// What was read between two moments, and how much of the time that covers.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct KnownSum {
    pub sum: f64,
    pub known_ms: i64,
}

impl Snapshot<'_> {
    pub fn metric(&self, service: &str, query: &MetricQuery, span: &Span) -> Result<Answer, StoreError> {
        let (all, kind) = self.asked(service, &query.metric, &query.target)?;
        let known = whole(&all, kind, &query.dims);
        let Some(newest) = self.newest(&known, span.now)? else { return Ok(Answer::Unknown(Why::NotCheckedYet)) };
        if span.agg == Aggregation::Last {
            let at = if kind.is_count { newest.from } else { newest.to };
            return Ok(if span.now - at <= span.window { Answer::Known(newest.value) } else { Answer::Unknown(Why::NoNewData) });
        }
        if is_stale(&newest, span.now) {
            return Ok(Answer::Unknown(Why::NoNewData));
        }
        let (from, to) = range_of(span, newest.to);
        // Not one whole cell fits in, so nobody knows that nothing happened.
        if to - from < newest.step {
            return Ok(Answer::Unknown(Why::PartlyRead));
        }
        let seen = self.cells(&known, from, to)?;
        if seen.is_empty() {
            return Ok(Answer::Unknown(Why::PartlyRead));
        }
        // The split can fall into a cell. That cell belongs to neither side, so one cell may be missing.
        let spare = if span.split.is_some() { newest.step } else { 0 };
        if seconds(length(&seen) + spare) < seconds(to - from) * span.min_known {
            return Ok(Answer::Unknown(Why::PartlyRead));
        }
        let chosen = if kind.is_count && !query.dims.is_empty() { self.cells(&part(&all, kind, &query.dims), from, to)? } else { seen };
        Ok(aggregate(&chosen, span.agg, kind.is_count))
    }

    /// Why the newest value can't be used; None if it can.
    pub fn why_no_metric(&self, service: &str, query: &MetricQuery, now: i64) -> Result<Option<Why>, StoreError> {
        Ok(match self.newest_known(service, query, now)? {
            None => Some(Why::NotCheckedYet),
            Some(cell) if is_stale(&cell, now) => Some(Why::NoNewData),
            Some(_) => None,
        })
    }

    pub fn share_before(&self, service: &str, asked: &ShareQuery) -> Result<Answer, StoreError> {
        let (wholes, whole_kind) = self.asked(service, &asked.whole, &asked.target)?;
        let Some(newest) = self.newest(&whole(&wholes, whole_kind, &Labels::new()), asked.now)? else {
            return Ok(Answer::Unknown(Why::NotCheckedYet));
        };
        let to = newest.to - asked.before;
        let (mut sum, mut from) = (0.0, to);
        for cell in self.cells(&labelled(&wholes, whole_kind, &asked.dims), to - asked.within, to)?.iter().rev() {
            if sum >= asked.at_least {
                break;
            }
            sum += cell.value;
            from = cell.from;
        }
        if sum < asked.at_least || sum == 0.0 {
            return Ok(Answer::Unknown(Why::PartlyRead));
        }
        // Labels that aren't there count as zero only where the part was read as well as the whole.
        let (parts, part_kind) = self.asked(service, &asked.part, &asked.target)?;
        let needed = length(&self.cells(&whole(&wholes, whole_kind, &Labels::new()), from, to)?);
        let read = length(&self.cells(&whole(&parts, part_kind, &asked.dims), from, to)?);
        if read == 0 || seconds(read) < seconds(needed) * MIN_KNOWN_RATIO {
            return Ok(Answer::Unknown(Why::PartlyRead));
        }
        let failed = sum_of(&self.cells(&labelled(&parts, part_kind, &asked.dims), from, to)?);
        Ok(Answer::Known(failed / sum))
    }

    /// The sum of what was read, without asking whether it was enough.
    pub fn known_sum(&self, service: &str, query: &MetricQuery, from: i64, to: i64) -> Result<KnownSum, StoreError> {
        let cells = self.known_between(service, query, from, to)?;
        Ok(KnownSum { sum: sum_of(&cells), known_ms: length(&cells) })
    }

    /// The same for several spans of one length, one after the other. Reads only once.
    pub fn known_sums(&self, service: &str, query: &MetricQuery, start: i64, step: i64, count: i64) -> Result<Vec<KnownSum>, StoreError> {
        let cells = self.known_between(service, query, start, start + count * step)?;
        let inside = |from: i64| cells.iter().filter(move |cell| cell.from >= from && cell.to <= from + step);
        let sum =
            |from: i64| KnownSum { sum: inside(from).fold(0.0, |sum, cell| sum + cell.value), known_ms: inside(from).map(|cell| cell.to - cell.from).sum() };
        Ok((0..count).map(|index| sum(start + index * step)).collect())
    }

    /// The sum of one part, for example of one caller, in what was read.
    pub fn known_part(&self, service: &str, query: &MetricQuery, from: i64, to: i64) -> Result<f64, StoreError> {
        let (all, kind) = self.asked(service, &query.metric, &query.target)?;
        Ok(sum_of(&self.cells(&part(&all, kind, &query.dims), from, to)?))
    }

    /// How long the newest cell is. Some providers give only one value an hour.
    pub fn step_of(&self, service: &str, query: &MetricQuery, now: i64) -> Result<Option<i64>, StoreError> {
        Ok(self.newest_known(service, query, now)?.map(|cell| cell.step))
    }

    /// The longest cell that was read in this span. Whoever draws the span cell by cell must not cut a longer one.
    pub fn longest_step(&self, service: &str, query: &MetricQuery, from: i64, to: i64) -> Result<Option<i64>, StoreError> {
        Ok(self.known_between(service, query, from, to)?.iter().map(|cell| cell.step).max())
    }

    /// The stretches of time with a value that touch these two moments, in order. Unlike a sum this may use a cell that sticks out.
    /// If nothing was read right at the start, the last cell before it comes first. `longest`: longer cells do not count.
    pub fn read_spans(&self, service: &str, query: &MetricQuery, longest: i64, from: i64, to: i64) -> Result<Vec<(i64, i64)>, StoreError> {
        let (all, kind) = self.asked(service, &query.metric, &query.target)?;
        let known = whole(&all, kind, &query.dims);
        let mut spans: Vec<(i64, i64)> = self.newest(&known, from)?.filter(|cell| cell.step <= longest).map(|cell| (cell.from, cell.to)).into_iter().collect();
        for step in CELLS.into_iter().filter(|step| *step <= longest) {
            spans.extend(self.rows(&known, &[step], from - step + 1, to + step - 1)?.into_iter().map(|cell| (cell.from, cell.to)));
        }
        spans.sort_unstable();
        Ok(spans.into_iter().fold(Vec::new(), |mut merged: Vec<(i64, i64)>, (from, to)| {
            match merged.last_mut().filter(|last| from <= last.1) {
                Some(last) => last.1 = last.1.max(to),
                None => merged.push((from, to)),
            }
            merged
        }))
    }

    /// On how many earlier days this half hour of the day was read, whatever the labels.
    pub fn days_seen(&self, service: &str, metric: &str, target: &str, now: i64) -> Result<usize, StoreError> {
        let (all, kind) = self.asked(service, metric, target)?;
        let slots = self.rows(&every(&all, kind), &[USUAL_STEP], i64::MIN, now)?;
        let starts = slots.iter().map(|cell| if kind.is_count { cell.from } else { cell.to });
        let half_hour = |time: i64| time.rem_euclid(DAY) / USUAL_STEP;
        let days: BTreeSet<i64> = starts.filter(|at| half_hour(*at) == half_hour(now)).map(|at| at.div_euclid(DAY)).collect();
        Ok(days.range(..now.div_euclid(DAY)).count())
    }

    /// Up to when the metric was read. Once nothing is known any more (`why_no_metric`) this is `now`.
    pub fn read_until(&self, service: &str, query: &MetricQuery, now: i64) -> Result<i64, StoreError> {
        let newest = self.newest_known(service, query, now)?;
        Ok(newest.filter(|cell| !is_stale(cell, now)).map_or(now, |cell| cell.to))
    }

    /// From the start of the first to the end of the last cell between two moments that is above zero.
    pub fn span_seen(&self, service: &str, query: &MetricQuery, from: i64, to: i64) -> Result<Option<(i64, i64)>, StoreError> {
        let cells = self.known_between(service, query, from, to)?;
        let mut above = cells.iter().filter(|cell| cell.value > 0.0);
        let first = above.next();
        Ok(first.map(|first| (first.from, above.next_back().unwrap_or(first).to)))
    }

    /// The end of the last cell above zero.
    pub fn last_seen_at(&self, service: &str, query: &MetricQuery, now: i64) -> Result<Option<i64>, StoreError> {
        let (all, kind) = self.asked(service, &query.metric, &query.target)?;
        let known = whole(&all, kind, &query.dims);
        let mut before = now.saturating_add(1);
        while let Some(at) = self.last_above_zero(&known, before)? {
            // The row itself may give way to finer ones, or end after `now`.
            let near = self.cells(&known, at.saturating_sub(2 * DAY), now.min(at.saturating_add(2 * DAY)))?;
            if let Some(cell) = near.iter().rfind(|cell| cell.value > 0.0) {
                return Ok(Some(cell.to));
            }
            before = at;
        }
        Ok(None)
    }

    /// The usual value of this time of day for a window of this length. None while it is still being learnt.
    pub fn usual(&self, service: &str, query: &MetricQuery, window: i64, now: i64, pick: UsualPick) -> Result<Option<f64>, StoreError> {
        let (all, kind) = self.asked(service, &query.metric, &query.target)?;
        let slots = self.rows(&labelled(&all, kind, &query.dims), &[USUAL_STEP], i64::MIN, now)?;
        // The window can touch two half hours. Growth is held against the larger one, a drop against the smaller one.
        let (Some(first), Some(last)) = (usual_at(&slots, now - window), usual_at(&slots, now - 1000)) else { return Ok(None) };
        let median = if pick == UsualPick::Max { first.max(last) } else { first.min(last) };
        Ok(Some(if kind.is_count { median * seconds(window) / seconds(USUAL_STEP) } else { median }))
    }

    fn asked(&self, service: &str, metric: &str, target: &str) -> Result<(Rc<[Series]>, &'static Kind), StoreError> {
        let kind = kind_of(metric)?.ok_or_else(|| StoreError::Other("a metric that is not registered was asked for".to_owned()))?;
        Ok((self.series(service, metric, target)?, kind))
    }

    /// The end of the newest value that is over by now. None if there is none.
    pub fn last_end(&self, service: &str, query: &MetricQuery, now: i64) -> Result<Option<i64>, StoreError> {
        Ok(self.newest_known(service, query, now)?.map(|cell| cell.to))
    }

    fn newest_known(&self, service: &str, query: &MetricQuery, now: i64) -> Result<Option<Cell>, StoreError> {
        let (all, kind) = self.asked(service, &query.metric, &query.target)?;
        self.newest(&whole(&all, kind, &query.dims), now)
    }

    fn known_between(&self, service: &str, query: &MetricQuery, from: i64, to: i64) -> Result<Vec<Cell>, StoreError> {
        let (all, kind) = self.asked(service, &query.metric, &query.target)?;
        self.cells(&whole(&all, kind, &query.dims), from, to)
    }
}

fn sum_of(cells: &[Cell]) -> f64 {
    // `sum` of nothing would be -0.0.
    cells.iter().fold(0.0, |sum, cell| sum + cell.value)
}

#[expect(clippy::cast_precision_loss, reason = "a span of time in milliseconds is far below 2^53")]
fn seconds(millis: i64) -> f64 {
    millis as f64 / 1000.0
}

fn is_stale(newest: &Cell, now: i64) -> bool {
    now - newest.to > STALE_FLOOR.max(STALE_STEPS * newest.step)
}

/// The end is not "now" but the moment up to which the metric was read.
fn range_of(span: &Span, read_to: i64) -> (i64, i64) {
    let end = read_to - span.offset;
    match span.split {
        Some((at, SplitSide::Before)) => (read_to.min(at) - span.window, read_to.min(at)),
        Some((at, SplitSide::After)) => ((end - span.window).max(at), end),
        None => (end - span.window, end),
    }
}

fn aggregate(cells: &[Cell], agg: Aggregation, is_count: bool) -> Answer {
    // Nothing with this label although the time was read: it didn't happen.
    if cells.is_empty() {
        return Answer::Known(0.0);
    }
    let values = cells.iter().map(|cell| cell.value);
    Answer::Known(match agg {
        Aggregation::Sum => sum_of(cells),
        // How many cells a condensed count was made of is not kept.
        Aggregation::Avg if is_count && cells.iter().any(|cell| cell.peak.is_some()) => return Answer::Unknown(Why::TooCoarse),
        Aggregation::Avg => cells.iter().map(|cell| cell.value * seconds(cell.known)).sum::<f64>() / seconds(length(cells)),
        Aggregation::Max => cells.iter().map(|cell| cell.peak.unwrap_or(cell.value)).fold(f64::NEG_INFINITY, f64::max),
        // A condensed cell remembers its highest value but not its lowest.
        Aggregation::Min if cells.iter().any(|cell| cell.peak.is_some_and(|peak| is_count || peak > cell.value)) => return Answer::Unknown(Why::TooCoarse),
        Aggregation::Min => values.fold(f64::INFINITY, f64::min),
        Aggregation::Last => cells.last().map_or(0.0, |cell| cell.value),
        Aggregation::Minutes | Aggregation::Checks | Aggregation::Misses if cells.iter().any(|cell| cell.step > MINUTE) => {
            return Answer::Unknown(Why::TooCoarse);
        }
        Aggregation::Minutes => values.filter(|value| *value > 0.0).map(|_| 1.0).sum(),
        Aggregation::Checks => values.map(|_| 1.0).sum(),
        Aggregation::Misses => values.filter(|value| *value == 0.0).map(|_| 1.0).sum(),
    })
}

/// The usual value of one half hour, and what it is made of.
pub(super) struct Usual {
    pub median: f64,
    /// How many earlier days had a value. With fewer than seven it is still being learnt.
    pub days: usize,
    pub is_by_weekday: bool,
}

/// The median of the same half hour on earlier days: of the last seven, or of the last four of this weekday once there are 28 days.
/// `slots` are the starts of half hours with their values, in order.
pub(super) fn usual_of(slots: impl Iterator<Item = (i64, f64)>, time: i64) -> Option<Usual> {
    let half_hour = |time: i64| time.rem_euclid(DAY) / USUAL_STEP;
    let day = |time: i64| time.div_euclid(DAY);
    let same: Vec<(i64, f64)> = slots.filter(|(from, _)| half_hour(*from) == half_hour(time) && day(*from) < day(time)).collect();
    let days = same.iter().map(|(from, _)| day(*from)).collect::<BTreeSet<_>>().len();
    let is_same_weekday = |from: i64| day(from).rem_euclid(WEEK) == day(time).rem_euclid(WEEK);
    let latest = same.iter().rev();
    let is_by_weekday = days >= WEEKDAY_DAYS;
    let mut values: Vec<f64> = if is_by_weekday {
        latest.filter(|(from, _)| is_same_weekday(*from)).take(WEEKDAY_SAMPLES).map(|(_, value)| *value).collect()
    } else {
        latest.take(LEARNING_DAYS).map(|(_, value)| *value).collect()
    };
    values.sort_by(f64::total_cmp);
    let half = values.len() / 2;
    let upper = *values.get(half)?;
    let median = if values.len() % 2 == 1 { upper } else { f64::midpoint(*values.get(half.checked_sub(1)?)?, upper) };
    Some(Usual { median, days, is_by_weekday })
}

fn usual_at(slots: &[Cell], time: i64) -> Option<f64> {
    usual_of(slots.iter().map(|cell| (cell.from, cell.value)), time).filter(|usual| usual.days >= LEARNING_DAYS).map(|usual| usual.median)
}
