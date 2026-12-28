//! What the judging remembers from one minute to the next, and what the user answered.
//!
//! A judgement reads all of it, together with the measured values, from one state of the data, and writes it back in one step.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::convert::{from_json, from_name, json_of, millis, name_of};
use super::full::GivenUp;
use super::snapshot::Snapshot;
use super::{Store, StoreError, locked};
use crate::contracts::common::{IsoTime, ItemId, Message, Severity, StatusReason, TargetId, Verdict};
use crate::contracts::ingest::ObjectLevel;
use crate::contracts::screen;

/// What is known of one rule at one place (and of one group of a list there).
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub verdict: Verdict,
    /// Why, unless the verdict is "clear" or "firing".
    pub reason: Option<StatusReason>,
    /// When the rule was last run, whether it could judge or not.
    pub at: i64,
    /// The value of `worseBy`. It is kept with the answer "I have seen it".
    pub measure: Option<f64>,
    /// Since when the condition of each severity has been true.
    pub pending: BTreeMap<Severity, i64>,
    pub clear_since: Option<i64>,
    pub finding: Option<screen::Finding>,
    /// Problems that would cover this one, but that it once stood before because it was worse.
    pub led_over: BTreeSet<String>,
    /// What an open problem about lost reads is about.
    pub about: Vec<Lost>,
}

/// An item that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lost {
    pub item_id: ItemId,
    pub target: TargetId,
    /// Since when, at the first such moment.
    pub since: Option<i64>,
    /// The last try that is known to have failed. Only a later one can show that it is read again.
    pub failed_at: Option<i64>,
}

/// By the id of the finding: rule, place and group with `|` between them.
pub type States = BTreeMap<String, Entry>;

/// "I have seen it". It outlives the finding if that comes back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ack {
    pub at: i64,
    pub severity: Severity,
    pub measure: Option<f64>,
}

/// By the id of the finding.
pub type Acks = BTreeMap<String, Ack>;

/// The answer to "is this on purpose?" about one object of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntentAnswer {
    pub answer: screen::Answer,
    /// The level the object had then. If it rises, the question is asked again.
    pub level: ObjectLevel,
    pub at: i64,
}

/// By the name of the list and the key of the object.
pub type IntentAnswers = BTreeMap<(String, String), IntentAnswer>;

/// The title and the numbers of one moment. They are kept together so that they never contradict each other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Told {
    pub title: Message,
    pub evidence: Vec<screen::Evidence>,
}

/// What a problem said when it opened, or when it got worse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub at: IsoTime,
    pub severity: Severity,
    pub title: Message,
    /// What was said when it was at its worst at this severity. A finished problem is remembered by it.
    pub worst: Told,
}

/// By the id of the finding and when it first opened: the same problem can come back later.
pub type Steps = BTreeMap<(String, i64), Vec<Step>>;

/// The problems that were on the screen, and not behind another one. Named like `Steps`.
pub type Shown = BTreeSet<(String, i64)>;

/// A problem that no state points to any more: it came back later as a new one, or its place is gone.
#[derive(Debug, Clone, PartialEq)]
pub struct PastFinding {
    pub finding: screen::Finding,
    pub steps: Vec<Step>,
}

/// A time in which one place could not be read. `to` is None while it still can't.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub target: String,
    pub from: i64,
    pub to: Option<i64>,
}

/// The rows that were left out because they can't be read, by table and id. Ids can hold names of the user's service: not for a log.
pub type NotUnderstood = BTreeSet<(&'static str, String)>;

/// Everything about one service that is not measured.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Remembered {
    pub states: States,
    pub acks: Acks,
    pub steps: Steps,
    pub shown: Shown,
    pub unread: Vec<Unread>,
    pub answers: IntentAnswers,
    pub rules_off: BTreeSet<String>,
    pub not_understood: NotUnderstood,
}

/// The parts of a judgement that change with it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Judged {
    pub states: States,
    pub acks: Acks,
    pub steps: Steps,
    pub shown: Shown,
    pub unread: Vec<Unread>,
    /// Earlier problems that were left out of the timeline.
    pub not_understood: NotUnderstood,
}

