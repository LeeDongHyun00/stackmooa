//! What people did today, from what the log question and the counter of written rows remembered. Asks nobody and stores nothing.

use std::collections::BTreeMap;

use time::{OffsetDateTime, UtcOffset};

use super::coverage::{Looks, is_good};
use super::read::life::{Act, Kind, Life, STEP_MS};
use super::read::{Written, target, written};
use super::spans::Reach;
use super::watch::{AUTH, Kept, LIFE, METRICS};
use crate::connect::collectors;
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::{NodeKind, Provider};
use crate::contracts::ipc::{AppError, ConnectionStatus, LifeAct, LifeKind, LifeStep, LifeTable, SavesToday, SignsOfLife};
use crate::contracts::rules::Aggregation;
use crate::errors;
use crate::store::{Answer, Labels, MetricQuery, Span, Store, StoreError, iso};

const DAY_MS: i64 = 24 * 60 * 60_000;

/// None if the service has no Supabase project. `day_start`: when today began where this PC is
pub fn today(store: &Store, service_id: &str, now_ms: i64, day_start: i64) -> Result<Option<SignsOfLife>, AppError> {
    let settings = store.service_settings(service_id)?.ok_or_else(errors::not_found)?;
    let projects = store.projects(service_id)?;
    let Some(project) = projects.iter().find(|project| project.provider == Provider::Supabase) else { return Ok(None) };
    let connection = store.connections()?.into_iter().find(|one| Some(&one.id) == project.connection_id.as_ref());
    let refused = match connection.as_ref().map(|one| one.status) {
        Some(ConnectionStatus::Ok) => None,
        Some(ConnectionStatus::Expired) => Some(StatusReason::TokenExpired),
        Some(ConnectionStatus::Invalid) | None => Some(StatusReason::TokenInvalid),
    };
    // What another key could read says nothing about this one, but what was seen stays seen.
    let kept = |id: &str| -> Result<Kept, StoreError> {
        let progress = store.read(|view| view.progress(service_id, id, &format!("supabase@{}", project.alias)))?;
        let mut kept: Kept = progress.and_then(|one| serde_json::from_value(one.cursor).ok()).unwrap_or_default();
        let is_same_key = connection.as_ref().is_some_and(|one| one.secret_ref == kept.key);
        if !is_same_key {
            kept.looks = Looks::default();
        }
        Ok(kept)
    };
    let (life, metrics) = (kept(LIFE)?, kept(METRICS)?);
    let trouble = refused.or_else(|| trouble_of(LIFE, &life.looks, now_ms));
    let is_counted = refused.is_none() && trouble_of(METRICS, &metrics.looks, now_ms).is_none();
    let seen: Life = serde_json::from_value(life.memory).unwrap_or_default();
    let logs = Logs { store, service_id, alias: &project.alias, seen: &seen, reach: &life.reach, auth: kept(AUTH)?.reach };
    let written = written(&metrics.memory);
    let elsewhere = logs.unexplained(&written, day_start)?;
    let day = Day { start: day_start, trouble, written, is_counted, elsewhere };
    Ok(Some(day.signs(&seen, &life.reach, settings.saves_table)?))
}

/// What can explain that the counter of written rows rose
struct Logs<'a> {
    store: &'a Store,
    service_id: &'a str,
    alias: &'a str,
    seen: &'a Life,
    reach: &'a Reach,
    auth: Reach,
}

impl Logs<'_> {
    /// When rows were last written today although nobody signed in, stayed signed in, made an account or uploaded around that time
    fn unexplained(&self, written: &Written, day_start: i64) -> Result<Option<i64>, StoreError> {
        for (from, to) in written.rises.iter().rev().filter(|(from, _)| *from >= day_start) {
            // The counter can tell a little later than the log, and the log knows no more than its steps.
            let around = (from.div_euclid(STEP_MS) * STEP_MS - STEP_MS, (to + STEP_MS - 1).div_euclid(STEP_MS) * STEP_MS);
            if self.is_quiet(around)? {
                return Ok(Some(*to));
            }
        }
        Ok(None)
    }

    fn is_quiet(&self, (from, to): (i64, i64)) -> Result<bool, StoreError> {
        let moves = |act: &Act| act.kind.moves_the_counter() && act.cells.range(from..to).next().is_some();
        let is_read = self.reach.has(from, to) && self.auth.has(from, to);
        if !is_read || self.seen.acts.iter().any(moves) {
            return Ok(false);
        }
        let refreshes = MetricQuery { metric: "auth.token_refreshes".to_owned(), target: target(NodeKind::SupabaseAuth, self.alias).0, dims: Labels::new() };
        let span = Span { agg: Aggregation::Sum, window: to - from, offset: 0, now: to, min_known: 1.0, split: None };
        Ok(self.store.read(|view| view.metric(self.service_id, &refreshes, &span))? == Answer::Known(0.0))
    }
}

