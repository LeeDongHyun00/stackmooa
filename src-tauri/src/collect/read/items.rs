//! Building the messages of the contract

use std::collections::BTreeMap;

use crate::contracts::common::{Confidence, GroupId, IsoTime, Label, Message, MessageParam, Severity, TargetId};
use crate::contracts::ingest::{
    EventKind, EventTag, FactTag, FactUpdate, IngestItem, MetricSeries, MetricTag, MonitorEvent, NodeKind, Provider, Quality, Scalar, SeenCall, SeenGroup,
    SeenPlace, TopologyTag, TopologyUpdate,
};
use crate::store::{Labels, iso, name_of};

use super::{Asked, Unread};

pub const MINUTE_MS: i64 = 60_000;

/// A stretch of time in cells of one length
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cells {
    pub from_ms: i64,
    pub step_sec: u32,
    pub count: usize,
}

impl Cells {
    /// The whole cells between two moments
    pub fn between(from_ms: i64, to_ms: i64, step_sec: u32) -> Self {
        let step = i64::from(step_sec) * 1000;
        let from_ms = from_ms.div_euclid(step) * step + if from_ms.rem_euclid(step) == 0 { 0 } else { step };
        Self { from_ms, step_sec, count: usize::try_from((to_ms - from_ms).div_euclid(step)).unwrap_or(0) }
    }

    pub fn step_ms(self) -> i64 {
        i64::from(self.step_sec) * 1000
    }

    pub fn start(self, index: usize) -> i64 {
        self.from_ms + self.step_ms() * i64::try_from(index).unwrap_or(i64::MAX / self.step_ms())
    }

    pub fn to_ms(self) -> i64 {
        self.start(self.count)
    }

    /// The cell a moment falls into
    pub fn index_of(self, at_ms: i64) -> Option<usize> {
        usize::try_from((at_ms - self.from_ms).div_euclid(self.step_ms())).ok().filter(|index| *index < self.count)
    }

    /// Where the provider sets the stretch of time itself, a row may also lie in the cell that is cut off at the beginning
    /// or among the newest ones, which still grow. Nobody else came then. `margin_ms`: how much earlier such a cell can begin
    pub fn are_touched_by(self, mut times: impl Iterator<Item = i64>, margin_ms: i64, as_of_ms: i64) -> bool {
        times.any(|at| at >= self.from_ms - margin_ms && at < self.to_ms().max(as_of_ms))
    }

    pub fn zeros(self) -> Vec<f64> {
        vec![0.0; self.count]
    }
}

pub fn target(kind: NodeKind, alias: &str) -> TargetId {
    let name = match kind {
        NodeKind::Client => return TargetId("client".to_owned()),
        NodeKind::VercelSite => "site",
        NodeKind::VercelFunctions => "functions",
        NodeKind::SupabaseDataApi => "data_api",
        NodeKind::SupabaseAuth => "auth",
        NodeKind::SupabaseStorage => "storage",
        NodeKind::SupabaseRealtime => "realtime",
        NodeKind::SupabaseEdgeFunctions => "edge_functions",
        NodeKind::SupabaseDatabase => "database",
    };
    TargetId(format!("{name}@{alias}"))
}

pub fn group(alias: &str) -> TargetId {
    TargetId(format!("supabase@{alias}"))
}

pub fn group_of(asked: &Asked<'_>) -> TargetId {
    match asked.provider {
        Provider::Supabase => group(asked.alias),
        Provider::Vercel => TargetId(format!("vercel@{}", asked.alias)),
    }
}

pub fn labels(pairs: &[(&str, &str)]) -> Labels {
    pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
}

/// Counts of whole cells
pub fn counts(metric: &str, target: TargetId, dims: Labels, cells: Cells, values: &[f64]) -> Result<Option<IngestItem>, Unread> {
    let values: Vec<_> = values.iter().copied().map(Some).collect();
    series(metric, target, dims, (cells.from_ms, cells.step_sec), values)
}

/// Counts of which some are not known
pub fn partly_counted(metric: &str, target: TargetId, cells: Cells, values: Vec<Option<f64>>) -> Result<Option<IngestItem>, Unread> {
    series(metric, target, Labels::new(), (cells.from_ms, cells.step_sec), values)
}

