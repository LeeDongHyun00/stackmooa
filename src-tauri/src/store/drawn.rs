//! What a chart is drawn from: cells of one length, one after another. The model is scripts/stage1/lib/trend.ts.

use super::cells::{Cell, Labels, STEPS, length, whole};
use super::convert::{from_json, from_name};
use super::metrics::MetricQuery;
use super::snapshot::Snapshot;
use super::vocabulary::kind_of;
use super::{StoreError, cells::Asked};
use crate::contracts::ingest::Quality;

/// The latest value of a metric.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Newest {
    pub to: i64,
    pub step: i64,
    pub value: f64,
}

/// Cells of one length that lie side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    pub start: i64,
    pub step: i64,
    pub count: usize,
}

impl Snapshot<'_> {
    /// Whether what stands for the whole was measured or estimated. None if nothing does: a gauge that comes in several parts,
    /// for example one for each stage of a request, can't be made into one.
    pub fn quality_of(&self, service: &str, metric: &str, target: &str) -> Result<Option<Quality>, StoreError> {
        let Some(kind) = kind_of(metric)? else { return Ok(None) };
        let mut found: Option<(String, Quality)> = None;
        for place in self.places() {
            let mut query = place.prepare_cached("SELECT dims_json, quality FROM metric_series WHERE service_id = ?1 AND metric = ?2 AND target_id = ?3")?;
            let mut rows = query.query([service, metric, target])?;
            while let Some(row) = rows.next()? {
                let text: String = row.get(0)?;
                let dims: Labels = from_json(&text)?;
                let is_whole = if kind.is_count { dims.is_empty() } else { kind.splits.iter().all(|split| !dims.contains_key(split)) };
                if !is_whole {
                    continue;
                }
                if found.as_ref().is_some_and(|(other, _)| *other != text) {
                    return Ok(None);
                }
                found = Some((text, from_name(row.get(1)?)?));
            }
        }
        Ok(found.map(|(_, quality)| quality))
    }

    /// The last value that ends no later than `at`.
    pub fn newest_value(&self, service: &str, query: &MetricQuery, at: i64) -> Result<Option<Newest>, StoreError> {
        let Some(kind) = kind_of(&query.metric)? else { return Ok(None) };
        let all = self.series(service, &query.metric, &query.target)?;
        Ok(self.newest(&whole(&all, kind, &query.dims), at)?.map(|cell| Newest { to: cell.to, step: cell.step, value: cell.value }))
    }

    /// The values of a grid: what was counted in each cell, or the average of what was measured. A cell that was not read to its
    /// end is unknown and never a zero.
    pub fn drawn(&self, service: &str, query: &MetricQuery, grid: Grid) -> Result<Vec<Option<f64>>, StoreError> {
        let Some(kind) = kind_of(&query.metric)? else { return Ok(vec![None; grid.count]) };
        let all = self.series(service, &query.metric, &query.target)?;
        let asked = whole(&all, kind, &query.dims);
        let mut ends = grid.start;
        let mut values = Vec::with_capacity(grid.count);
        let count = i64::try_from(grid.count).unwrap_or(i64::MAX);
        let rows = self.rows(&asked, &STEPS, grid.start, grid.start.saturating_add(grid.step.saturating_mul(count)))?;
        for _ in 0..grid.count {
            let (from, to) = (ends, ends + grid.step);
            let inside: Vec<Cell> = rows.iter().filter(|cell| cell.from >= from && cell.to <= to).copied().collect();
            values.push(self.value_of(&asked, inside, (from, to), kind.is_count)?);
            ends = to;
        }
        Ok(values)
    }

    fn value_of(&self, asked: &Asked<'_>, inside: Vec<Cell>, (from, to): (i64, i64), is_count: bool) -> Result<Option<f64>, StoreError> {
        let is_read = |cells: &[Cell]| length(cells) >= to - from;
        let exact = inside.iter().rfind(|cell| cell.step == to - from && is_read(&[**cell])).map(|cell| cell.value);
        // Cells of several lengths tell of the same time.
        let is_mixed = inside.windows(2).any(|pair| matches!(pair, [one, next] if one.step != next.step));
        let cells = if is_mixed { self.cells(asked, from, to)? } else { inside };
        Ok(if is_read(&cells) { Some(together(&cells, is_count)) } else { exact })
    }
}