fn trouble_of(id: &str, looks: &Looks, now_ms: i64) -> Option<StatusReason> {
    if collectors().iter().any(|one| one.id == id && is_good(one, looks, now_ms)) {
        return None;
    }
    Some(looks.trouble().unwrap_or(StatusReason::NotCheckedYet))
}

struct Day {
    start: i64,
    /// Why the log can't be asked now
    trouble: Option<StatusReason>,
    written: Written,
    /// The counter of written rows is read now.
    is_counted: bool,
    /// When rows were last written that nothing in the logs explains
    elsewhere: Option<i64>,
}

impl Day {
    fn signs(&self, life: &Life, reach: &Reach, chosen: Option<String>) -> Result<SignsOfLife, StoreError> {
        let is_whole = reach.is_whole_since(self.start);
        let some_missing = life.cut_to_ms.is_some_and(|cut| cut > self.start);
        let is_known = is_whole && !some_missing && self.trouble.is_none();
        let calls = life.acts.iter().any(|act| act.kind == Kind::Called && act.cells.range(self.start..).next().is_some());
        let shown = life.acts.iter().filter_map(|act| Some((act.kind.shown()?, act)));
        let mut acts = shown.map(|(kind, act)| self.act(kind, act, is_known)).collect::<Result<Vec<_>, _>>()?;
        acts.sort_by(|a, b| (a.kind, b.count, &a.name).cmp(&(b.kind, a.count, &b.name)));
        let table = chosen.map(|name| LifeTable { name, is_chosen: true });
        Ok(SignsOfLife {
            day_start: iso(self.start)?,
            read_to: reach.up_to_ms().map(iso).transpose()?,
            is_whole,
            some_missing,
            saves: self.saves(&acts, calls, is_whole, some_missing)?,
            acts,
            table: table.or_else(|| life.pick.as_ref().map(|pick| LifeTable { name: pick.name.clone(), is_chosen: false })),
        })
    }

    fn act(&self, kind: LifeKind, act: &Act, is_known: bool) -> Result<LifeAct, StoreError> {
        let steps = act.cells.range(self.start..).fold(BTreeMap::new(), |mut all, (at, count)| {
            let sum: &mut u32 = all.entry(at.div_euclid(STEP_MS) * STEP_MS).or_default();
            *sum = sum.saturating_add(*count);
            all
        });
        let count = steps.values().fold(0_u32, |sum, count| sum.saturating_add(*count));
        let steps = steps.into_iter().map(|(at, count)| Ok(LifeStep { at: iso(at)?, count })).collect::<Result<_, StoreError>>()?;
        Ok(LifeAct {
            kind,
            name: act.name.clone(),
            count: (count > 0 || is_known).then_some(count),
            last_at: iso(act.last_ms)?,
            is_by_server: act.is_by_server(),
            steps,
        })
    }

    fn saves(&self, acts: &[LifeAct], calls: bool, is_whole: bool, some_missing: bool) -> Result<SavesToday, StoreError> {
        if let Some(reason) = self.trouble {
            return Ok(SavesToday::Unknown { reason });
        }
        let has = |kinds: &[LifeKind]| acts.iter().any(|act| kinds.contains(&act.kind) && act.count > Some(0));
        if has(&[LifeKind::Saved]) {
            return Ok(SavesToday::Seen);
        }
        // Something else may lie in what is missing.
        if !is_whole || some_missing {
            let reason = if some_missing { StatusReason::LogLineLimit } else { StatusReason::NotCheckedYet };
            return Ok(SavesToday::Unknown { reason });
        }
        if has(&[LifeKind::Changed, LifeKind::Removed]) {
            return Ok(SavesToday::OnlyChanges);
        }
        if calls {
            return Ok(SavesToday::OnlyFunctions);
        }
        if let Some(last) = self.elsewhere {
            return Ok(SavesToday::WrittenElsewhere { last_at: iso(last)? });
        }
        let stood_since = |since: i64| self.written.rises.last().map_or(since, |(_, to)| since.max(*to)).max(self.start);
        let counter_from = self.written.since_ms.filter(|_| self.is_counted).map(stood_since);
        Ok(SavesToday::NoneSeen { counter_from: counter_from.map(iso).transpose()? })
    }
}

/// When today began where this PC is
pub fn day_start(now_ms: i64) -> i64 {
    midnight_before(now_ms, |at_ms| {
        let offset = OffsetDateTime::from_unix_timestamp(at_ms.div_euclid(1000)).ok().and_then(|at| UtcOffset::local_offset_at(at).ok());
        i64::from(offset.unwrap_or(UtcOffset::UTC).whole_seconds()) * 1000
    })
}

/// On the day the clocks change, midnight had another offset than now.
pub(super) fn midnight_before(now_ms: i64, offset_at: impl Fn(i64) -> i64) -> i64 {
    let day = (now_ms + offset_at(now_ms)).div_euclid(DAY_MS) * DAY_MS;
    let near = day - offset_at(now_ms);
    day - offset_at(near)
}