/// Values measured over whole cells. A measured value carries the end of its cell.
pub fn measured(metric: &str, target: TargetId, dims: Labels, cells: Cells, values: Vec<Option<f64>>) -> Result<Option<IngestItem>, Unread> {
    series(metric, target, dims, (cells.from_ms + cells.step_ms(), cells.step_sec), values)
}

/// One value measured at one moment, on the full minute before it
pub fn gauge(metric: &str, target: TargetId, step_sec: u32, at_ms: i64, value: f64) -> Result<Option<IngestItem>, Unread> {
    series(metric, target, Labels::new(), (at_ms.div_euclid(MINUTE_MS) * MINUTE_MS, step_sec), vec![Some(value)])
}

/// None if there is not one cell to say something about.
fn series(metric: &str, target: TargetId, dims: Labels, (start, step_sec): (i64, u32), values: Vec<Option<f64>>) -> Result<Option<IngestItem>, Unread> {
    if values.iter().all(Option::is_none) {
        return Ok(None);
    }
    Ok(Some(IngestItem::Metric(MetricSeries {
        tag: MetricTag,
        metric: metric.to_owned(),
        target,
        dims: (!dims.is_empty()).then_some(dims),
        start: time(start)?,
        step_sec,
        values,
        quality: Quality::Measured,
    })))
}

pub fn fact(name: &str, target: TargetId, value: Option<Scalar>, at_ms: i64) -> Result<IngestItem, Unread> {
    Ok(IngestItem::Fact(FactUpdate { tag: FactTag, fact: name.to_owned(), target, value, at: time(at_ms)?, domain: None }))
}

/// Something that happened at one moment. `source` must not hold an id of the provider.
pub fn event(kind: EventKind, source: String, target: TargetId, at_ms: i64, message: Message) -> Result<IngestItem, Unread> {
    let name = name_of(&kind).map_err(|_| Unread::Shape("event"))?;
    Ok(IngestItem::Event(MonitorEvent {
        tag: EventTag,
        id: format!("{name}:{source}"),
        kind,
        source_id: source,
        at: time(at_ms)?,
        end_at: Some(time(at_ms)?),
        target,
        item_id: None,
        severity: Severity::Info,
        confidence: Confidence::Confirmed,
        message,
    }))
}

/// Places and callers with the first and the last moment they were seen
#[derive(Default)]
pub struct Sightings {
    pub label: Option<Label>,
    pub region: Option<String>,
    pub places: Vec<SeenPlace>,
    pub calls: Vec<SeenCall>,
}

pub fn topology(asked: &Asked<'_>, is_complete: bool, seen: Sightings) -> Result<IngestItem, Unread> {
    Ok(IngestItem::Topology(TopologyUpdate {
        tag: TopologyTag,
        collector: asked.collector.id.clone(),
        group: SeenGroup { id: GroupId(group_of(asked).0), provider: asked.provider, label: seen.label, region: seen.region },
        as_of: time(asked.as_of_ms)?,
        complete: is_complete,
        places: seen.places,
        calls: seen.calls,
    }))
}

pub fn place(kind: NodeKind, (first, last): (i64, i64)) -> Result<SeenPlace, Unread> {
    Ok(SeenPlace { kind, first_seen_at: time(first)?, last_seen_at: time(last)? })
}

/// The first and the last cell with at least one request
pub fn when_seen(counts: &[f64], cells: Cells) -> Option<(i64, i64)> {
    let is_seen = |count: &f64| *count > 0.0;
    Some((cells.start(counts.iter().position(is_seen)?), cells.start(counts.iter().rposition(is_seen)?)))
}

/// In whole seconds
pub fn time(at_ms: i64) -> Result<IsoTime, Unread> {
    iso(at_ms.div_euclid(1000) * 1000).map_err(|_| Unread::Shape("time"))
}

pub fn add(into: &mut [f64], values: &[f64]) {
    into.iter_mut().zip(values).for_each(|(sum, value)| *sum += value);
}

pub fn message(key: &str, params: BTreeMap<String, MessageParam>) -> Message {
    Message { key: key.to_owned(), params: (!params.is_empty()).then_some(params) }
}
