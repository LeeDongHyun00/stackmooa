//! Every answer here is made up. None comes from a real account.

mod counted;
mod gateway;
mod lists;
mod metrics;
mod samples;
mod states;
mod status;
mod vercel;

use serde_json::Value;

use super::*;
use crate::connect::{collector, collectors, status_pages};
use crate::contracts::ingest::{EventKind, FactUpdate, MetricSeries, MonitorEvent, NodeKind, ObjectSet, Scalar, TopologyUpdate};
use crate::store::millis;

/// 2026-12-01T00:00:00Z
pub const T: i64 = 1_796_083_200_000;
pub const MIN: i64 = 60_000;
pub const HOUR: i64 = 60 * MIN;
pub const DAY: i64 = 24 * HOUR;

/// One question, with what is usual already filled in
pub struct Try {
    pub id: &'static str,
    pub as_of_ms: i64,
    pub cells: Option<Cells>,
    pub is_whole: bool,
    pub own: OwnChecks,
    pub memory: Value,
}

impl Try {
    pub fn of(id: &'static str) -> Self {
        Self { id, as_of_ms: T + HOUR, cells: None, is_whole: true, own: OwnChecks::default(), memory: Value::Null }
    }

    pub fn cells(self, from_ms: i64, step_sec: u32, count: usize) -> Self {
        Self { cells: Some(Cells { from_ms, step_sec, count }), ..self }
    }

    pub fn at(self, as_of_ms: i64) -> Self {
        Self { as_of_ms, ..self }
    }

    pub fn memory(self, memory: Value) -> Self {
        Self { memory, ..self }
    }

    fn asked(&self) -> Asked<'_> {
        Asked {
            collector: collector(self.id).unwrap(),
            provider: if self.id.contains("vercel") { Provider::Vercel } else { Provider::Supabase },
            alias: "r2",
            provider_id: "madeupref",
            region: Some("eu-west-1"),
            as_of_ms: self.as_of_ms,
            cells: self.cells,
            is_whole: self.is_whole,
            own: &self.own,
            memory: &self.memory,
        }
    }

    pub fn read(&self, body: &Value) -> Result<Found, Unread> {
        self.text(&body.to_string())
    }

    pub fn text(&self, body: &str) -> Result<Found, Unread> {
        read(&self.asked(), body.as_bytes())
    }

    pub fn stats(&self, bodies: &[Value]) -> Result<Found, Unread> {
        read_stats(&self.asked(), &bodies.iter().map(|body| body.to_string().into_bytes()).collect::<Vec<_>>())
    }
}

pub fn series<'a>(found: &'a Found, metric: &str, target: &str, dims: &[(&str, &str)]) -> Option<&'a MetricSeries> {
    let wanted = (!dims.is_empty()).then(|| items::labels(dims));
    found.items.iter().find_map(|item| match item {
        IngestItem::Metric(one) if one.metric == metric && one.target.0 == target && one.dims == wanted => Some(one),
        _ => None,
    })
}

pub fn values(found: &Found, metric: &str, target: &str, dims: &[(&str, &str)]) -> Vec<Option<f64>> {
    series(found, metric, target, dims).map(|one| one.values.clone()).unwrap_or_default()
}

pub fn some(values: &[f64]) -> Vec<Option<f64>> {
    values.iter().copied().map(Some).collect()
}

pub fn start(found: &Found, metric: &str, target: &str, dims: &[(&str, &str)]) -> Option<i64> {
    millis(&series(found, metric, target, dims)?.start)
}

pub fn map_of(found: &Found) -> &TopologyUpdate {
    found.items.iter().find_map(|item| if let IngestItem::Topology(one) = item { Some(one) } else { None }).unwrap()
}

pub fn places(found: &Found) -> Vec<NodeKind> {
    map_of(found).places.iter().map(|one| one.kind).collect()
}

pub fn fact<'a>(found: &'a Found, name: &str) -> &'a FactUpdate {
    found.items.iter().find_map(|item| if let IngestItem::Fact(one) = item { (one.fact == name).then_some(one) } else { None }).unwrap()
}

pub fn word(text: &str) -> Option<Scalar> {
    Some(Scalar::Text(text.to_owned()))
}

pub fn events(found: &Found) -> Vec<&MonitorEvent> {
    found.items.iter().filter_map(|item| if let IngestItem::Event(one) = item { Some(one) } else { None }).collect()
}

pub fn set<'a>(found: &'a Found, name: &str) -> &'a ObjectSet {
    found.items.iter().find_map(|item| if let IngestItem::Objects(one) = item { (one.set == name).then_some(one) } else { None }).unwrap()
}

/// Whatever an answer holds, the id of the project never leaves the parser.
#[test]
fn no_parser_takes_an_error_or_another_shape_for_nothing() {
    for one in collectors().iter().filter(|one| one.id.starts_with("supabase.")).chain(status_pages()) {
        let id: &'static str = &one.id;
        let ask = Try::of(id).cells(T, 60, 5);
        for wrong in ["", "[1", "{}", "null", "7", r#"{"result":[],"error":"no"}"#, r#"{"message":"x"}"#] {
            let answer = if id == "supabase.function_stats" { read_stats(&ask.asked(), &[wrong.as_bytes().to_vec()]) } else { ask.text(wrong) };
            assert!(answer.is_err(), "{id}: {wrong}");
        }
    }
    // The details of a deployment may say nothing about functions, and then that is not known.
    for id in ["vercel.project", "vercel.deployments", "vercel.domains"] {
        for wrong in ["", "[1", "{}", "null", "7", r#"{"message":"x"}"#, r#"{"error":{"code":"x"}}"#] {
            assert!(Try::of(id).text(wrong).is_err(), "{id}: {wrong}");
        }
    }
}

#[test]
fn every_parser_only_says_what_its_file_promises() {
    let promised = |id: &str, name: &str| {
        let outputs = &collector(id).unwrap().outputs;
        [&outputs.metrics, &outputs.facts].into_iter().flatten().flatten().any(|one| one == name)
    };
    for (id, found) in
        states::one_of_each().into_iter().chain(counted::one_of_each()).chain(lists::one_of_each()).chain(status::one_of_each()).chain(vercel::one_of_each())
    {
        for item in &found.items {
            match item {
                IngestItem::Metric(one) => assert!(promised(id, &one.metric), "{id}: {}", one.metric),
                IngestItem::Fact(one) => assert!(promised(id, &one.fact), "{id}: {}", one.fact),
                IngestItem::Event(one) => assert!(collector(id).unwrap().outputs.events.as_ref().is_some_and(|all| all.contains(&one.kind)), "{id}"),
                _ => {}
            }
        }
        assert!(!serde_json::to_string(&found.items).unwrap().contains("madeupref"), "{id} tells the id of the project");
    }
}
