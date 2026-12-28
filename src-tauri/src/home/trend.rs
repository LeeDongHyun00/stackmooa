//! The charts of an opened place. The model is scripts/stage1/lib/trend.ts.

use super::Home;
use super::seen::{DAY, HOUR, MINUTE};
use crate::contracts::common::{Message, MessageParam};
use crate::contracts::registry::{MetricEntry, MetricKind, Unit};
use crate::contracts::rules::{Aggregation, UsualPick};
use crate::contracts::screen::{Evidence, Trend};
use crate::rules::{query, seconds};
use crate::store::{Grid, MetricQuery, Newest, StoreError, iso};

const FIVE_MINUTES: i64 = 5 * MINUTE;
const HALF_HOUR: i64 = 30 * MINUTE;
const TEN_MINUTES: i64 = 10 * MINUTE;
/// The card of a problem draws its minutes from these too.
const BY_MINUTE: [&str; 3] = ["http.requests", "http.server_errors", "http.timeouts"];
/// It jumps from minute to minute, so the average of five minutes is said, as on the roads.
const AVERAGED: &str = "http.latency_ms";
/// Where it means something how much it grows in a day.
const GROWING: [&str; 3] = ["db.size_bytes", "disk.used_ratio", "disk.used_bytes"];
/// Shorter holes in the last hour are one late reading, as in unread.rs.
const LEAST_UNREAD: i64 = 3 * MINUTE;

/// One chart.
pub struct Asked<'a> {
    pub entry: &'static MetricEntry,
    pub source: &'a str,
    /// The item that gives this value is being read now. If not, the past is drawn but nothing is said of now.
    pub is_read: bool,
    /// What an open problem of this place says of the same metric. The opened place says that number and that span, not one of its own.
    pub told: Option<&'a Evidence>,
}

/// The value of now, and of how much time it speaks. None for the value of one moment.
#[derive(Clone, Copy)]
struct Current {
    value: Option<f64>,
    window: Option<i64>,
}

/// To four places, as in the model. Exactly half goes away from zero.
fn to_four(value: f64) -> f64 {
    let is_half = (value * 32.0).fract() == 0.0 && (value * 1e4).fract().abs() == 0.5;
    if is_half { (value * 1e4).round() / 1e4 } else { format!("{value:.4}").parse().unwrap_or(value) }
}

/// There are no parts of a request, not even in an average.
fn rounded(unit: Unit, value: f64) -> f64 {
    if unit == Unit::Count { (value + 0.5).floor() } else { to_four(value) }
}

fn shown(unit: Unit, value: f64) -> Option<MessageParam> {
    let value = rounded(unit, value);
    Some(match unit {
        Unit::Ratio => MessageParam::Percent(value),
        Unit::Hours => MessageParam::Duration(value * seconds(HOUR)),
        Unit::Count => MessageParam::Count(value),
        Unit::Ms => MessageParam::Ms(value),
        Unit::Days => MessageParam::Days(value),
        Unit::Bytes => MessageParam::Bytes(value),
        Unit::Bool => return None,
    })
}

/// In the unit that `shown` speaks of.
fn point(unit: Unit, value: f64) -> f64 {
    if unit == Unit::Hours { value * seconds(HOUR) } else { rounded(unit, value) }
}

fn in_seconds(millis: i64) -> Result<u32, StoreError> {
    u32::try_from(millis / 1000).map_err(|_| StoreError::Other("a span of time is too long".to_owned()))
}

/// How many cells are shown: an hour of minutes, three hours of five minutes, and seven of anything longer.
const fn cells_for(step: i64) -> usize {
    match step {
        MINUTE => 60,
        FIVE_MINUTES => 36,
        _ => 7,
    }
}

/// Cut at every half hour, because the usual is known for each of them.
fn pieces(from: i64, to: i64) -> Vec<(i64, i64)> {
    let mut all = Vec::new();
    let mut start = from;
    while start < to {
        let end = to.min((start.div_euclid(HALF_HOUR) + 1) * HALF_HOUR);
        all.push((start, end));
        start = end;
    }
    all
}

