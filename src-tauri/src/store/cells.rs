//! Finding the cells of a metric. One moment can be covered by several rows of different length; only the finest may count.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, params};

use super::StoreError;
use super::condense::Folded;
use super::convert::{DAY, HOUR, MINUTE, from_json};
use super::snapshot::Snapshot;
use super::vocabulary::Kind;

/// The cells the usual value is made of.
pub const USUAL_STEP: i64 = 30 * MINUTE;
pub const FIVE_MINUTES: i64 = 5 * MINUTE;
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
    /// The highest value of the cells it was made of. Only a condensed cell has one.
    pub peak: Option<f64>,
    /// How much of it was really read.
    pub known: i64,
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

/// How much time was really read.
pub fn length(cells: &[Cell]) -> i64 {
    cells.iter().map(|cell| cell.known).sum()
}

pub fn slot(time: i64, step: i64) -> i64 {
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

    /// The cells that lie wholly between two moments, in order of their end. Where cells overlap only one kind is left.
    pub(super) fn cells(&self, asked: &Asked<'_>, from: i64, to: i64) -> Result<Vec<Cell>, StoreError> {
        let mut result = Vec::new();
        for series in &asked.series {
            let alone = Asked { series: vec![series], is_count: asked.is_count };
            let rows = self.rows(&alone, &STEPS, from, to)?;
            let folded = self.folded(series)?;
            // Minutes that nothing longer can lie over are the usual case.
            let Some((first, last)) = around(&rows, from, &folded) else {
                result.extend(rows);
                continue;
            };
            let all = survivors(self.rows(&alone, &STEPS, first, last)?, &folded);
            result.extend(all.into_iter().filter(|cell| cell.from >= from && cell.to <= to));
        }
        result.sort_by_key(|cell| cell.to);
        Ok(result)
    }

    /// Only the disk is ever condensed.
    fn folded(&self, series: &Series) -> Result<Folded, StoreError> {
        let on_disk = series.places.iter().find(|(place, _)| *place == 0);
        on_disk.map_or(Ok(Folded::NOTHING), |(place, id)| Folded::of(self.place(*place)?, *id))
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
            result.extend(merged.into_iter().map(|((step, at), Row { value, peak, known })| {
                let from = if asked.is_count { at } else { at - step };
                Cell { from, to: from + step, step, value, peak, known }
            }));
        }
        result.sort_by_key(|cell| cell.to);
        Ok(result)
    }
}

/// The span to look at to know which of these cells count, at least their own. None if nothing can overlap.
fn around(rows: &[Cell], from: i64, folded: &Folded) -> Option<(i64, i64)> {
    // Late minutes can give way to an hour that begins before them.
    let whole = |cell: &Cell| if cell.step > MINUTE { cell.step.max(HOUR) } else { HOUR };
    let overlapping = || rows.iter().filter(|cell| cell.step > MINUTE || from < folded.minutes);
    let first = overlapping().map(|cell| slot(cell.from, whole(cell))).min()?;
    // A cell that begins inside the last slot can end as long after it.
    let last = overlapping().map(|cell| slot(cell.from, whole(cell)) + 2 * whole(cell)).max()?;
    let all_from = rows.iter().map(|cell| cell.from).min()?;
    let all_to = rows.last()?.to;
    Some((first.min(all_from), last.max(all_to)))
}

/// Of cells that overlap those that count. The finer ones, unless they are late and know less than the longer one.
pub fn survivors(cells: Vec<Cell>, folded: &Folded) -> Vec<Cell> {
    let of = |step: i64| cells.iter().filter(move |cell| cell.step == step);
    let known_by_slot = |finer: &[&Cell], step: i64| {
        let mut known: BTreeMap<i64, i64> = BTreeMap::new();
        for cell in finer {
            *known.entry(slot(cell.from, step)).or_default() += cell.known;
        }
        known
    };
    let resolve = |finer: Vec<&'_ Cell>, step: i64| -> Vec<Cell> {
        let known = known_by_slot(&finer, step);
        let counts = |long: &&Cell| known.get(&slot(long.from, step)).is_none_or(|known| folded.outknows(long, (*known).min(step)));
        let longer: Vec<&Cell> = of(step).filter(counts).collect();
        let taken: BTreeSet<i64> = longer.iter().map(|long| slot(long.from, step)).collect();
        finer.into_iter().filter(|cell| !taken.contains(&slot(cell.from, step))).chain(longer).copied().collect()
    };
    let to_five = resolve(of(MINUTE).collect(), FIVE_MINUTES);
    let to_hour = resolve(to_five.iter().collect(), HOUR);
    let covered = |step: i64, finer: &[Cell]| -> BTreeSet<i64> { finer.iter().map(|cell| slot(cell.from, step)).collect() };
    // Half hours are a copy for the usual value: they also give way to an hour.
    let (half_taken, hours) = (covered(USUAL_STEP, &to_hour), covered(HOUR, &to_hour.iter().copied().filter(|cell| cell.step == HOUR).collect::<Vec<_>>()));
    let halves = of(USUAL_STEP).filter(|half| !half_taken.contains(&slot(half.from, USUAL_STEP)) && !hours.contains(&slot(half.from, HOUR)));
    let mut result: Vec<Cell> = halves.copied().chain(to_hour).collect();
    let days = covered(DAY, &result);
    result.extend(of(DAY).filter(|day| !days.contains(&slot(day.from, DAY))));
    result.sort_by_key(|cell| cell.to);
    result
}

struct Row {
    value: f64,
    peak: Option<f64>,
    known: i64,
}

/// Puts the values of one series and step under (step, time).
fn read_rows(connection: &Connection, (id, step): (i64, i64), (low, high): (i64, i64), into: &mut BTreeMap<(i64, i64), Row>) -> Result<(), StoreError> {
    let mut query = connection
        .prepare_cached("SELECT at_ms, value, peak, known_sec FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms BETWEEN ?3 AND ?4")?;
    let mut rows = query.query(params![id, step / 1000, low, high])?;
    while let Some(row) = rows.next()? {
        into.insert((step, row.get(0)?), Row { value: row.get(1)?, peak: row.get(2)?, known: row.get::<_, i64>(3)? * 1000 });
    }
    Ok(())
}
