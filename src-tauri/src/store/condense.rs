//! Making longer cells out of shorter ones: a minute is kept for 48 hours, five minutes for 14 days, an hour for 90 days.
//!
//! The finer cells go in the same transaction that writes the longer one, so nothing is ever counted twice or lost.
//! Half hours are an extra copy for the usual value. They are made as soon as a half hour is over.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, params};

use super::StoreError;
use super::convert::{DAY, HOUR, MINUTE};

const FIVE_MINUTES: i64 = 5 * MINUTE;
const HALF_HOUR: i64 = 30 * MINUTE;
/// How long the finer cells stay before they are folded into the longer ones.
const FOLDS: [Fold; 2] = [Fold { from: MINUTE, into: FIVE_MINUTES, after: 2 * DAY }, Fold { from: FIVE_MINUTES, into: HOUR, after: 14 * DAY }];
/// Of days without running one is caught up at a time, so that others get their turn in between.
const AT_ONCE: i64 = DAY;
/// Up to when a series was condensed. Followed by the number of the series.
pub(super) const CONDENSED: &str = "records.condensed.";

struct Fold {
    from: i64,
    into: i64,
    after: i64,
}

impl Fold {
    /// Slots that end no later than this are folded.
    fn until(&self, condensed_to: i64) -> i64 {
        slot(condensed_to.saturating_sub(self.after), self.into)
    }
}

/// What several cells are together.
#[derive(Clone, Copy, Default)]
struct Sum {
    /// Of a gauge every value times the seconds it stands for.
    total: f64,
    peak: Option<f64>,
    known: i64,
}

impl Sum {
    fn with(self, row: &Point, is_count: bool) -> Self {
        #[expect(clippy::cast_precision_loss, reason = "a cell is at most a day long")]
        let weight = if is_count { 1.0 } else { row.known as f64 };
        let peak = row.peak.unwrap_or(row.value);
        Self { total: self.total + row.value * weight, peak: Some(self.peak.map_or(peak, |other| other.max(peak))), known: self.known + row.known }
    }

    fn value(&self, is_count: bool) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "a cell is at most a day long")]
        if is_count { self.total } else { self.total / self.known as f64 }
    }
}

struct Point {
    /// The start of the cell, also for a gauge.
    from: i64,
    value: f64,
    peak: Option<f64>,
    known: i64,
}

/// One series and how its times are meant.
#[derive(Clone, Copy)]
pub(super) struct Condensing<'a> {
    pub connection: &'a Connection,
    pub series: i64,
    pub is_count: bool,
}

fn slot(time: i64, step: i64) -> i64 {
    time.div_euclid(step) * step
}

