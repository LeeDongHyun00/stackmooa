//! What a problem said when it opened and each time it got worse. A finding only holds its latest title and highest severity, so the
//! timeline needs this to say what was true at the time. The model is scripts/stage1/lib/steps.ts.

use crate::contracts::common::MessageParam;
use crate::contracts::screen::{Finding, FindingStatus};
use crate::store::{States, Step, Steps, StoreError, Told, time};

/// The less of these is left, the worse.
const BETTER_WHEN_HIGH: &str = "evidence.memory_free";

pub fn key_of(finding: &Finding) -> Result<(String, i64), StoreError> {
    Ok((finding.id.clone(), time(&finding.started_at)?))
}

const fn number_of(param: &MessageParam) -> Option<f64> {
    match param {
        MessageParam::Count(value)
        | MessageParam::Percent(value)
        | MessageParam::Times(value)
        | MessageParam::Ms(value)
        | MessageParam::Bytes(value)
        | MessageParam::Days(value)
        | MessageParam::Duration(value) => Some(*value),
        MessageParam::Text(_) | MessageParam::Time(_) | MessageParam::Message(_) | MessageParam::Node(_) | MessageParam::Term(_) => None,
    }
}

/// How bad it is, by the number in the title or else by the first evidence. Only "times" and "percent" in a title say so: a smaller
/// number of days is worse.
fn size_of(told: &Told) -> f64 {
    let in_title = told.title.params.iter().flat_map(|params| params.values()).filter_map(|param| match param {
        MessageParam::Times(value) | MessageParam::Percent(value) => Some(*value),
        _ => None,
    });
    if let Some(size) = in_title.reduce(f64::max) {
        return size;
    }
    let Some(first) = told.evidence.first() else { return f64::NEG_INFINITY };
    let (MessageParam::Count(now) | MessageParam::Ms(now) | MessageParam::Percent(now)) = first.value else { return f64::NEG_INFINITY };
    let before = first.compare.as_ref().and_then(|compare| number_of(&compare.value));
    let is_falling = first.label.key == BETTER_WHEN_HIGH || before.is_some_and(|before| now < before);
    if is_falling { -now } else { now }
}

/// A finished problem says how bad it got, not how it looked just before the end.
pub fn at_its_worst(finding: Finding, steps: &Steps) -> Result<Finding, StoreError> {
    let worst = steps.get(&key_of(&finding)?).and_then(|steps| steps.last()).map(|step| step.worst.clone());
    Ok(match worst.filter(|_| finding.status == FindingStatus::Resolved) {
        Some(Told { title, evidence }) => Finding { severity: finding.peak_severity, title, evidence, ..finding },
        None => finding,
    })
}

fn with_step(steps: &[Step], finding: &Finding) -> Vec<Step> {
    let worst = Told { title: finding.title.clone(), evidence: finding.evidence.clone() };
    let step = |at| Step { at, severity: finding.severity, title: finding.title.clone(), worst: worst.clone() };
    let Some((last, earlier)) = steps.split_last() else { return vec![step(finding.started_at.clone())] };
    // Only a new highest severity counts. A problem that wavers between two severities does not fill the timeline.
    if steps.iter().all(|step| step.severity < finding.severity) {
        return steps.iter().cloned().chain([step(finding.updated_at.clone())]).collect();
    }
    // From two moments that were equally bad the later one is kept. Without a number to compare, that is the last thing it said.
    let is_as_bad = last.severity == finding.severity && (last.worst.title.key != worst.title.key || size_of(&worst) >= size_of(&last.worst));
    if !is_as_bad {
        return steps.to_vec();
    }
    earlier.iter().cloned().chain([Step { worst, ..last.clone() }]).collect()
}

/// To be called with every judgement.
pub fn remember(before: &Steps, states: &States) -> Result<Steps, StoreError> {
    let findings = states.values().filter_map(|entry| entry.finding.as_ref());
    findings
        .map(|finding| {
            let key = key_of(finding)?;
            let steps = match before.get(&key) {
                Some(mine) if finding.status != FindingStatus::Open => mine.clone(),
                mine => with_step(mine.map_or(&[], Vec::as_slice), finding),
            };
            Ok((key, steps))
        })
        .collect()
}
