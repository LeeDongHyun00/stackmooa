//! Making longer cells out of shorter ones: a minute is kept for 48 hours, five minutes for 14 days, an hour for 90 days.
//!
//! The finer cells go in the same transaction that writes the longer one, so nothing is ever counted twice or lost.
//! Half hours are an extra copy for the usual value. They are made as soon as a half hour is over.
//!
//! A longer cell doesn't remember which minutes it is made of. So what comes days late can't be added to it: whoever knows more counts.
//! For that not to depend on how the late values were cut into batches, nothing is folded until a day has passed without any.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::StoreError;
use super::cells::{Cell, FIVE_MINUTES, USUAL_STEP, slot, survivors};
use super::convert::{DAY, HOUR, MINUTE, from_json, json_of};

const KEEP_MINUTES: i64 = 2 * DAY;
const KEEP_FIVE_MINUTES: i64 = 14 * DAY;
/// Late values are folded once none has come for this long.
const QUIET: i64 = DAY;
/// Or once they have been coming for this long.
const LONGEST_WAIT: i64 = 7 * DAY;
/// After a long break a week is caught up at a time, so that others get their turn in between.
const AT_ONCE: i64 = 7 * DAY;
/// How far a series is. Followed by its number.
pub(super) const CONDENSED: &str = "records.condensed.";

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Progress {
    /// Up to here the half hours were made.
    to: i64,
    /// What was old enough at this moment was folded. Behind `to` only while late values wait.
    folded: i64,
    late: Option<Late>,
}

/// When values came for a time whose finer cells are already gone.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Late {
    first: i64,
    last: i64,
}

impl Late {
    fn waits(&self, now: i64) -> bool {
        !self.is_quiet(now) && now.saturating_sub(self.first) < LONGEST_WAIT
    }

    /// While tidying goes on, values come that are a little newer than its `now`. Only a clock that was set back makes them much newer.
    fn is_quiet(&self, now: i64) -> bool {
        now.saturating_sub(self.last).saturating_abs() >= QUIET
    }
}

/// Cells that end no later than this were already made into longer ones.
#[derive(Debug, Clone, Copy)]
pub(super) struct Folded {
    pub minutes: i64,
    pub five_minutes: i64,
}

impl Folded {
    pub const NOTHING: Self = Self { minutes: i64::MIN, five_minutes: i64::MIN };

    fn at(condensed_to: i64) -> Self {
        Self {
            minutes: slot(condensed_to.saturating_sub(KEEP_MINUTES), FIVE_MINUTES),
            five_minutes: slot(condensed_to.saturating_sub(KEEP_FIVE_MINUTES), HOUR),
        }
    }

    pub fn of(connection: &Connection, series: i64) -> Result<Self, StoreError> {
        Ok(progress(connection, series)?.map_or(Self::NOTHING, |progress| Self::at(progress.folded)))
    }

    /// Whether a longer cell counts although there are finer ones inside it.
    ///
    /// It does if they know less than 80 % of it: a few minutes seen live must not hide the hour they are part of.
    /// It also does if they miss anything at all and the longer one counted more: what they don't have may be the failures.
    pub fn outknows(&self, long: &Cell, finer: &Finer, is_count: bool) -> bool {
        let is_missing_some = finer.known < long.known;
        finer.known * 5 < long.known * 4 || is_missing_some && (self.was_made_of_finer(long) || is_count && long.value > finer.sum)
    }

    /// Where the finer cells were folded, or if the cell has gaps, which only condensing makes, those that are there now came late.
    fn was_made_of_finer(&self, long: &Cell) -> bool {
        long.known < long.step || long.to <= if long.step == FIVE_MINUTES { self.minutes } else { self.five_minutes }
    }
}

/// What the cells inside a longer one know together.
#[derive(Debug, Clone, Copy, Default)]
pub struct Finer {
    pub known: i64,
    /// Means something only for a count.
    pub sum: f64,
}

/// None if it was never condensed.
fn progress(connection: &Connection, series: i64) -> Result<Option<Progress>, StoreError> {
    let mut query = connection.prepare_cached("SELECT value_json FROM setting WHERE name = ?1 || ?2")?;
    let text: Option<String> = query.query_row(params![CONDENSED, series], |row| row.get(0)).optional()?;
    text.map(|text| from_json(&text)).transpose()
}

