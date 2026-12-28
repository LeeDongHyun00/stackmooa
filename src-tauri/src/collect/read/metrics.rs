//! The Prometheus text of the database machine

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::items::{self, Cells, MINUTE_MS};
use super::lists::fingerprint;
use super::{Asked, Found, Unread};
use crate::contracts::ingest::{IngestItem, NodeKind};
use crate::store::Labels;

const STEP_SEC: u32 = 60;
/// Two looks that lie further apart say nothing about a minute any more.
const LONGEST_PAUSE_MS: i64 = 5 * MINUTE_MS + MINUTE_MS / 2;
/// And two that lie closer together say too little. The older one is kept for the next time.
const SHORTEST_PAUSE_MS: i64 = MINUTE_MS / 2;

/// One line: the labels and the value
struct Sample<'a> {
    name: &'a str,
    labels: BTreeMap<&'a str, &'a str>,
    value: f64,
}

/// Counters that only ever grow, until the machine starts again. A series is known by its labels.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Counters {
    at_ms: i64,
    idle_sec: BTreeMap<String, f64>,
    busy_sec: BTreeMap<String, f64>,
    disk_sec: BTreeMap<String, f64>,
    commits: BTreeMap<String, f64>,
}

pub fn scrape(asked: &Asked<'_>, body: &[u8]) -> Result<Found, Unread> {
    let text = std::str::from_utf8(body).map_err(|_| Unread::Shape("text"))?;
    let samples: Vec<Sample<'_>> = text.lines().filter_map(sample).collect();
    let of = |name: &str| -> Vec<&Sample<'_>> {
        let wanted = asked.collector.fields.as_ref().and_then(|fields| fields.get(name));
        samples.iter().filter(|sample| wanted.is_some_and(|wanted| wanted == sample.name)).collect()
    };
    let database = items::target(NodeKind::SupabaseDatabase, asked.alias);
    let gauge = |metric, value: Option<f64>| match value.filter(|value| value.is_finite() && *value >= 0.0) {
        Some(value) => items::gauge(metric, database.clone(), STEP_SEC, asked.as_of_ms, value),
        None => Ok(None),
    };
    let (connections, limit) = (sum(&of("connections")), sum(&of("connectionLimit")));
    let mut found = vec![
        gauge("host.memory_free_ratio", ratio(sum(&of("memoryFree")), sum(&of("memoryTotal"))))?,
        gauge("db.connections", connections)?,
        gauge("db.connection_ratio", ratio(connections, limit))?,
        gauge("db.pool_waiting", sum(&of("poolWaiting")))?,
        gauge("db.size_bytes", sum(&of("size")))?,
    ];
    if found.iter().all(Option::is_none) {
        return Err(Unread::Shape("metrics"));
    }
    let now = Counters::of(asked.as_of_ms, &of("cpu"), &of("io"), &of("commits"));
    let before = serde_json::from_value::<Counters>(asked.memory.clone()).ok().filter(|before| before.at_ms > 0);
    if let Some(before) = before.as_ref().filter(|before| (0..SHORTEST_PAUSE_MS).contains(&(now.at_ms - before.at_ms)) && !now.is_restarted(before)) {
        let memory = serde_json::to_value(before).map_err(|_| Unread::Shape("counters"))?;
        return Ok(Found { items: found.into_iter().flatten().collect(), memory, ..Found::default() });
    }
    if let Some(before) = before.filter(|before| now.follows(before)) {
        found.push(gauge("host.cpu_ratio", now.cpu(&before))?);
        found.push(gauge("host.io_busy_ratio", now.disk(&before))?);
        found.push(now.commits(&before, asked)?);
    }
    let memory = serde_json::to_value(&now).map_err(|_| Unread::Shape("counters"))?;
    Ok(Found { items: found.into_iter().flatten().collect(), memory, ..Found::default() })
}

/// `name{label="value",…} value [time]`. Anything else is a comment.
fn sample(line: &str) -> Option<Sample<'_>> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (head, value) = match line.rfind('}') {
        Some(end) => (&line[..end], &line[end + 1..]),
        None => line.split_once(char::is_whitespace)?,
    };
    let (name, inner) = head.split_once('{').unwrap_or((head, ""));
    let value: f64 = value.split_whitespace().next()?.parse().ok()?;
    let labels = inner.split("\",").filter_map(|pair| pair.split_once("=\"")).map(|(name, value)| (name.trim(), value.trim_end_matches('"'))).collect();
    value.is_finite().then_some(Sample { name: name.trim(), labels, value })
}