impl Store {
    /// Reads, judges and writes as one step: nothing else can change what is remembered meanwhile. All of it is written or nothing.
    ///
    /// The work may only ask the snapshot, never the store itself.
    pub fn judge<T>(
        &self,
        service: &str,
        now: i64,
        work: impl FnOnce(&Snapshot<'_>, &Remembered) -> Result<(Judged, T), StoreError>,
    ) -> Result<(T, Vec<GivenUp>), StoreError> {
        let _turn = locked(&self.judging);
        let (before, (after, result)) = self.read(|view| {
            let remembered = view.remembered(service)?;
            let done = work(view, &remembered)?;
            Ok((remembered, done))
        })?;
        let given_up = self.write_or_note(now, |connection| write_judged(connection, service, &before, &after))?;
        Ok((result, given_up))
    }
}

impl Snapshot<'_> {
    pub fn remembered(&self, service: &str) -> Result<Remembered, StoreError> {
        let connection = self.small();
        let mut left_out = NotUnderstood::new();
        let (steps, shown) = read_steps(connection, service, &mut left_out)?;
        Ok(Remembered {
            states: read_states(connection, service, &mut left_out)?,
            acks: read_acks(connection, service, &mut left_out)?,
            steps,
            shown,
            unread: read_unread(connection, service)?,
            answers: read_answers(connection, service, &mut left_out)?,
            rules_off: read_rules_off(connection, service)?,
            not_understood: left_out,
        })
    }

    /// The problems that ended since `from` as they were last shown, without those that a state still points to.
    pub fn past_findings(&self, service: &str, from: i64, is_known: impl Fn(&(String, i64)) -> bool) -> Result<(Vec<PastFinding>, NotUnderstood), StoreError> {
        let mut query = self.small().prepare_cached(
            "SELECT id, opened_ms, body_json, steps_json FROM finding WHERE service_id = ?1 AND was_shown = 1 AND resolved_ms >= ?2 ORDER BY opened_ms, id",
        )?;
        let mut rows = query.query(params![service, from])?;
        let (mut past, mut left_out) = (Vec::new(), NotUnderstood::new());
        while let Some(row) = rows.next()? {
            let key: (String, i64) = (row.get(0)?, row.get(1)?);
            if !is_known(&key) {
                let read = || Ok(PastFinding { finding: finding_from(&row.get::<_, String>(2)?)?, steps: steps_from(&row.get::<_, String>(3)?)? });
                past.extend(understood(read(), "finding", &key.0, &mut left_out));
            }
        }
        Ok((past, left_out))
    }
}

/// One row that a newer version or a fault wrote differently must not stop the judging of everything else. A file that can't be read at all fails before this.
fn understood<T>(read: Result<T, StoreError>, table: &'static str, id: &str, left_out: &mut NotUnderstood) -> Option<T> {
    if read.is_err() {
        left_out.insert((table, id.to_owned()));
    }
    read.ok()
}

/// With all its times: one that can't be read would only be noticed in the middle of the judging.
fn finding_from(body: &str) -> Result<screen::Finding, StoreError> {
    let finding: screen::Finding = from_json(body)?;
    let others = [&finding.resolved_at, &finding.unconfirmed_since, &finding.folded_at].into_iter().flatten();
    for at in [&finding.started_at, &finding.updated_at].into_iter().chain(others) {
        time(at)?;
    }
    Ok(finding)
}

fn steps_from(text: &str) -> Result<Vec<Step>, StoreError> {
    let steps: Vec<Step> = from_json(text)?;
    steps.iter().try_for_each(|step| time(&step.at).map(drop))?;
    Ok(steps)
}

/// The problem (f) that a state (s) points to.
const ITS_FINDING: &str = "f.service_id = s.service_id AND f.opened_ms = s.opened_ms AND f.id = s.rule_id || '|' || s.target_id || s.group_key";

