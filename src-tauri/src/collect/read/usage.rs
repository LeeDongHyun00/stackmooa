//! Requests per place, without anybody saying who asked

use serde_json::Value;

use super::answer::{field, list, moment, number};
use super::items::{self, Cells, Sightings, when_seen};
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

/// One number for each place and cell. Cells without a request have no row.
pub fn counts(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let cells = asked.cells.ok_or(Unread::Shape("cells"))?;
    let rows = list(asked, answer, "rows")?;
    // Also the rows outside the cells: the newest ones still grow, but somebody was there.
    for row in rows {
        let at = moment(field(asked, row, "time")).ok_or(Unread::Shape("time"))?;
        if at.rem_euclid(cells.step_ms()) != 0 {
            return Err(Unread::Shape("step"));
        }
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
    for (kind, counts) in read {
        let own = own_of(asked, *kind, counts, cells);
        let real: Vec<f64> = counts.iter().zip(&own).map(|(count, own)| count - own).collect();
        if let Some(times) = when_seen(&real, cells) {
            seen.places.push(items::place(*kind, times)?);
        }
        let target = items::target(*kind, asked.alias);
        found.extend(items::counts("http.requests", target.clone(), Labels::new(), cells, &real)?);
        if own.iter().any(|count| *count > 0.0) {
            found.extend(items::counts("http.own_checks", target, Labels::new(), cells, &own)?);
        }
    }
    found.insert(0, items::topology(asked, false, seen)?);
    Ok(Found::of(found))
}

fn own_of(asked: &Asked<'_>, kind: NodeKind, counts: &[f64], cells: Cells) -> Vec<f64> {
    let mut own = cells.zeros();
    asked.own.among(&asked.collector.id, kind, counts, cells).iter().for_each(|one| own[one.cell] += 1.0);
    own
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
