//! "I have seen it": what the answer covers, and when it stops to count.

use std::collections::BTreeSet;

use super::engine::{Input, REOPEN, is_off};
use crate::contracts::common::Severity;
use crate::contracts::screen::FindingStatus;
use crate::store::{Ack, Acks, States, StoreError, time};

/// Worse means this many times the value at the time of the answer.
const WORSE_TIMES: f64 = 2.0;
/// What already failed half of the time can't double. This much more, with only half of the successes left, counts as worse too.
const WORSE_POINTS: f64 = 0.2;
/// Below this share of failures at the time of the answer the place counts as one that always fails a little, and the answer stays after the end.
const CHRONIC_BELOW: f64 = 0.1;
/// Two rules that look at the same failures: an answer to one also counts for the other.
const SHARED: [&str; 2] = ["a-10.errors-up", "a-10.failing-now"];

/// The answer that counts for a finding, by its key.
fn key_for(acks: &Acks, id: &str) -> Option<String> {
    if acks.contains_key(id) {
        return Some(id.to_owned());
    }
    let mut parts = id.split('|');
    let (rule, target) = (parts.next()?, parts.next()?);
    if !SHARED.contains(&rule) {
        return None;
    }
    SHARED.iter().map(|other| format!("{other}|{target}")).find(|key| acks.contains_key(key))
}

pub fn ack_for(input: &Input<'_>, before: &States, id: &str) -> Option<Ack> {
    let key = key_for(input.acks, id)?;
    let ack = *input.acks.get(&key)?;
    if key == id {
        return Some(ack);
    }
    // A rule that is off can't see whether it got worse. Its answer must not silence another rule.
    let answered = key.split('|').next()?;
    if input.rules.iter().any(|rule| rule.id == answered && is_off(input, rule)) {
        return None;
    }
    // Each rule looks at another span, so "twice as bad" is asked of the rule that was answered.
    let measure = before.get(&key).and_then(|entry| entry.measure);
    acknowledged_at(Some(&ack), ack.severity, measure).map(|_| Ack { measure: None, ..ack })
}

fn has_worsened(measure: f64, before: f64) -> bool {
    if before <= 0.0 {
        return false;
    }
    measure >= WORSE_TIMES * before || (measure <= 1.0 && measure > before + WORSE_POINTS && 1.0 - measure < (1.0 - before) / WORSE_TIMES)
}

/// When it was answered. None if it got worse since then.
pub fn acknowledged_at(ack: Option<&Ack>, severity: Severity, measure: Option<f64>) -> Option<i64> {
    let ack = ack?;
    let is_worse = severity > ack.severity || measure.zip(ack.measure).is_some_and(|(measure, before)| has_worsened(measure, before));
    (!is_worse).then_some(ack.at)
}

/// The answers that still count after a judgement. Those of a problem that got worse or ended an hour ago go, or the next failure would stay silent.
pub fn keep(acks: &Acks, states: &States, now: i64) -> Result<Acks, StoreError> {
    let mut going = BTreeSet::new();
    let mut dropped = BTreeSet::new();
    for (id, entry) in states {
        let Some(finding) = &entry.finding else { continue };
        let is_open = finding.status == FindingStatus::Open;
        let ended = finding.resolved_at.as_ref().map(time).transpose()?;
        if is_open || ended.is_some_and(|ended| now - ended <= REOPEN) {
            going.extend(key_for(acks, id));
        }
        if is_open && finding.acknowledged_at.is_none() {
            dropped.extend(key_for(acks, id));
        }
    }
    let is_chronic = |ack: &Ack| ack.measure.is_some_and(|measure| measure < CHRONIC_BELOW);
    let stays = |id: &String, ack: &Ack| !dropped.contains(id) && (going.contains(id) || is_chronic(ack));
    Ok(acks.iter().filter(|(id, ack)| stays(id, ack)).map(|(id, ack)| (id.clone(), *ack)).collect())
}
