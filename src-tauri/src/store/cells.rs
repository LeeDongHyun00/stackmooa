//! Finding the cells of a metric. One moment can be covered by several rows of different length; only the finest may count.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use rusqlite::{Connection, OptionalExtension, params};

use super::StoreError;
use super::condense::{Finer, Folded};
use super::convert::{DAY, HOUR, MINUTE, from_json};
use super::snapshot::Snapshot;
use super::vocabulary::Kind;

/// The cells the usual value is made of.
pub const USUAL_STEP: i64 = 30 * MINUTE;
pub const FIVE_MINUTES: i64 = 5 * MINUTE;
/// Every length a cell can have.
pub const STEPS: [i64; 5] = [MINUTE, FIVE_MINUTES, USUAL_STEP, HOUR, DAY];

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

/// Which file or memory, and the number of the series there.
type Place = (usize, i64);
/// Service, metric and target.
type SeriesOf = (String, String, String);
/// The series that are asked about, and the moment.
type NewestAt = (Vec<Place>, i64);
/// One series, the first and the number of the lengths, and the two moments.
type RowsOf = (Vec<Place>, Option<i64>, usize, i64, i64);

/// A series and its number in every place that has it. Later places win.
pub struct Series {
    dims: Labels,
    places: Vec<Place>,
}

/// What was asked before of the same snapshot. One judgement asks for the same few series hundreds of times, and a snapshot never changes.
#[derive(Default)]
pub struct Known {
    series: RefCell<HashMap<SeriesOf, Rc<[Series]>>>,
    newest: RefCell<HashMap<NewestAt, Option<Cell>>>,
    rows: RefCell<HashMap<RowsOf, Rc<[Cell]>>>,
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

pub fn every<'a>(all: &'a [Series], kind: &Kind) -> Asked<'a> {
    Asked { series: all.iter().collect(), is_count: kind.is_count }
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
    pub(super) fn series(&self, service: &str, metric: &str, target: &str) -> Result<Rc<[Series]>, StoreError> {
        let key = (service.to_owned(), metric.to_owned(), target.to_owned());
        if let Some(known) = self.known.series.borrow().get(&key) {
            return Ok(Rc::clone(known));
        }
        let found: Rc<[Series]> = self.find_series(service, metric, target)?.into();
        self.known.series.borrow_mut().insert(key, Rc::clone(&found));
        Ok(found)
    }

    fn find_series(&self, service: &str, metric: &str, target: &str) -> Result<Vec<Series>, StoreError> {
        let mut found: BTreeMap<String, Vec<Place>> = BTreeMap::new();
        for (place, connection) in self.places().enumerate() {
            let mut query = connection.prepare_cached("SELECT dims_json, id FROM metric_series WHERE service_id = ?1 AND metric = ?2 AND target_id = ?3")?;
            let mut rows = query.query([service, metric, target])?;
            while let Some(row) = rows.next()? {
                found.entry(row.get(0)?).or_default().push((place, row.get(1)?));
            }
        }
        found.into_iter().map(|(dims, places)| Ok(Series { dims: from_json(&dims)?, places })).collect()
    }

    /// The newest cell that ends no later than `now`. Of several that end together the finest: it says how finely was read.
    pub(super) fn newest(&self, asked: &Asked<'_>, now: i64) -> Result<Option<Cell>, StoreError> {
        // The number of a series also says whether it is a count.
        let key = (asked.series.iter().flat_map(|series| series.places.clone()).collect(), now);
        if let Some(known) = self.known.newest.borrow().get(&key) {
            return Ok(*known);
        }
        let found = self.find_newest(asked, now)?;
        self.known.newest.borrow_mut().insert(key, found);
        Ok(found)
    }

    fn find_newest(&self, asked: &Asked<'_>, now: i64) -> Result<Option<Cell>, StoreError> {
        let mut last: Option<(i64, Reverse<i64>)> = None;
        for (place, id) in asked.series.iter().flat_map(|series| &series.places) {
            for step in STEPS {
                let to_end = if asked.is_count { step } else { 0 };
                let mut query =
                    self.place(*place)?.prepare_cached("SELECT max(at_ms) FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms <= ?3")?;
                let at: Option<i64> = query.query_row(params![id, step / 1000, now.saturating_sub(to_end)], |row| row.get(0))?;
                last = last.max(at.map(|at| (at + to_end, Reverse(step))));
            }
        }
        let Some((end, Reverse(step))) = last else { return Ok(None) };
        Ok(self.rows(asked, &[step], end - step, end)?.last().copied())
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
    /// A longer cell that sticks out can't be cut, so it takes nothing away from the finer ones inside either.
    pub(super) fn cells(&self, asked: &Asked<'_>, from: i64, to: i64) -> Result<Vec<Cell>, StoreError> {
        let mut result = Vec::new();
        for series in &asked.series {
            let rows = self.rows(&Asked { series: vec![series], is_count: asked.is_count }, &STEPS, from, to)?;
            // Cells of one length are the usual case.
            let is_mixed = rows.windows(2).any(|pair| matches!(pair, [one, next] if one.step != next.step));
            result.extend(if is_mixed { survivors(rows, &self.folded(series)?, asked.is_count) } else { rows });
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
            let key = (series.places.clone(), steps.first().copied(), steps.len(), from, to);
            if let Some(known) = self.known.rows.borrow().get(&key) {
                result.extend_from_slice(known);
                continue;
            }
            let found = self.find_rows(series, asked.is_count, steps, (from, to))?;
            result.extend_from_slice(&found);
            self.known.rows.borrow_mut().insert(key, found.into());
        }
        result.sort_by_key(|cell| cell.to);
        Ok(result)
    }

    fn find_rows(&self, series: &Series, is_count: bool, steps: &[i64], (from, to): (i64, i64)) -> Result<Vec<Cell>, StoreError> {
        let mut merged = BTreeMap::new();
        for (place, id) in &series.places {
            for step in steps {
                let (low, high) = if is_count { (from, to.saturating_sub(*step)) } else { (from.saturating_add(*step), to) };
                read_rows(self.place(*place)?, (*id, *step), (low, high), &mut merged)?;
            }
        }
        let cell = |((step, at), Row { value, peak, known }): ((i64, i64), Row)| {
            let from = if is_count { at } else { at - step };
            Cell { from, to: from + step, step, value, peak, known }
        };
        Ok(merged.into_iter().map(cell).collect())
    }
}

