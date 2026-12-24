//! Finding the cells of a metric. One moment can be covered by several rows of different length; only the finest may count.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, params};

use super::StoreError;
use super::convert::{DAY, HOUR, MINUTE, from_json};
use super::snapshot::Snapshot;
use super::vocabulary::Kind;

/// The cells the usual value is made of.
pub const USUAL_STEP: i64 = 30 * MINUTE;
const FIVE_MINUTES: i64 = 5 * MINUTE;
const STEPS: [i64; 5] = [MINUTE, FIVE_MINUTES, USUAL_STEP, HOUR, DAY];

/// The labels that divide a metric, for example `sqlstate`.
pub type Labels = BTreeMap<String, String>;

/// One stretch of time with a value. A count was counted from `from` to `to`, a gauge was measured at `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub from: i64,
    pub to: i64,
    pub step: i64,
    pub value: f64,
}

/// A series and its number in every place that has it. Later places win.
pub struct Series {
    dims: Labels,
    places: Vec<(usize, i64)>,
}

/// The series a question is about.
pub struct Asked<'a> {
    series: Vec<&'a Series>,
    is_count: bool,
}

/// The series that say up to where something was read. For counts that is the one without labels: a label that isn't there means zero.
pub fn whole<'a>(all: &'a [Series], kind: &Kind, dims: &Labels) -> Asked<'a> {
    if !kind.is_count {
        return part(all, kind, dims);
    }
    Asked { series: all.iter().filter(|series| series.dims.is_empty()).collect(), is_count: true }
}

/// The series that carry these labels. A label that splits the whole has to be asked for.
pub fn part<'a>(all: &'a [Series], kind: &Kind, dims: &Labels) -> Asked<'a> {
    let has_all = |series: &Series| dims.iter().all(|(name, value)| series.dims.get(name) == Some(value));
    let has_no_split = |series: &Series| kind.splits.iter().all(|name| dims.contains_key(name) || !series.dims.contains_key(name));
    Asked { series: all.iter().filter(|series| has_all(series) && has_no_split(series)).collect(), is_count: kind.is_count }
}

pub fn labelled<'a>(all: &'a [Series], kind: &Kind, dims: &Labels) -> Asked<'a> {
    if dims.is_empty() { whole(all, kind, dims) } else { part(all, kind, dims) }
}

pub fn length(cells: &[Cell]) -> i64 {
    cells.iter().map(|cell| cell.step).sum()
}

fn slot(time: i64, step: i64) -> i64 {
    time.div_euclid(step) * step
}