fn sum(samples: &[&Sample<'_>]) -> Option<f64> {
    (!samples.is_empty()).then(|| samples.iter().map(|sample| sample.value).sum())
}

fn ratio(part: Option<f64>, whole: Option<f64>) -> Option<f64> {
    whole.filter(|whole| *whole > 0.0).and_then(|whole| part.map(|part| part / whole))
}

impl Counters {
    fn of(at_ms: i64, cpu: &[&Sample<'_>], disk: &[&Sample<'_>], commits: &[&Sample<'_>]) -> Self {
        let is_idle = |sample: &&&Sample<'_>| sample.labels.get("mode").is_some_and(|mode| matches!(*mode, "idle" | "iowait"));
        Self {
            at_ms,
            idle_sec: named(cpu.iter().filter(is_idle)),
            busy_sec: named(cpu.iter().filter(|sample| !is_idle(sample))),
            disk_sec: named(disk.iter()),
            commits: named(commits.iter()),
        }
    }

    /// Whether the difference to `before` means anything: close enough, and nothing went back to zero in between.
    fn follows(&self, before: &Self) -> bool {
        (SHORTEST_PAUSE_MS..=LONGEST_PAUSE_MS).contains(&(self.at_ms - before.at_ms)) && !self.is_restarted(before)
    }

    fn is_restarted(&self, before: &Self) -> bool {
        let pairs =
            [(&self.idle_sec, &before.idle_sec), (&self.busy_sec, &before.busy_sec), (&self.disk_sec, &before.disk_sec), (&self.commits, &before.commits)];
        pairs.iter().any(|(now, before)| before.iter().any(|(name, old)| now.get(name).is_some_and(|new| new < old)))
    }

    /// The time that really lies in between. What is stored is on full minutes, but a disk is not busier for that.
    fn minutes_since(&self, before: &Self) -> Option<f64> {
        Some(f64::from(i32::try_from(self.at_ms - before.at_ms).ok()?) / 60_000.0)
    }

    fn cpu(&self, before: &Self) -> Option<f64> {
        let (idle, busy) = (grown(&self.idle_sec, &before.idle_sec)?, grown(&self.busy_sec, &before.busy_sec)?);
        ratio(Some(busy), Some(idle + busy))
    }

    /// The busiest disk. The average of a busy and a quiet one would hide the busy one.
    fn disk(&self, before: &Self) -> Option<f64> {
        let seconds = self.minutes_since(before).map(|minutes| minutes * 60.0);
        let each = self.disk_sec.iter().filter_map(|(name, new)| ratio(before.disk_sec.get(name).map(|old| new - old), seconds));
        each.reduce(f64::max).map(|most| most.min(1.0))
    }

    /// Spread evenly over the minutes since the last look
    fn commits(&self, before: &Self, asked: &Asked<'_>) -> Result<Option<IngestItem>, Unread> {
        let Some(each) = ratio(grown(&self.commits, &before.commits), self.minutes_since(before)) else { return Ok(None) };
        let minute = |at_ms: i64| at_ms.div_euclid(MINUTE_MS) * MINUTE_MS;
        let cells = Cells::between(minute(before.at_ms), minute(self.at_ms), STEP_SEC);
        items::counts("db.commits", items::target(NodeKind::SupabaseDatabase, asked.alias), Labels::new(), cells, &vec![each; cells.count])
    }
}

fn named<'a>(samples: impl Iterator<Item = &'a &'a Sample<'a>>) -> BTreeMap<String, f64> {
    let mut all = BTreeMap::new();
    for sample in samples {
        // The labels can name the project, so only a fingerprint of them is remembered.
        let name = fingerprint(&sample.labels.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join(","));
        *all.entry(name).or_insert(0.0) += sample.value;
    }
    all
}

/// How much the series that were there both times have grown. None if there is none.
fn grown(now: &BTreeMap<String, f64>, before: &BTreeMap<String, f64>) -> Option<f64> {
    now.iter().filter_map(|(name, new)| before.get(name).map(|old| new - old)).reduce(|sum, one| sum + one)
}