/// Of cells that overlap those that count: the finer ones, unless the longer one knows clearly more (`Folded::outknows`).
pub fn survivors(cells: Vec<Cell>, folded: &Folded, is_count: bool) -> Vec<Cell> {
    let of = |step: i64| cells.iter().filter(move |cell| cell.step == step).copied().collect::<Vec<_>>();
    let climb = |finer: Vec<Cell>, longer: Vec<Cell>, step: i64| -> Vec<Cell> {
        let mut inside: BTreeMap<i64, Finer> = BTreeMap::new();
        for cell in &finer {
            let all = inside.entry(slot(cell.from, step)).or_default();
            *all = Finer { known: (all.known + cell.known).min(step), sum: all.sum + cell.value };
        }
        let counts = |long: &Cell| inside.get(&slot(long.from, step)).is_none_or(|finer| folded.outknows(long, finer, is_count));
        let longer: Vec<Cell> = longer.into_iter().filter(counts).collect();
        let taken: BTreeSet<i64> = longer.iter().map(|long| slot(long.from, step)).collect();
        finer.into_iter().filter(|cell| !taken.contains(&slot(cell.from, step))).chain(longer).collect()
    };
    let to_hour = climb(climb(of(MINUTE), of(FIVE_MINUTES), FIVE_MINUTES), of(HOUR), HOUR);
    // Half hours are a copy for the usual value: they give way to an hour, whatever they know.
    let hours: BTreeSet<i64> = to_hour.iter().filter(|cell| cell.step == HOUR).map(|cell| slot(cell.from, HOUR)).collect();
    let halves = of(USUAL_STEP).into_iter().filter(|half| !hours.contains(&slot(half.from, HOUR))).collect();
    let mut result = climb(climb(to_hour, halves, USUAL_STEP), of(DAY), DAY);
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