/// Without its problem a state keeps since when the condition has been true, so the next judgement opens the problem again.
fn read_states(connection: &Connection, service: &str, left_out: &mut NotUnderstood) -> Result<States, StoreError> {
    let mut query = connection.prepare_cached(&format!(
        "SELECT s.rule_id, s.target_id, s.group_key, s.verdict, s.reason, s.judged_ms, s.measure, s.pending_json, s.clear_ms, s.led_over_json, f.body_json, s.about_json, s.opened_ms
         FROM rule_state s LEFT JOIN finding f ON {ITS_FINDING}
         WHERE s.service_id = ?1"
    ))?;
    let mut rows = query.query([service])?;
    let mut states = States::new();
    while let Some(row) = rows.next()? {
        let id = format!("{}{}", id_of(&row.get::<_, String>(0)?, &row.get::<_, String>(1)?, None), row.get::<_, String>(2)?);
        let finding = match row.get::<_, Option<String>>(10)? {
            Some(body) => understood(finding_from(&body), "finding", &id, left_out),
            None => {
                if row.get::<_, Option<i64>>(12)?.is_some() {
                    left_out.insert(("finding", id.clone()));
                }
                None
            }
        };
        let read = || {
            Ok(Entry {
                verdict: from_name(row.get(3)?)?,
                reason: row.get::<_, Option<String>>(4)?.map(from_name).transpose()?,
                at: row.get(5)?,
                measure: row.get(6)?,
                pending: from_json(&row.get::<_, String>(7)?)?,
                clear_since: row.get(8)?,
                led_over: from_json(&row.get::<_, String>(9)?)?,
                finding,
                about: from_json(&row.get::<_, String>(11)?)?,
            })
        };
        if let Some(entry) = understood(read(), "rule_state", &id, left_out) {
            states.insert(id, entry);
        }
    }
    Ok(states)
}

fn read_acks(connection: &Connection, service: &str, left_out: &mut NotUnderstood) -> Result<Acks, StoreError> {
    let mut query = connection.prepare_cached("SELECT finding_id, severity_then, measure_then, answered_ms FROM finding_ack WHERE service_id = ?1")?;
    let mut rows = query.query([service])?;
    let mut acks = Acks::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let read = || Ok(Ack { severity: from_name(row.get(1)?)?, measure: row.get(2)?, at: row.get(3)? });
        if let Some(ack) = understood(read(), "finding_ack", &id, left_out) {
            acks.insert(id, ack);
        }
    }
    Ok(acks)
}

/// Only of the problems that a state points to. Those of older ones stay in the table for the history.
fn read_steps(connection: &Connection, service: &str, left_out: &mut NotUnderstood) -> Result<(Steps, Shown), StoreError> {
    let mut query = connection.prepare_cached(&format!(
        "SELECT f.id, f.opened_ms, f.steps_json, f.was_shown FROM rule_state s JOIN finding f ON {ITS_FINDING}
         WHERE s.service_id = ?1"
    ))?;
    let mut rows = query.query([service])?;
    let (mut steps, mut shown) = (Steps::new(), Shown::new());
    while let Some(row) = rows.next()? {
        let key: (String, i64) = (row.get(0)?, row.get(1)?);
        if row.get(3)? {
            shown.insert(key.clone());
        }
        let told: Vec<Step> = understood(steps_from(&row.get::<_, String>(2)?), "finding", &key.0, left_out).unwrap_or_default();
        if !told.is_empty() {
            steps.insert(key, told);
        }
    }
    Ok((steps, shown))
}