impl Snapshot<'_> {
    pub(super) fn series(&self, service: &str, metric: &str, target: &str) -> Result<Vec<Series>, StoreError> {
        let mut found: BTreeMap<String, Vec<(usize, i64)>> = BTreeMap::new();
        for (place, connection) in self.places().enumerate() {
            let mut query = connection.prepare_cached("SELECT dims_json, id FROM metric_series WHERE service_id = ?1 AND metric = ?2 AND target_id = ?3")?;
            let mut rows = query.query([service, metric, target])?;
            while let Some(row) = rows.next()? {
                found.entry(row.get(0)?).or_default().push((place, row.get(1)?));
            }
        }
        found.into_iter().map(|(dims, places)| Ok(Series { dims: from_json(&dims)?, places })).collect()
    }

    /// The newest cell that ends no later than `now`.
    pub(super) fn newest(&self, asked: &Asked<'_>, now: i64) -> Result<Option<Cell>, StoreError> {
        let mut last: Option<(i64, i64)> = None;
        for (place, id) in asked.series.iter().flat_map(|series| &series.places) {
            for step in STEPS {
                let to_end = if asked.is_count { step } else { 0 };
                let mut query =
                    self.place(*place)?.prepare_cached("SELECT max(at_ms) FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms <= ?3")?;
                let at: Option<i64> = query.query_row(params![id, step / 1000, now.saturating_sub(to_end)], |row| row.get(0))?;
                last = last.max(at.map(|at| (at + to_end, step)));
            }
        }
        let Some((end, step)) = last else { return Ok(None) };
        // The last cell may give way to finer ones inside it, so look at a little more than that cell.
        let near = self.cells(asked, end.saturating_sub(2 * step), now)?;
        if let Some(cell) = near.last() {
            return Ok(Some(*cell));
        }
        Ok(self.cells(asked, i64::MIN, now)?.last().copied())
    }

    /// The time of the last row above zero before a moment.
    pub(super) fn last_above_zero(&self, asked: &Asked<'_>, before: i64) -> Result<Option<i64>, StoreError> {
        let mut last = None;
        for (place, id) in asked.series.iter().flat_map(|series| &series.places) {
            for step in STEPS {
                let mut query = self.place(*place)?.prepare_cached(
                    "SELECT at_ms FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms < ?3 AND value > 0 ORDER BY at_ms DESC LIMIT 1",
                )?;
                last = last.max(query.query_row(params![id, step / 1000, before], |row| row.get(0)).optional()?);
            }
        }
        Ok(last)
    }

    /// The cells that lie wholly between two moments, in order of their end. Where cells overlap only the finer ones are left.
    pub(super) fn cells(&self, asked: &Asked<'_>, from: i64, to: i64) -> Result<Vec<Cell>, StoreError> {
        let mut result = Vec::new();
        for series in &asked.series {
            let alone = Asked { series: vec![series], is_count: asked.is_count };
            let rows = self.rows(&alone, &STEPS, from, to)?;
            let hidden = self.hidden(&alone, &rows)?;
            result.extend(rows.into_iter().filter(|cell| !hidden.contains(&(cell.step, slot(cell.from, cell.step)))));
        }
        result.sort_by_key(|cell| cell.to);
        Ok(result)
    }

    /// The slots of longer cells that give way because finer cells lie inside them, also those outside the span that was asked for.
    fn hidden(&self, asked: &Asked<'_>, rows: &[Cell]) -> Result<BTreeSet<(i64, i64)>, StoreError> {
        let longer = || rows.iter().filter(|cell| cell.step > MINUTE).map(|cell| (cell.from, cell.step.max(HOUR)));
        let first = longer().map(|(from, step)| slot(from, step)).min();
        let last = longer().map(|(from, step)| slot(from, step) + step).max();
        let (Some(first), Some(last)) = (first, last) else { return Ok(BTreeSet::new()) };
        // A finer cell that begins inside the last slot ends at most an hour after it.
        let around = self.rows(asked, &STEPS, first, last + HOUR)?;
        let covered = |finer: &[i64], step: i64| -> BTreeSet<(i64, i64)> {
            around.iter().filter(|cell| finer.contains(&cell.step)).map(|cell| (step, slot(cell.from, step))).collect()
        };
        let hours = covered(&[MINUTE, FIVE_MINUTES], HOUR);
        // Half hours are a copy for the usual value: they also give way to an hour that counts itself.
        let counting = around.iter().filter(|cell| cell.step == HOUR).map(|cell| slot(cell.from, HOUR)).filter(|hour| !hours.contains(&(HOUR, *hour)));
        let halves = counting.flat_map(|hour| [(USUAL_STEP, hour), (USUAL_STEP, hour + USUAL_STEP)]);
        Ok(covered(&[MINUTE], FIVE_MINUTES)
            .into_iter()
            .chain(covered(&[MINUTE, FIVE_MINUTES], USUAL_STEP))
            .chain(halves)
            .chain(covered(&[MINUTE, FIVE_MINUTES, USUAL_STEP, HOUR], DAY))
            .chain(hours.clone())
            .collect())
    }

    /// The rows as they are, in order of their end. A row in memory wins over the same row on disk.
    pub(super) fn rows(&self, asked: &Asked<'_>, steps: &[i64], from: i64, to: i64) -> Result<Vec<Cell>, StoreError> {
        let mut result = Vec::new();
        for series in &asked.series {
            let mut merged = BTreeMap::new();
            for (place, id) in &series.places {
                for step in steps {
                    let (low, high) = if asked.is_count { (from, to.saturating_sub(*step)) } else { (from.saturating_add(*step), to) };
                    read_rows(self.place(*place)?, (*id, *step), (low, high), &mut merged)?;
                }
            }
            result.extend(merged.into_iter().map(|((step, at), value)| {
                let from = if asked.is_count { at } else { at - step };
                Cell { from, to: from + step, step, value }
            }));
        }
        result.sort_by_key(|cell| cell.to);
        Ok(result)
    }
}

/// Puts the values of one series and step under (step, time).
fn read_rows(connection: &Connection, (id, step): (i64, i64), (low, high): (i64, i64), into: &mut BTreeMap<(i64, i64), f64>) -> Result<(), StoreError> {
    let mut query = connection.prepare_cached("SELECT at_ms, value FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms BETWEEN ?3 AND ?4")?;
    let mut rows = query.query(params![id, step / 1000, low, high])?;
    while let Some(row) = rows.next()? {
        into.insert((step, row.get(0)?), row.get(1)?);
    }
    Ok(())
}
