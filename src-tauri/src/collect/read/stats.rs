//! The statistics of the Edge Functions. All of them together are one place.

use serde_json::{Value, json};

use super::answer::{field, list, moment, number};
use super::items::{self, Cells, Sightings, labels};
use super::{Asked, Found, Unread};
use crate::contracts::ingest::{IngestItem, NodeKind};

/// The lengths a cell can have, the longest first
const STEPS_SEC: [u32; 5] = [3600, 1800, QUARTER_SEC, 300, 60];
/// The records don't know this one.
const QUARTER_SEC: u32 = 900;
const MINUTE_SEC: u32 = 60;

struct Row {
    at_ms: i64,
    requests: f64,
    server_errors: f64,
    client_errors: f64,
    average_ms: Option<f64>,
}

/// `Asked::cells` says the stretch of time that was asked about; how long the cells in it are is up to the provider.
pub fn functions(asked: &Asked<'_>, answers: &[Value]) -> Result<Found, Unread> {
    let stretch = asked.cells.ok_or(Unread::Shape("cells"))?;
    let mut rows = Vec::new();
    for answer in answers {
        for row in list(asked, answer, "rows")? {
            rows.push(row_of(asked, row)?);
        }
    }
    let known = asked.memory.get("stepSec").and_then(Value::as_u64).and_then(|step| u32::try_from(step).ok());
    let (step, longest_ms) = step_of(&rows, known)?;
    let memory = step.or(known).map_or(Value::Null, |step| json!({ "stepSec": step }));
    let mut seen = Sightings::default();
    let used: Vec<i64> = rows.iter().filter(|row| row.requests > 0.0).map(|row| row.at_ms).collect();
    if let Some((first, last)) = used.iter().min().zip(used.iter().max()) {
        seen.places.push(items::place(NodeKind::SupabaseEdgeFunctions, (*first, *last))?);
    }
    let map = items::topology(asked, false, seen)?;
    let cells = Cells::between(stretch.from_ms, stretch.to_ms(), step.unwrap_or(MINUTE_SEC));
    if !rows.is_empty() && !stretch.are_touched_by(rows.iter().map(|row| row.at_ms), longest_ms, asked.as_of_ms) {
        return Err(Unread::Elsewhere);
    }
    let mut found = vec![Some(map)];
    // Rows that don't show how long they last still tell what happened. As much after them as they could last stays unknown.
    found.extend(series_of(asked, &rows, cells, if step.is_some() { 0 } else { longest_ms })?);
    Ok(Found { items: found.into_iter().flatten().collect(), memory, ..Found::default() })
}

fn row_of(asked: &Asked<'_>, row: &Value) -> Result<Row, Unread> {
    let count = |name: &'static str| number(field(asked, row, name)).ok_or(Unread::Shape(name));
    Ok(Row {
        at_ms: moment(field(asked, row, "time")).ok_or(Unread::Shape("time"))?,
        requests: count("requests")?,
        server_errors: count("serverErrors")?,
        client_errors: count("clientErrors")?,
        average_ms: number(field(asked, row, "latencyAvg")),
    })
}

/// The specification doesn't say how long a cell is. Two rows show that it can't be longer than what lies between them. A
/// shorter one that was seen before raises a doubt as long as chance can explain the rows: two calls can both come on the full
/// hour, three hardly. Taking an hour for a minute would show an hour without requests, so in doubt it is None. The second
/// number is the longest a cell can be, in milliseconds.
fn step_of(rows: &[Row], known: Option<u32>) -> Result<(Option<u32>, i64), Unread> {
    let mut times: Vec<i64> = rows.iter().map(|row| row.at_ms).collect();
    times.sort_unstable();
    times.dedup();
    let fits = |step: &u32| {
        let step = i64::from(*step) * 1000;
        times.iter().all(|at| at.rem_euclid(step) == 0) && times.windows(2).all(|two| two[1] - two[0] >= step)
    };
    let longest = STEPS_SEC.into_iter().find(fits).ok_or(Unread::Shape("step"))?;
    let read = Some(longest).filter(|step| *step != QUARTER_SEC);
    let step = match (times.len(), known) {
        (0, known) => known,
        (1, None) => None,
        (1 | 2, Some(known)) if known < longest => None,
        _ => read,
    };
    Ok((step, i64::from(longest) * 1000))
}

fn series_of(asked: &Asked<'_>, rows: &[Row], cells: Cells, doubt_ms: i64) -> Result<Vec<Option<IngestItem>>, Unread> {
    let target = items::target(NodeKind::SupabaseEdgeFunctions, asked.alias);
    let sum = |of: fn(&Row) -> f64| {
        let mut total = cells.zeros();
        for row in rows {
            if let Some(cell) = cells.index_of(row.at_ms) {
                total[cell] += of(row);
            }
        }
        total
    };
    let has_row = |cell: usize| rows.iter().any(|row| cells.index_of(row.at_ms) == Some(cell));
    let is_doubtful = |at: i64| rows.iter().any(|row| (row.at_ms..row.at_ms + doubt_ms).contains(&at));
    let known: Vec<bool> = (0..cells.count).map(|cell| has_row(cell) || !is_doubtful(cells.start(cell))).collect();
    let count = |metric, values: &[f64]| {
        let values = values.iter().zip(&known).map(|(value, is_known)| is_known.then_some(*value)).collect();
        items::partly_counted(metric, target.clone(), cells, values)
    };
    // A function that is called more weighs more. What nobody timed has no weight.
    let timed = sum(|row| if row.average_ms.is_some() { row.requests } else { 0.0 });
    let weighted = sum(|row| row.average_ms.unwrap_or(0.0) * row.requests);
    let average = timed.iter().zip(&weighted).map(|(requests, sum)| (*requests > 0.0).then(|| (sum / requests).round())).collect();
    Ok(vec![
        count("http.requests", &sum(|row| row.requests))?,
        count("http.server_errors", &sum(|row| row.server_errors))?,
        count("http.client_errors", &sum(|row| row.client_errors))?,
        items::measured("http.latency_ms", target.clone(), labels(&[("stat", "avg")]), cells, average)?,
    ])
}

/// Whether any of the functions failed, which is when their log is worth a question
pub fn has_failures(found: &Found) -> bool {
    found.items.iter().any(
        |item| matches!(item, IngestItem::Metric(series) if series.metric == "http.server_errors" && series.values.iter().flatten().any(|value| *value > 0.0)),
    )
}