impl Condensing<'_> {
    /// Condenses one piece of time. The caller has opened a transaction and calls again until this says that nothing is left.
    pub fn go_on(&self, now: i64) -> Result<bool, StoreError> {
        let before = self.condensed_to()?;
        let Some(start) = before.map_or_else(|| self.oldest(), |before| Ok(Some(before)))? else { return Ok(false) };
        if start >= now {
            return Ok(false);
        }
        let to = now.min(start.saturating_add(AT_ONCE));
        self.write_halves(slot(start, HALF_HOUR), slot(to, HALF_HOUR))?;
        for fold in &FOLDS {
            self.fold(fold, None, fold.until(to))?;
        }
        self.connection
            .prepare_cached("INSERT INTO setting (name, value_json) VALUES (?1 || ?2, ?3) ON CONFLICT (name) DO UPDATE SET value_json = excluded.value_json")?
            .execute(params![CONDENSED, self.series, to.to_string()])?;
        Ok(to < now)
    }

    /// New cells came. Where time was condensed already, its longer cells are made anew.
    ///
    /// Returns how many longer cells were kept because they know more than what came late.
    pub fn came_late(&self, step: i64, times: impl Iterator<Item = i64>) -> Result<usize, StoreError> {
        let Some(condensed_to) = self.condensed_to()? else { return Ok(0) };
        let mut slots: BTreeSet<i64> = times.map(|at| slot(self.start_of(at, step), HALF_HOUR)).collect();
        slots.retain(|half| *half < condensed_to);
        for half in &slots {
            if half + HALF_HOUR <= condensed_to {
                self.write_halves(*half, half + HALF_HOUR)?;
            }
        }
        let hours: BTreeSet<i64> = slots.into_iter().map(|half| slot(half, HOUR)).collect();
        let mut kept = 0;
        for fold in &FOLDS {
            for hour in &hours {
                kept += self.fold(fold, Some(*hour), fold.until(condensed_to).min(hour + HOUR))?;
            }
        }
        Ok(kept)
    }

    /// None if it was never condensed.
    fn condensed_to(&self) -> Result<Option<i64>, StoreError> {
        let mut query = self.connection.prepare_cached("SELECT CAST(value_json AS INTEGER) FROM setting WHERE name = ?1 || ?2")?;
        Ok(query.query_row(params![CONDENSED, self.series], |row| row.get(0)).optional()?)
    }

    fn oldest(&self) -> Result<Option<i64>, StoreError> {
        let mut oldest: Option<i64> = None;
        for step in [MINUTE, FIVE_MINUTES] {
            let mut query = self.connection.prepare_cached("SELECT min(at_ms) FROM metric_point WHERE series_id = ?1 AND step_sec = ?2")?;
            let at: Option<i64> = query.query_row([self.series, step / 1000], |row| row.get(0))?;
            oldest = oldest.into_iter().chain(at.map(|at| self.start_of(at, step))).min();
        }
        Ok(oldest)
    }

    fn start_of(&self, at: i64, step: i64) -> i64 {
        if self.is_count { at } else { at - step }
    }

    fn at_of(&self, start: i64, step: i64) -> i64 {
        if self.is_count { start } else { start + step }
    }

    /// The cells that begin in [from, to).
    fn points(&self, step: i64, from: i64, to: i64) -> Result<Vec<Point>, StoreError> {
        let mut query = self.connection.prepare_cached(
            "SELECT at_ms, value, peak, known_sec FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms >= ?3 AND at_ms < ?4 ORDER BY at_ms",
        )?;
        let shift = self.at_of(0, step);
        let rows = query.query_map([self.series, step / 1000, from.saturating_add(shift), to.saturating_add(shift)], |row| {
            Ok(Point { from: row.get::<_, i64>(0)? - shift, value: row.get(1)?, peak: row.get(2)?, known: row.get(3)? })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Half hours of which at least 80 % was read. One that exists stays unless the new one knows at least as much.
    fn write_halves(&self, from: i64, to: i64) -> Result<(), StoreError> {
        let minutes = self.points(MINUTE, from, to)?;
        let covered: BTreeSet<i64> = minutes.iter().map(|point| slot(point.from, FIVE_MINUTES)).collect();
        let fives = self.points(FIVE_MINUTES, from, to)?;
        let visible = minutes.iter().chain(fives.iter().filter(|point| !covered.contains(&slot(point.from, FIVE_MINUTES))));
        for (start, sum) in self.sums(visible, HALF_HOUR) {
            if sum.known * 1000 * 5 >= HALF_HOUR * 4 && sum.known >= self.known_of(start, HALF_HOUR)? {
                self.write(start, HALF_HOUR, &sum)?;
            }
        }
        Ok(())
    }

    /// Folds what begins before `until`, or only one hour of it that was folded before.
    fn fold(&self, fold: &Fold, late: Option<i64>, until: i64) -> Result<usize, StoreError> {
        let from = late.unwrap_or(i64::MIN);
        if from >= until {
            return Ok(0);
        }
        let points = self.points(fold.from, from, until)?;
        if points.is_empty() {
            return Ok(0);
        }
        let mut kept = 0;
        for (start, sum) in self.sums(points.iter(), fold.into) {
            // What was folded before can't be taken apart to add a piece. So the one that knows more stays.
            // On the regular way there is at most a longer cell of the provider, which gave way to the finer ones all along.
            let known = if late.is_some() { self.known_of(start, fold.into)? } else { 0 };
            let is_better = sum.known > known || sum.known * 1000 >= fold.into;
            if is_better {
                self.write(start, fold.into, &sum)?;
            } else {
                kept += 1;
            }
        }
        let shift = self.at_of(0, fold.from);
        self.connection.prepare_cached("DELETE FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms >= ?3 AND at_ms < ?4")?.execute([
            self.series,
            fold.from / 1000,
            from.saturating_add(shift),
            until.saturating_add(shift),
        ])?;
        Ok(kept)
    }

    fn sums<'p>(&self, points: impl Iterator<Item = &'p Point>, step: i64) -> BTreeMap<i64, Sum> {
        let mut sums: BTreeMap<i64, Sum> = BTreeMap::new();
        for point in points {
            let sum = sums.entry(slot(point.from, step)).or_default();
            *sum = sum.with(point, self.is_count);
        }
        sums
    }

    /// In seconds. Zero if there is no such cell.
    fn known_of(&self, start: i64, step: i64) -> Result<i64, StoreError> {
        let mut query = self.connection.prepare_cached("SELECT known_sec FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms = ?3")?;
        Ok(query.query_row([self.series, step / 1000, self.at_of(start, step)], |row| row.get(0)).optional()?.unwrap_or(0))
    }

    fn write(&self, start: i64, step: i64, sum: &Sum) -> Result<(), StoreError> {
        let peak = sum.peak.filter(|_| !self.is_count);
        // A gauge can be measured twice within a minute.
        let known = sum.known.min(step / 1000);
        self.connection
            .prepare_cached(
                "INSERT INTO metric_point (series_id, step_sec, at_ms, value, peak, known_sec) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (series_id, step_sec, at_ms) DO UPDATE SET value = excluded.value, peak = excluded.peak, known_sec = excluded.known_sec",
            )?
            .execute(params![self.series, step / 1000, self.at_of(start, step), sum.value(self.is_count), peak, known])?;
        Ok(())
    }
}