fn read_unread(connection: &Connection, service: &str) -> Result<Vec<Unread>, StoreError> {
    let mut query = connection.prepare_cached("SELECT target_id, from_ms, to_ms FROM unread_time WHERE service_id = ?1 ORDER BY from_ms, target_id")?;
    let rows = query.query_map([service], |row| Ok(Unread { target: row.get(0)?, from: row.get(1)?, to: row.get(2)? }))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn read_answers(connection: &Connection, service: &str, left_out: &mut NotUnderstood) -> Result<IntentAnswers, StoreError> {
    let mut query = connection.prepare_cached("SELECT set_name, object_key, answer, level_then, answered_ms FROM intent_answer WHERE service_id = ?1")?;
    let mut rows = query.query([service])?;
    let mut answers = IntentAnswers::new();
    while let Some(row) = rows.next()? {
        let key: (String, String) = (row.get(0)?, row.get(1)?);
        let read = || Ok(IntentAnswer { answer: from_name(row.get(2)?)?, level: from_name(row.get(3)?)?, at: row.get(4)? });
        if let Some(answer) = understood(read(), "intent_answer", &format!("{}|{}", key.0, key.1), left_out) {
            answers.insert(key, answer);
        }
    }
    Ok(answers)
}

fn read_rules_off(connection: &Connection, service: &str) -> Result<BTreeSet<String>, StoreError> {
    let mut query = connection.prepare_cached("SELECT rule_id FROM rule_off WHERE service_id = ?1")?;
    let rows = query.query_map([service], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The id of a finding, which is also the key of its state.
pub fn id_of(rule: &str, target: &str, group: Option<&str>) -> String {
    match group {
        Some(group) => format!("{rule}|{target}|{group}"),
        None => format!("{rule}|{target}"),
    }
}

/// The rule, the place and the group of an id. The group can hold any sign.
pub fn parts_of(id: &str) -> Option<(&str, &str, Option<&str>)> {
    let (rule, rest) = id.split_once('|')?;
    Some(match rest.split_once('|') {
        Some((target, group)) => (rule, target, Some(group)),
        None => (rule, rest, None),
    })
}

/// Empty without a group. A group can have an empty name, so its name comes after a line.
fn group_column(group: Option<&str>) -> String {
    group.map_or_else(String::new, |group| format!("|{group}"))
}

fn write_judged(connection: &Connection, service: &str, before: &Remembered, after: &Judged) -> Result<(), StoreError> {
    let transaction = connection.unchecked_transaction()?;
    let unreadable = before.not_understood.iter().filter(|(table, _)| *table == "rule_state").map(|(_, id)| id);
    for id in before.states.keys().chain(unreadable).filter(|id| !after.states.contains_key(*id)) {
        let (rule, target, group) = parts(id)?;
        transaction.prepare_cached("DELETE FROM rule_state WHERE service_id = ?1 AND rule_id = ?2 AND target_id = ?3 AND group_key = ?4")?.execute(params![
            service,
            rule,
            target,
            group_column(group)
        ])?;
    }
    for (id, entry) in &after.states {
        let known = before.states.get(id);
        if let Some(finding) = entry.finding.as_ref().filter(|finding| known.and_then(|known| known.finding.as_ref()) != Some(*finding)) {
            write_finding(&transaction, service, finding)?;
        }
        if known != Some(entry) {
            write_state(&transaction, service, id, entry)?;
        }
    }
    for id in before.acks.keys().filter(|id| !after.acks.contains_key(*id)) {
        transaction.prepare_cached("DELETE FROM finding_ack WHERE service_id = ?1 AND finding_id = ?2")?.execute([service, id])?;
    }
    for (id, ack) in after.acks.iter().filter(|(id, ack)| before.acks.get(*id) != Some(ack)) {
        transaction
            .prepare_cached(
                "INSERT INTO finding_ack (service_id, finding_id, severity_then, measure_then, answered_ms) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (service_id, finding_id) DO UPDATE SET
                     severity_then = excluded.severity_then, measure_then = excluded.measure_then, answered_ms = excluded.answered_ms",
            )?
            .execute(params![service, id, name_of(&ack.severity)?, ack.measure, ack.at])?;
    }
    for (key @ (id, opened), steps) in &after.steps {
        if before.steps.get(key) != Some(steps) {
            transaction.prepare_cached("UPDATE finding SET steps_json = ?4 WHERE service_id = ?1 AND id = ?2 AND opened_ms = ?3")?.execute(params![
                service,
                id,
                opened,
                json_of(steps)?
            ])?;
        }
    }
    // Of a problem that no state points to any more it stays as it was.
    for finding in after.states.values().filter_map(|entry| entry.finding.as_ref()) {
        let key = (finding.id.clone(), time(&finding.started_at)?);
        let is_shown = after.shown.contains(&key);
        if is_shown != before.shown.contains(&key) {
            transaction
                .prepare_cached("UPDATE finding SET was_shown = ?4 WHERE service_id = ?1 AND id = ?2 AND opened_ms = ?3")?
                .execute(params![service, key.0, key.1, is_shown])?;
        }
    }
    write_unread(&transaction, service, &before.unread, &after.unread)?;
    Ok(transaction.commit()?)
}

fn write_unread(connection: &Connection, service: &str, before: &[Unread], after: &[Unread]) -> Result<(), StoreError> {
    for gone in before.iter().filter(|one| !after.contains(one)) {
        connection.prepare_cached("DELETE FROM unread_time WHERE service_id = ?1 AND target_id = ?2 AND from_ms = ?3")?.execute(params![
            service,
            gone.target,
            gone.from
        ])?;
    }
    for new in after.iter().filter(|one| !before.contains(one)) {
        connection
            .prepare_cached(
                "INSERT INTO unread_time (service_id, target_id, from_ms, to_ms) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (service_id, target_id, from_ms) DO UPDATE SET to_ms = excluded.to_ms",
            )?
            .execute(params![service, new.target, new.from, new.to])?;
    }
    Ok(())
}

fn parts(id: &str) -> Result<(&str, &str, Option<&str>), StoreError> {
    parts_of(id).ok_or_else(|| StoreError::Other("the id of a finding has no place".to_owned()))
}

fn write_state(connection: &Connection, service: &str, id: &str, entry: &Entry) -> Result<(), StoreError> {
    let (rule, target, group) = parts(id)?;
    let opened = entry.finding.as_ref().map(|finding| time(&finding.started_at)).transpose()?;
    connection
        .prepare_cached(
            "INSERT INTO rule_state (service_id, rule_id, target_id, group_key, verdict, reason, judged_ms, measure, pending_json, clear_ms, led_over_json, opened_ms, about_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT (service_id, rule_id, target_id, group_key) DO UPDATE SET
                 verdict = excluded.verdict, reason = excluded.reason, judged_ms = excluded.judged_ms, measure = excluded.measure,
                 pending_json = excluded.pending_json, clear_ms = excluded.clear_ms, led_over_json = excluded.led_over_json, opened_ms = excluded.opened_ms,
                 about_json = excluded.about_json",
        )?
        .execute(params![
            service,
            rule,
            target,
            group_column(group),
            name_of(&entry.verdict)?,
            entry.reason.as_ref().map(name_of).transpose()?,
            entry.at,
            entry.measure,
            json_of(&entry.pending)?,
            entry.clear_since,
            json_of(&entry.led_over)?,
            opened,
            json_of(&entry.about)?
        ])?;
    Ok(())
}

/// The whole finding stands in `body_json`. The columns repeat what is searched for.
fn write_finding(connection: &Connection, service: &str, finding: &screen::Finding) -> Result<(), StoreError> {
    connection
        .prepare_cached(
            "INSERT INTO finding (service_id, id, opened_ms, rule_id, source_id, nature, severity, confidence, status, body_json, updated_ms, resolved_ms,
                 reopened, unconfirmed_ms, folded_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
             ON CONFLICT (service_id, id, opened_ms) DO UPDATE SET
                 severity = excluded.severity, confidence = excluded.confidence, status = excluded.status, body_json = excluded.body_json,
                 updated_ms = excluded.updated_ms, resolved_ms = excluded.resolved_ms, reopened = excluded.reopened,
                 unconfirmed_ms = excluded.unconfirmed_ms, folded_ms = excluded.folded_ms",
        )?
        .execute(params![
            service,
            finding.id,
            time(&finding.started_at)?,
            finding.rule_id,
            name_of(&finding.source)?,
            name_of(&finding.nature)?,
            name_of(&finding.severity)?,
            name_of(&finding.confidence)?,
            name_of(&finding.status)?,
            json_of(finding)?,
            time(&finding.updated_at)?,
            finding.resolved_at.as_ref().map(time).transpose()?,
            finding.reopened,
            finding.unconfirmed_since.as_ref().map(time).transpose()?,
            finding.folded_at.as_ref().map(time).transpose()?
        ])?;
    Ok(())
}

pub fn time(text: &crate::contracts::common::IsoTime) -> Result<i64, StoreError> {
    millis(text).ok_or_else(|| StoreError::Other("a time of a finding can't be read".to_owned()))
}
