//! Requests per place, without anybody saying who asked

use std::collections::BTreeSet;

use serde_json::Value;

use super::answer::{field, list, moment, number};
use super::items::{self, Cells, MINUTE_MS, Sightings, when_seen};
use super::{Asked, Found, Unread};
use crate::contracts::ingest::NodeKind;
use crate::store::Labels;

const PLACES: [(&str, NodeKind); 4] = [
    ("data_api", NodeKind::SupabaseDataApi),
    ("auth", NodeKind::SupabaseAuth),
    ("storage", NodeKind::SupabaseStorage),
    ("realtime", NodeKind::SupabaseRealtime),
];
const DAY_SEC: u32 = 86_400;
/// The next longer cell the provider knows
const LONGER_MS: i64 = 5 * MINUTE_MS;

/// One number for each place and cell. Cells without a request have no row.
pub fn counts(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let cells = asked.cells.ok_or(Unread::Shape("cells"))?;
    let rows = list(asked, answer, "rows")?;
    let times = rows.iter().map(|row| moment(field(asked, row, "time")).ok_or(Unread::Shape("time"))).collect::<Result<BTreeSet<_>, _>>()?;
    if times.iter().any(|at| at.rem_euclid(cells.step_ms()) != 0) {
        return Err(Unread::Shape("step"));
    }
    // The hour that was asked for begins up to a seam of the log before the cells do.
    if !times.is_empty() && !cells.are_touched_by(times.iter().copied(), cells.step_ms() + LONGER_MS, asked.as_of_ms) {
        return Err(Unread::Elsewhere);
    }
    let read = PLACES.into_iter().map(|(name, kind)| Ok((kind, of_place(asked, rows, name, cells)?))).collect::<Result<Vec<_>, _>>()?;
    if cells.step_sec == DAY_SEC { of_days(asked, cells, &read) } else { of_minutes(asked, cells, &read) }
}

fn of_place(asked: &Asked<'_>, rows: &[Value], name: &'static str, cells: Cells) -> Result<Vec<f64>, Unread> {
    let mut counts = cells.zeros();
    for row in rows {
        let count = number(field(asked, row, name)).ok_or(Unread::Shape(name))?;
        if let Some(cell) = moment(field(asked, row, "time")).and_then(|at| cells.index_of(at)) {
            counts[cell] += count;
        }
    }
    Ok(counts)
}

/// Only stands in until the log answers, which knows more. An hour is no look back.
fn of_minutes(asked: &Asked<'_>, cells: Cells, read: &[(NodeKind, Vec<f64>)]) -> Result<Found, Unread> {
    let mut seen = Sightings::default();
    let mut found = Vec::new();
    let split = |(kind, counts): &(NodeKind, Vec<f64>)| {
        let own = asked.own.among(&asked.collector.id, *kind, counts, cells);
        let real: Vec<f64> = counts.iter().zip(&own).map(|(count, own)| count - own).collect();
        (*kind, own, real)
    };
    let all: Vec<_> = read.iter().map(split).collect();
    let may_be_longer = may_be_longer(cells, all.iter().map(|(_, _, real)| real.as_slice()));
    for (kind, own, real) in all {
        if let Some(times) = when_seen(&real, cells) {
            seen.places.push(items::place(kind, times)?);
        }
        if may_be_longer {
            continue;
        }
        let target = items::target(kind, asked.alias);
        found.extend(items::counts("http.requests", target.clone(), Labels::new(), cells, &real)?);
        if own.iter().any(|count| *count > 0.0) {
            found.extend(items::counts("http.own_checks", target, Labels::new(), cells, &own)?);
        }
    }
    found.insert(0, items::topology(asked, false, seen)?);
    Ok(Found::of(found))
}

/// Cells of five minutes would look like one busy minute and four empty ones. Somebody who calls every five minutes looks the
/// same, so then it is only told who was used, and no number.
fn may_be_longer<'a>(cells: Cells, counts: impl Iterator<Item = &'a [f64]>) -> bool {
    let mut busy = counts.flat_map(|counts| (0..cells.count).filter(|cell| counts[*cell] > 0.0)).peekable();
    busy.peek().is_some() && busy.all(|cell| cells.start(cell).rem_euclid(LONGER_MS) == 0)
}

/// A daily sum doesn't say when on that day, so the places get the time of asking.
fn of_days(asked: &Asked<'_>, cells: Cells, read: &[(NodeKind, Vec<f64>)]) -> Result<Found, Unread> {
    let mut seen = Sightings::default();
    let mut total = cells.zeros();
    for (kind, counts) in read {
        let own = asked.own.on_days(&asked.collector.id, *kind, counts, cells);
        let real: Vec<f64> = counts.iter().zip(&own).map(|(count, own)| count - own).collect();
        if real.iter().any(|count| *count > 0.0) {
            seen.places.push(items::place(*kind, (asked.as_of_ms, asked.as_of_ms))?);
        }
        items::add(&mut total, &real);
    }
    let sums = items::counts("usage.daily_requests", items::group(asked.alias), Labels::new(), cells, &total)?;
    Ok(Found::of([Some(items::topology(asked, asked.is_whole, seen)?), sums].into_iter().flatten().collect()))
}
