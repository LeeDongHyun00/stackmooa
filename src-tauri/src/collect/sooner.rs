//! What an answer means for the other collectors

use crate::connect::collectors;
use crate::contracts::collectors::Collector;
use crate::contracts::ingest::{EventKind, IngestItem, MetricSeries};

use super::read::Found;

const FUNCTION_LOG: &str = "supabase.logs.functions";
const ADVISORS: &str = "supabase.advisors";

/// Which other collectors know more about what was just found
pub fn sooner(found: &Found) -> Vec<&'static str> {
    let is_deployed = found.items.iter().any(|item| matches!(item, IngestItem::Event(event) if event.kind == EventKind::FunctionDeployed));
    let asked = collectors().iter().filter(|one| one.id.starts_with("supabase.") && one.schedule.sooner_when.is_some());
    let by_file = asked.filter(|one| found.items.iter().any(|item| matches!(item, IngestItem::Metric(series) if is_wanted(one, series))));
    let fails = found.items.iter().any(|item| matches!(item, IngestItem::Metric(series) if is_failing_function(series)));
    by_file.map(|one| one.id.as_str()).chain(is_deployed.then_some(ADVISORS)).chain(fails.then_some(FUNCTION_LOG)).collect()
}

fn is_failing_function(series: &MetricSeries) -> bool {
    series.metric == "http.server_errors" && series.target.0.starts_with("edge_functions@") && series.values.iter().flatten().any(|value| *value > 0.0)
}

fn is_wanted(collector: &Collector, series: &MetricSeries) -> bool {
    let Some(when) = &collector.schedule.sooner_when else { return false };
    let has = |name: &String, value: &String| series.dims.as_ref().and_then(|dims| dims.get(name)) == Some(value);
    series.metric == when.metric && when.dims.iter().flatten().all(|(name, value)| has(name, value)) && series.values.iter().flatten().any(|value| *value > 0.0)
}
