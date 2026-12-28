//! What happened, the newest first: what was collected, the problems, and the times nobody could read.
//! The model is scripts/stage1/lib/timeline.ts.

use std::cmp::Reverse;

use super::say::{plain, with};
use super::steps::{at_its_worst, key_of};
use crate::contracts::common::{Message, MessageParam, Severity};
use crate::contracts::ingest::{EventKind, MonitorEvent};
use crate::contracts::screen::{Finding, FindingEventKind, FindingStatus, TimelineEntry, TimelineKind};
use crate::store::{PastFinding, Step, Steps, StoreError, Told, name_of, time};

/// A deployment that was live before and is live again, with another one in between, was rolled back.
/// `all`: the oldest first.
fn is_rollback(event: &MonitorEvent, at: i64, all: &[(i64, MonitorEvent)]) -> bool {
    if event.kind != EventKind::DeploymentLive {
        return false;
    }
    let mut earlier = all.iter().filter(|(time, one)| *time < at && one.kind == event.kind && one.target == event.target).map(|(_, one)| one);
    earlier.any(|one| one.source_id == event.source_id) && earlier.any(|one| one.source_id != event.source_id)
}

fn from_event(at: i64, event: &MonitorEvent, all: &[(i64, MonitorEvent)]) -> TimelineEntry {
    TimelineEntry {
        id: event.id.clone(),
        kind: TimelineKind::Event(event.kind),
        at: event.at.clone(),
        end_at: event.end_at.clone(),
        target: event.target.clone(),
        severity: event.severity,
        message: if is_rollback(event, at, all) { plain("event.deployment.rolled_back") } else { event.message.clone() },
        finding_id: None,
        opened_at: None,
    }
}

fn about(key: &str, title: Message) -> Message {
    with(key, [("title", MessageParam::Message(Box::new(title)))])
}

/// Each line says what was true at the time: one for the opening, one each time it got worse, and one for the end with the highest
/// severity it had.
fn from_finding(finding: &Finding, steps: &Steps) -> Result<Vec<TimelineEntry>, StoreError> {
    let Some(target) = finding.targets.first() else { return Ok(Vec::new()) };
    let key = format!("{}@{}", finding.id, finding.started_at.0);
    let line = |id: String, kind: FindingEventKind, at, severity: Severity, message: Message| TimelineEntry {
        id: format!("{id}:{key}"),
        kind: TimelineKind::Finding(kind),
        at,
        end_at: None,
        target: target.clone(),
        severity,
        message,
        finding_id: Some(finding.id.clone()),
        opened_at: Some(finding.started_at.clone()),
    };
    let unknown = [Step {
        at: finding.started_at.clone(),
        severity: finding.peak_severity,
        title: finding.title.clone(),
        worst: Told { title: finding.title.clone(), evidence: Vec::new() },
    }];
    let known = steps.get(&key_of(finding)?).filter(|steps| !steps.is_empty()).map_or(&unknown[..], Vec::as_slice);
    let mut lines = Vec::new();
    for (index, step) in known.iter().enumerate() {
        let (id, message) = match index {
            0 => ("opened".to_owned(), step.title.clone()),
            _ => (format!("worse-{}", name_of(&step.severity)?), about("event.finding.worse", step.title.clone())),
        };
        lines.push(line(id, FindingEventKind::Opened, step.at.clone(), step.severity, message));
    }
    if let (FindingStatus::Resolved, Some(end)) = (finding.status, &finding.resolved_at) {
        let message = finding.recovery.clone().unwrap_or_else(|| about("event.finding.closed", finding.title.clone()));
        lines.push(line("resolved".to_owned(), FindingEventKind::Resolved, end.clone(), finding.peak_severity, message));
    }
    Ok(lines)
}

/// `events`: all of them up to now, the oldest first. `past`: problems no state points to any more. `from`: what began earlier is left out.
pub fn timeline_of(
    events: Vec<MonitorEvent>,
    unread: Vec<TimelineEntry>,
    findings: &[Finding],
    steps: &Steps,
    past: &[PastFinding],
    from: i64,
) -> Result<Vec<TimelineEntry>, StoreError> {
    let events = events.into_iter().map(|event| Ok((time(&event.at)?, event))).collect::<Result<Vec<_>, StoreError>>()?;
    let mut entries: Vec<TimelineEntry> = events.iter().filter(|(at, _)| *at >= from).map(|(at, event)| from_event(*at, event, &events)).collect();
    entries.extend(unread);
    for finding in findings {
        entries.extend(from_finding(finding, steps)?);
    }
    for PastFinding { finding, steps } in past {
        let steps = Steps::from([(key_of(finding)?, steps.clone())]);
        entries.extend(from_finding(&at_its_worst(finding.clone(), &steps)?, &steps)?);
    }
    let mut dated = entries.into_iter().map(|entry| Ok((time(&entry.at)?, entry))).collect::<Result<Vec<_>, StoreError>>()?;
    dated.retain(|(at, _)| *at >= from);
    dated.sort_by_cached_key(|(at, entry)| (Reverse(*at), entry.id.clone()));
    Ok(dated.into_iter().map(|(_, entry)| entry).collect())
}