impl Home<'_> {
    /// None for what was never read, and for a yes or no.
    pub fn trend_of(&self, asked: &Asked<'_>) -> Result<Option<Trend>, StoreError> {
        let Asked { entry, source, is_read, told } = *asked;
        let (view, service, now) = (self.world.view, self.world.service, self.world.now);
        if entry.unit == Unit::Bool {
            return Ok(None);
        }
        let Some(quality) = view.quality_of(service, &entry.name, source)? else { return Ok(None) };
        let line = query(&entry.name, source, None);
        let Some(newest) = view.newest_value(service, &line, now)? else { return Ok(None) };
        let told = told.filter(|_| is_read);
        let current = self.current_of(entry, &line, newest.step)?;
        let value = current.value.filter(|_| is_read);
        let window = told.and_then(|told| told.window_sec).map_or(current.window, |sec| Some(i64::from(sec) * 1000));
        let told_usual = told.and_then(|told| told.compare.as_ref()).filter(|compare| compare.label.key == "evidence.usual");
        let usual = match told_usual {
            Some(compare) => Some(compare.value.clone()),
            None => self.usual_of(entry, &line, window)?.and_then(|usual| shown(entry.unit, usual)),
        };
        let per_day = self.per_day_of(entry, &line, value, newest)?;
        let (grid, values) = self.values_of(entry, &line, newest)?;
        Ok(Some(Trend {
            metric: entry.name.clone(),
            label: Message::new(&format!("metric.{}", entry.name)),
            current: told.map_or_else(|| value.and_then(|value| shown(entry.unit, value)), |told| Some(told.value.clone())),
            window_sec: window.map(in_seconds).transpose()?,
            usual,
            start: iso(grid.start)?,
            step_sec: in_seconds(grid.step)?,
            values: values.into_iter().map(|value| value.map(|value| point(entry.unit, value))).collect(),
            per_day: per_day.and_then(|grown| shown(entry.unit, grown)),
            quality,
        }))
    }

    /// The cells from the first one that is known. Where the readings broke off the end stays empty, up to now. What is read a few
    /// times a day goes as far as it was read.
    fn values_of(&self, entry: &MetricEntry, line: &MetricQuery, newest: Newest) -> Result<(Grid, Vec<Option<f64>>), StoreError> {
        let step = if BY_MINUTE.contains(&entry.name.as_str()) { MINUTE } else { newest.step.max(FIVE_MINUTES) };
        let end = if step > FIVE_MINUTES { newest.to } else { self.world.now.div_euclid(step) * step };
        let count = cells_for(step);
        let length = |count: usize| step.saturating_mul(i64::try_from(count).unwrap_or(i64::MAX));
        let all = self.world.view.drawn(self.world.service, line, Grid { start: end - length(count), step, count })?;
        let first = all.iter().position(Option::is_some).unwrap_or(0);
        let left = count - first;
        Ok((Grid { start: end - length(left), step, count: left }, all.into_iter().skip(first).collect()))
    }

    fn current_of(&self, entry: &MetricEntry, line: &MetricQuery, step: i64) -> Result<Current, StoreError> {
        if entry.kind == MetricKind::Count {
            let part = if step <= FIVE_MINUTES { self.part_of_hour(line)? } else { None };
            let window = HOUR.max(step);
            return match part {
                Some(part) => Ok(part),
                None => Ok(Current { value: self.metric(line, Aggregation::Sum, window)?, window: Some(window) }),
            };
        }
        if entry.name == AVERAGED {
            // The map counts the same five minutes. Without a request in them there is no answer to time.
            let requests = self.metric(&query("http.requests", &line.target, None), Aggregation::Sum, FIVE_MINUTES)?;
            let value = if requests == Some(0.0) { None } else { self.metric(line, Aggregation::Avg, FIVE_MINUTES)? };
            return Ok(Current { value, window: Some(FIVE_MINUTES) });
        }
        Ok(Current { value: self.metric(line, Aggregation::Last, TEN_MINUTES.max(2 * step))?, window: None })
    }

    /// If the last hour was read only in part, what was read of it is counted, and it is said how much that is. The place itself says the same.
    fn part_of_hour(&self, line: &MetricQuery) -> Result<Option<Current>, StoreError> {
        let (view, service, now) = (self.world.view, self.world.service, self.world.now);
        if view.why_no_metric(service, line, now)?.is_some() {
            return Ok(None);
        }
        let end = view.read_until(service, line, now)?;
        let read = self.read_in(&line.metric, &line.target, (end - HOUR, end))?;
        let window = (read + MINUTE / 2).div_euclid(MINUTE) * MINUTE;
        if HOUR - read < LEAST_UNREAD || window == 0 {
            return Ok(None);
        }
        Ok(Some(Current { value: Some(self.known(line, end - HOUR, end)?), window: Some(window) }))
    }

    /// What is usual for as long a time as the value speaks of. None while that is still being learnt.
    fn usual_of(&self, entry: &MetricEntry, line: &MetricQuery, window: Option<i64>) -> Result<Option<f64>, StoreError> {
        let now = self.world.now;
        let usual = |from: i64, to: i64| self.world.view.usual(self.world.service, line, to - from, to, UsualPick::Max);
        let Some(window) = window.filter(|_| entry.kind == MetricKind::Count) else {
            return usual(now - window.unwrap_or(FIVE_MINUTES), now);
        };
        let mut total = 0.0;
        for (from, to) in pieces(now - window, now) {
            let Some(part) = usual(from, to)? else { return Ok(None) };
            total += part;
        }
        Ok(Some(total))
    }

    /// Against the last value that is a day old. If that one is older than its own length too, nobody knows.
    fn per_day_of(&self, entry: &MetricEntry, line: &MetricQuery, current: Option<f64>, newest: Newest) -> Result<Option<f64>, StoreError> {
        let Some(current) = current.filter(|_| GROWING.contains(&entry.name.as_str())) else { return Ok(None) };
        let day_ago = if newest.step >= DAY { newest.to } else { self.world.now } - DAY;
        let before = self.world.view.newest_value(self.world.service, line, day_ago)?;
        let known = before.filter(|before| day_ago - before.to <= before.step.max(HOUR));
        Ok(known.map(|before| to_four(current - before.value)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(clippy::float_cmp, reason = "the same digits are wanted")]
    fn numbers_are_rounded_as_in_the_model() {
        let four = [(0.031_25, 0.0313), (-0.031_25, -0.0313), (1.000_05, 1.0001), (0.123_449, 0.1234), (3.0, 3.0)];
        assert_eq!(four.map(|(value, _)| to_four(value)), four.map(|(_, wanted)| wanted));
        assert_eq!([2.5, 2.4, 0.0].map(|value| rounded(Unit::Count, value)), [3.0, 2.0, 0.0]);
        assert_eq!(shown(Unit::Hours, 2.0), Some(MessageParam::Duration(7200.0)));
        assert_eq!(point(Unit::Hours, 1.5), 5400.0);
    }

    #[test]
    fn a_span_is_cut_at_every_half_hour() {
        assert_eq!(pieces(10 * MINUTE, 70 * MINUTE), [(10, 30), (30, 60), (60, 70)].map(|(from, to)| (from * MINUTE, to * MINUTE)));
        assert_eq!(pieces(5, 5), []);
    }
}
