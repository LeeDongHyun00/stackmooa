//! The log of the gateway: who asked, how it went and how long it took. The same as `fromGatewayLog` in scripts/stage1/lib/from-provider.ts.

use serde_json::Value;

use super::answer::{column, log_rows, moment, number};
use super::items::{self, Cells, Sightings, add, labels, when_seen};
use super::own::{CheckAnswer, InLog, Lines, Own};
use super::{Asked, Found, Unread};
use crate::contracts::ingest::{Caller, IngestItem, NodeKind, SeenCall};
use crate::store::Labels;

const PLACES: [(&str, NodeKind); 5] = [
    ("data_api", NodeKind::SupabaseDataApi),
    ("auth", NodeKind::SupabaseAuth),
    ("storage", NodeKind::SupabaseStorage),
    ("realtime", NodeKind::SupabaseRealtime),
    ("functions", NodeKind::SupabaseEdgeFunctions),
];
const CALLERS: [(&str, Caller); 5] = [
    ("browser", Caller::Browser),
    ("phone", Caller::Phone),
    ("server_page", Caller::ServerPage),
    ("edge_function", Caller::EdgeFunction),
    ("unknown", Caller::Unknown),
];
/// The places whose limits a rule watches
const LIMITED: [NodeKind; 2] = [NodeKind::SupabaseDataApi, NodeKind::SupabaseAuth];

/// What one caller did at one place, cell by cell
struct Heard {
    name: &'static str,
    caller: Caller,
    requests: Vec<f64>,
    server_errors: Vec<f64>,
    client_errors: Vec<f64>,
    rate_limited: Vec<f64>,
    p95_ms: Vec<Option<f64>>,
}

struct Row<'a> {
    cell: usize,
    place: &'a str,
    caller: &'a str,
    values: [f64; 4],
    p95_ms: Option<f64>,
}

pub fn requests(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let cells = asked.cells.ok_or(Unread::Shape("cells"))?;
    let rows = log_rows(answer)?.iter().filter_map(|row| row_of(row, cells).transpose()).collect::<Result<Vec<_>, _>>()?;
    let mut seen = Sightings::default();
    let mut found = Vec::new();
    for (name, kind) in PLACES {
        let mut heard = CALLERS.map(|(caller_name, caller)| heard_of(&rows, name, (caller_name, caller), cells));
        // The app's own check carries no label.
        let unknown = &mut heard[CALLERS.len() - 1];
        let (own, perhaps) = match asked.own.in_log(&asked.collector.id, kind, &lines_of(unknown), cells) {
            InLog::Found(own) => (own, Vec::new()),
            InLog::Perhaps(own) => (Vec::new(), own),
            InLog::Not => (Vec::new(), Vec::new()),
        };
        without_own(unknown, &own);
        found.extend(series_of(asked, kind, &heard, &own, cells)?);
        // What may be a check still counts, but it is no proof that anybody uses the place. The next look knows more.
        without_own(&mut heard[CALLERS.len() - 1], &perhaps);
        look(&mut seen, kind, &heard, cells)?;
    }
    found.insert(0, items::topology(asked, asked.is_whole, seen)?);
    Ok(Found::of(found))
}

/// None for a row outside the cells that were asked for
fn row_of(row: &Value, cells: Cells) -> Result<Option<Row<'_>>, Unread> {
    let at = moment(row.get("minute")).ok_or(Unread::Shape("minute"))?;
    let place = row.get("service").and_then(Value::as_str).ok_or(Unread::Shape("service"))?;
    let caller = row.get("caller").and_then(Value::as_str).ok_or(Unread::Shape("caller"))?;
    if !PLACES.iter().any(|(name, _)| *name == place) || !CALLERS.iter().any(|(name, _)| *name == caller) {
        return Err(Unread::Shape("service or caller"));
    }
    let values = [column(row, "requests")?, column(row, "server_errors")?, column(row, "client_errors")?, column(row, "rate_limited")?];
    let Some(cell) = cells.index_of(at) else { return Ok(None) };
    Ok(Some(Row { cell, place, caller, values, p95_ms: number(row.get("p95_ms")) }))
}

fn heard_of(rows: &[Row<'_>], place: &str, (name, caller): (&'static str, Caller), cells: Cells) -> Heard {
    let mut heard = Heard {
        name,
        caller,
        requests: cells.zeros(),
        server_errors: cells.zeros(),
        client_errors: cells.zeros(),
        rate_limited: cells.zeros(),
        p95_ms: vec![None; cells.count],
    };
    for row in rows.iter().filter(|row| row.place == place && row.caller == name) {
        let [requests, server_errors, client_errors, rate_limited] = row.values;
        heard.requests[row.cell] += requests;
        heard.server_errors[row.cell] += server_errors;
        heard.client_errors[row.cell] += client_errors;
        heard.rate_limited[row.cell] += rate_limited;
        heard.p95_ms[row.cell] = row.p95_ms;
    }
    heard
}