#[expect(clippy::cast_precision_loss, reason = "a span of time in milliseconds is far below 2^53")]
fn together(cells: &[Cell], is_count: bool) -> f64 {
    if is_count {
        return cells.iter().fold(0.0, |sum, cell| sum + cell.value);
    }
    if let [only] = cells {
        return only.value;
    }
    cells.iter().map(|cell| cell.value * cell.known as f64).sum::<f64>() / length(cells) as f64
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::store::take_in_tests::{NOON, SERVICE, new_store};
    use crate::store::{Incoming, Store, iso};
    use crate::testing::TempDir;

    const MINUTE: i64 = 60_000;
    const FIVE: i64 = 5 * MINUTE;

    fn put(store: &Store, metric: &str, dims: &serde_json::Value, (start, step, quality): (i64, i64, &str), values: &[Option<f64>]) {
        let item = json!({ "type": "metric", "metric": metric, "target": "api@r1", "dims": dims, "start": iso(start).unwrap(), "stepSec": step / 1000,
            "values": values, "quality": quality });
        let batch = json!({ "schemaVersion": 1, "source": { "kind": "live", "collector": "test" }, "sentAt": iso(NOON).unwrap(), "items": [item] });
        store.take_in(Incoming { service_id: SERVICE.to_owned(), batch: serde_json::from_value(batch).unwrap(), progress: None }, NOON).unwrap();
    }

    fn asked(metric: &str) -> MetricQuery {
        MetricQuery { metric: metric.to_owned(), target: "api@r1".to_owned(), dims: Labels::new() }
    }

    fn drawn(store: &Store, metric: &str, count: usize) -> Vec<Option<f64>> {
        let start = NOON - FIVE * i64::try_from(count).unwrap();
        store.read(|view| view.drawn(SERVICE, &asked(metric), Grid { start, step: FIVE, count })).unwrap()
    }

    #[test]
    fn minutes_are_put_together_and_a_cell_with_a_hole_is_unknown() {
        let dir = TempDir::new();
        let store = new_store(&dir);
        put(&store, "http.requests", &json!({}), (NOON - 2 * FIVE, MINUTE, "measured"), &[Some(1.0); 5]);
        put(&store, "http.requests", &json!({}), (NOON - FIVE, MINUTE, "measured"), &[Some(2.0), Some(2.0), None, Some(2.0), Some(2.0)]);
        assert_eq!(drawn(&store, "http.requests", 3), [None, Some(5.0), None]);
        // The provider gives the same five minutes as one value too.
        put(&store, "http.requests", &json!({}), (NOON - FIVE, FIVE, "measured"), &[Some(11.0)]);
        assert_eq!(drawn(&store, "http.requests", 3), [None, Some(5.0), Some(11.0)]);
    }

    #[test]
    fn the_same_time_told_twice_is_not_counted_twice() {
        let dir = TempDir::new();
        let store = new_store(&dir);
        put(&store, "http.requests", &json!({}), (NOON - FIVE, MINUTE, "measured"), &[Some(2.0); 5]);
        put(&store, "http.requests", &json!({}), (NOON - FIVE, FIVE, "measured"), &[Some(10.0)]);
        assert_eq!(drawn(&store, "http.requests", 1), [Some(10.0)]);
        let hour = Grid { start: NOON - 60 * MINUTE, step: 60 * MINUTE, count: 1 };
        assert_eq!(store.read(|view| view.drawn(SERVICE, &asked("http.requests"), hour)).unwrap(), [None], "five minutes are not an hour");
    }

    #[test]
    fn a_gauge_is_averaged_and_one_in_parts_is_not_drawn() {
        let dir = TempDir::new();
        let store = new_store(&dir);
        put(&store, "http.latency_ms", &json!({}), (NOON - 4 * MINUTE, MINUTE, "estimated"), &[10.0, 20.0, 30.0, 40.0, 50.0].map(Some));
        assert_eq!(drawn(&store, "http.latency_ms", 1), [Some(30.0)]);
        let quality = |metric: &str| store.read(|view| view.quality_of(SERVICE, metric, "api@r1")).unwrap();
        assert_eq!((quality("http.latency_ms"), quality("http.requests"), quality("no.such")), (Some(Quality::Estimated), None, None));
        for phase in ["dns", "tls"] {
            put(&store, "probe.phase_ms", &json!({ "phase": phase }), (NOON, MINUTE, "measured"), &[Some(5.0)]);
        }
        assert_eq!(quality("probe.phase_ms"), None);
    }

    #[test]
    fn the_newest_value_is_the_one_of_that_moment() {
        let dir = TempDir::new();
        let store = new_store(&dir);
        put(&store, "http.requests", &json!({}), (NOON - 2 * MINUTE, MINUTE, "measured"), &[Some(1.0), Some(2.0)]);
        let newest = |at| store.read(|view| view.newest_value(SERVICE, &asked("http.requests"), at)).unwrap();
        assert_eq!(newest(NOON), Some(Newest { to: NOON, step: MINUTE, value: 2.0 }));
        assert_eq!(newest(NOON - 1).map(|one| one.value), Some(1.0));
        assert_eq!(newest(NOON - 2 * MINUTE), None);
    }
}