/// What several cells are together.
#[derive(Clone, Copy, Default)]
struct Sum {
    /// Of a gauge every value times the time it stands for.
    total: f64,
    peak: Option<f64>,
    known: i64,
}

impl Sum {
    fn with(self, cell: &Cell, is_count: bool) -> Self {
        #[expect(clippy::cast_precision_loss, reason = "a cell is at most a day long")]
        let weight = if is_count { 1.0 } else { cell.known as f64 };
        let peak = cell.peak.unwrap_or(cell.value);
        Self { total: self.total + cell.value * weight, peak: Some(self.peak.map_or(peak, |other| other.max(peak))), known: self.known + cell.known }
    }

    fn value(&self, is_count: bool) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "a cell is at most a day long")]
        if is_count { self.total } else { self.total / self.known as f64 }
    }
}

/// One series and how its times are meant.
#[derive(Clone, Copy)]
pub(super) struct Condensing<'a> {
    pub connection: &'a Connection,
    pub series: i64,
    pub is_count: bool,
}

impl Condensing<'_> {
    /// Condenses one piece of time. The caller has opened a transaction and calls again until this says that nothing is left.
    pub fn go_on(&self, now: i64) -> Result<bool, StoreError> {
        let before = progress(self.connection, self.series)?;
        let Some(start) = before.map_or_else(|| self.oldest(), |before| Ok(Some(before.to)))? else { return Ok(false) };
        // If the clock was ahead, this goes back with it. Otherwise everything new would pass for late.
        let to = now.min(start.saturating_add(AT_ONCE));
        self.write_halves(slot(start, USUAL_STEP), slot(to, USUAL_STEP))?;

        let done = before.map(|before| before.folded.min(now));
        if let Some(before) = before.filter(|before| before.late.is_some_and(|late| late.waits(now))) {
            self.save(Progress { to, folded: before.folded.min(now), ..before })?;
            return Ok(to < now);
        }
        let (folded, until) = (done.map_or(Folded::NOTHING, Folded::at), Folded::at(to));
        // Late values can lie anywhere before.
        let from = if before.is_some_and(|before| before.late.is_none()) { folded } else { Folded::NOTHING };
        let mut kept = self.fold(MINUTE, FIVE_MINUTES, (from.minutes, until.minutes), &folded)?;
        kept += self.fold(FIVE_MINUTES, HOUR, (from.five_minutes, until.five_minutes), &folded)?;
        if kept > 0 {
            log::warn!("{kept} condensed cells were kept, because they know more than what came late");
        }
        self.save(Progress { to, folded: to, late: None })?;
        Ok(to < now)
    }

    /// New cells came. Where a half hour is over already it is made anew, and what came too late to be condensed is noted.
    pub fn came(&self, starts: impl Iterator<Item = i64>, now: i64) -> Result<(), StoreError> {
        let Some(before) = progress(self.connection, self.series)? else { return Ok(()) };
        // A batch can be a little older than the last condensing. Only if it is much older the clock was ahead.
        let at_most = |time: i64| if time.saturating_sub(now) < DAY { time } else { now };
        let condensed_to = at_most(before.to);
        let is_over = |half: &i64| half + USUAL_STEP <= condensed_to;
        let halves: BTreeSet<i64> = starts.map(|start| slot(start, USUAL_STEP)).filter(is_over).collect();
        for half in &halves {
            self.write_halves(*half, half + USUAL_STEP)?;
        }
        if halves.first().is_some_and(|half| *half < Folded::at(at_most(before.folded)).minutes) {
            let first = before.late.filter(|late| !late.is_quiet(now)).map_or(now, |late| late.first);
            self.save(Progress { late: Some(Late { first, last: now }), ..before })?;
        }
        Ok(())
    }

    fn save(&self, progress: Progress) -> Result<(), StoreError> {
        self.connection
            .prepare_cached("INSERT INTO setting (name, value_json) VALUES (?1 || ?2, ?3) ON CONFLICT (name) DO UPDATE SET value_json = excluded.value_json")?
            .execute(params![CONDENSED, self.series, json_of(&progress)?])?;
        Ok(())
    }

    fn oldest(&self) -> Result<Option<i64>, StoreError> {
        let mut oldest: Option<i64> = None;
        for step in [MINUTE, FIVE_MINUTES] {
            let mut query = self.connection.prepare_cached("SELECT min(at_ms) FROM metric_point WHERE series_id = ?1 AND step_sec = ?2")?;
            let at: Option<i64> = query.query_row([self.series, step / 1000], |row| row.get(0))?;
            oldest = oldest.into_iter().chain(at.map(|at| at - self.at_of(0, step))).min();
        }
        Ok(oldest)
    }

    fn at_of(&self, start: i64, step: i64) -> i64 {
        if self.is_count { start } else { start + step }
    }

    /// The cells that begin in [from, to).
    fn cells(&self, step: i64, from: i64, to: i64) -> Result<Vec<Cell>, StoreError> {
        let mut query = self.connection.prepare_cached(
            "SELECT at_ms, value, peak, known_sec FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms >= ?3 AND at_ms < ?4 ORDER BY at_ms",
        )?;
        let shift = self.at_of(0, step);
        let rows = query.query_map([self.series, step / 1000, from.saturating_add(shift), to.saturating_add(shift)], |row| {
            let from = row.get::<_, i64>(0)? - shift;
            Ok(Cell { from, to: from + step, step, value: row.get(1)?, peak: row.get(2)?, known: row.get::<_, i64>(3)? * 1000 })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Half hours of which at least 80 % was read. One that exists stays unless the new one knows at least as much.
    fn write_halves(&self, from: i64, to: i64) -> Result<(), StoreError> {
        if from >= to {
            return Ok(());
        }
        let folded = Folded::of(self.connection, self.series)?;
        let mut around = Vec::new();
        for step in [MINUTE, FIVE_MINUTES, HOUR] {
            around.extend(self.cells(step, slot(from, HOUR), slot(to - 1, HOUR) + HOUR)?);
        }
        // An hour the provider told doesn't take away the half that was read minute by minute.
        around.retain(|cell| cell.step < HOUR || folded.was_made_of_finer(cell));
        let finer = survivors(around, &folded, self.is_count).into_iter();
        let finer: Vec<Cell> = finer.filter(|cell| cell.step < USUAL_STEP && (from..to).contains(&cell.from)).collect();
        for (start, sum) in self.sums(&finer, USUAL_STEP) {
            let known = self.cells(USUAL_STEP, start, start + 1)?.first().map_or(0, |half| half.known);
            if sum.known * 5 >= USUAL_STEP * 4 && sum.known >= known {
                self.write(start, USUAL_STEP, &sum)?;
            }
        }
        Ok(())
    }

    /// Replaces the shorter cells that begin in a span by longer ones. Returns how many longer cells were kept because they know more.
    fn fold(&self, step: i64, into: i64, (from, until): (i64, i64), done: &Folded) -> Result<usize, StoreError> {
        if from >= until {
            return Ok(0);
        }
        let cells = self.cells(step, from, until)?;
        if cells.is_empty() {
            return Ok(0);
        }
        let mut kept = 0;
        for (start, sum) in self.sums(&cells, into) {
            let finer = Finer { known: sum.known.min(into), sum: sum.total };
            if self.cells(into, start, start + into)?.iter().any(|long| done.outknows(long, &finer, self.is_count)) {
                kept += 1;
            } else {
                self.write(start, into, &sum)?;
            }
        }
        let shift = self.at_of(0, step);
        self.connection.prepare_cached("DELETE FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms >= ?3 AND at_ms < ?4")?.execute(params![
            self.series,
            step / 1000,
            from.saturating_add(shift),
            until.saturating_add(shift)
        ])?;
        Ok(kept)
    }

    fn sums(&self, cells: &[Cell], step: i64) -> BTreeMap<i64, Sum> {
        let mut sums: BTreeMap<i64, Sum> = BTreeMap::new();
        for cell in cells {
            let sum = sums.entry(slot(cell.from, step)).or_default();
            *sum = sum.with(cell, self.is_count);
        }
        sums
    }

    fn write(&self, start: i64, step: i64, sum: &Sum) -> Result<(), StoreError> {
        // A gauge can be measured twice within a minute.
        let known = sum.known.min(step) / 1000;
        self.connection
            .prepare_cached(
                "INSERT INTO metric_point (series_id, step_sec, at_ms, value, peak, known_sec) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (series_id, step_sec, at_ms) DO UPDATE SET value = excluded.value, peak = excluded.peak, known_sec = excluded.known_sec",
            )?
            .execute(params![self.series, step / 1000, self.at_of(start, step), sum.value(self.is_count), sum.peak, known])?;
        Ok(())
    }
}