fn lines_of(heard: &Heard) -> Lines {
    let failures = heard.server_errors.iter().zip(&heard.client_errors);
    let well = heard.requests.iter().zip(failures).map(|(all, (server, client))| all - server - client).collect();
    Lines { well, failed: heard.server_errors.clone() }
}

/// Takes the app's own checks out, each with what it got.
fn without_own(heard: &mut Heard, own: &[Own]) {
    for one in own {
        heard.requests[one.cell] -= 1.0;
        if one.answer == CheckAnswer::Failed {
            heard.server_errors[one.cell] -= 1.0;
        }
    }
}

fn look(seen: &mut Sightings, kind: NodeKind, heard: &[Heard], cells: Cells) -> Result<(), Unread> {
    if let Some(times) = when_seen(&sum(heard, cells, |one| &one.requests), cells) {
        seen.places.push(items::place(kind, times)?);
    }
    // The register of roads draws one road to the functions, whoever calls them. Only the counts tell the callers apart.
    if kind == NodeKind::SupabaseEdgeFunctions {
        return Ok(());
    }
    for one in heard {
        if let Some((first, last)) = when_seen(&one.requests, cells) {
            seen.calls.push(SeenCall { caller: one.caller, to: kind, first_seen_at: items::time(first)?, last_seen_at: items::time(last)? });
        }
    }
    Ok(())
}

fn series_of(asked: &Asked<'_>, kind: NodeKind, heard: &[Heard], own: &[Own], cells: Cells) -> Result<Vec<IngestItem>, Unread> {
    let target = items::target(kind, asked.alias);
    let count = |metric, dims: Labels, values: &[f64]| items::counts(metric, target.clone(), dims, cells, values);
    let time = |dims: Labels, values| items::measured("http.latency_ms", target.clone(), dims, cells, values);
    let mut found = vec![
        count("http.requests", Labels::new(), &sum(heard, cells, |one| &one.requests))?,
        count("http.server_errors", Labels::new(), &sum(heard, cells, |one| &one.server_errors))?,
        count("http.client_errors", Labels::new(), &sum(heard, cells, |one| &one.client_errors))?,
    ];
    // The statistics of the functions already tell how many calls there were. Here only who made them is new.
    if kind == NodeKind::SupabaseEdgeFunctions {
        found.clear();
    }
    if LIMITED.contains(&kind) {
        found.push(count("http.rate_limited", Labels::new(), &sum(heard, cells, |one| &one.rate_limited))?);
    }
    if !own.is_empty() {
        let mut taken = cells.zeros();
        own.iter().for_each(|one| taken[one.cell] += 1.0);
        found.push(count("http.own_checks", Labels::new(), &taken)?);
    }
    // A connection that stays open has no answer time.
    let is_timed = kind != NodeKind::SupabaseRealtime;
    if is_timed && kind != NodeKind::SupabaseEdgeFunctions {
        found.push(time(labels(&[("stat", "p95")]), latency(heard, cells))?);
    }
    for one in heard.iter().filter(|one| one.requests.iter().any(|count| *count > 0.0)) {
        found.push(count("http.requests", labels(&[("caller", one.name)]), &one.requests)?);
        if one.server_errors.iter().any(|count| *count > 0.0) {
            found.push(count("http.server_errors", labels(&[("caller", one.name)]), &one.server_errors)?);
        }
        if is_timed {
            found.push(time(labels(&[("stat", "p95"), ("caller", one.name)]), latency(std::slice::from_ref(one), cells))?);
        }
    }
    Ok(found.into_iter().flatten().collect())
}

fn sum(heard: &[Heard], cells: Cells, of: impl Fn(&Heard) -> &Vec<f64>) -> Vec<f64> {
    let mut total = cells.zeros();
    heard.iter().for_each(|one| add(&mut total, of(one)));
    total
}

/// Weighted by what is left without the app's own checks. A cell with nothing but a check has no time.
fn latency(heard: &[Heard], cells: Cells) -> Vec<Option<f64>> {
    let in_cell = |cell: usize| {
        let timed = heard.iter().filter_map(|one| one.p95_ms[cell].map(|ms| (ms, one.requests[cell])));
        let (weighted, requests) = timed.fold((0.0, 0.0), |(sum, all), (ms, requests)| (sum + ms * requests, all + requests));
        (requests > 0.0).then(|| (weighted / requests).round())
    };
    (0..cells.count).map(in_cell).collect()
}
