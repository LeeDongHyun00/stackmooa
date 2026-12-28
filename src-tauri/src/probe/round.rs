//! Once a minute every site is looked at, and once a day for open files. What came is stored together with how the look went.

use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use tokio::task::JoinSet;

use super::domains::Domains;
use super::prober::{Hour, Prober, Tools};
use super::site::{Opening, Seen};
use super::tally::{Tallies, no_domain};
use super::told::Told;
use crate::budget::{Gate, Moment, Share};
use crate::contracts::SchemaVersion;
use crate::contracts::common::{ItemId, StatusReason, TargetId};
use crate::contracts::ingest::{IngestBatch, IngestItem, IngestSource, Provider, SourceKind};
use crate::contracts::ipc::{AppError, ServiceSettings};
use crate::store::{Incoming, Progress, Store, StoreError, StoredProject, TakeInError, iso};

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
/// Three pauses, but no less than ten minutes
const SITE_IS_GOOD_FOR_MS: i64 = 10 * MINUTE_MS;
const FILES_ARE_GOOD_FOR_MS: i64 = 3 * DAY_MS;
/// With the main one ten are looked at in one minute.
const MOST_OTHERS: usize = 9;
const LOOK: &str = "probe.site";
const FILES: &str = "probe.exposed_files";
const DOMAINS: &str = "vercel.domains";
/// What one look at a site is about
const SITE_ITEMS: [ItemId; 3] = [ItemId::In1, ItemId::In2, ItemId::In3];

/// Where in the records a site stands
#[derive(Debug, Clone)]
pub struct Spot {
    service_id: String,
    /// Of the project at Vercel, as the collectors write it: vercel@w
    project: String,
    target: TargetId,
}

impl Spot {
    fn is_of(&self, project: &StoredProject) -> bool {
        project.provider == Provider::Vercel && self.project == format!("vercel@{}", project.alias)
    }
}

/// Everything that has to be known about one site before it is looked at
#[derive(Debug, Clone)]
pub struct Site {
    spot: Spot,
    domains: Domains,
    settings: ServiceSettings,
}

/// A site nobody can look at, and why
type Unwatched = (Spot, StatusReason);

#[derive(Default)]
pub struct Sites {
    tools: Option<Arc<Tools>>,
    /// The minute of the last round. Each has one look, so that no minute is missing and none is counted twice.
    minute: Option<i64>,
    turn: usize,
    looks: JoinSet<()>,
    others: JoinSet<()>,
    files: JoinSet<()>,
}

impl Sites {
    /// Called every second. `now_ms`: the right time. It has to run inside the runtime.
    pub fn tick(&mut self, store: &Arc<Store>, gate: impl FnOnce() -> Result<Arc<Gate>, AppError>, now_ms: i64) {
        while self.looks.try_join_next().is_some() {}
        while self.others.try_join_next().is_some() {}
        while self.files.try_join_next().is_some() {}
        let minute = now_ms.div_euclid(MINUTE_MS);
        if self.minute == Some(minute) || !self.looks.is_empty() {
            return;
        }
        self.minute = Some(minute);
        let Some(prober) = self.prober(gate) else { return };
        let (sites, others) = sites(store, now_ms).unwrap_or_else(|error| {
            log::warn!("no site is looked at: {error}");
            Default::default()
        });
        for (spot, reason) in others {
            if let Err(error) = say_nobody_looks(store, &spot, reason, now_ms) {
                log::warn!("that a site is not looked at could not be noted: {error}");
            }
        }
        let hour = Hour(Moment { wall_ms: now_ms, ..prober.now() });
        self.turn = self.turn.wrapping_add(1);
        if self.others.is_empty() {
            self.others.spawn(look_at_others(Arc::clone(&prober), Arc::clone(store), sites.clone(), hour, self.turn));
        }
        for site in sites {
            if self.files.is_empty() && files_are_due(store, &site.spot, now_ms) {
                self.files.spawn(look_for_files(Arc::clone(&prober), Arc::clone(store), site.clone(), hour));
            }
            self.looks.spawn(look(Arc::clone(&prober), Arc::clone(store), site, hour));
        }
    }

    /// The gate is asked for each time: it may be another one by now.
    fn prober(&mut self, gate: impl FnOnce() -> Result<Arc<Gate>, AppError>) -> Option<Arc<Prober>> {
        if self.tools.is_none() {
            self.tools = Tools::new().map_err(|error| log::error!("{error}")).ok().map(Arc::new);
        }
        Some(Arc::new(Prober::new(Arc::clone(self.tools.as_ref()?), gate().ok()?)))
    }
}

/// The sites that can be looked at, and why the others can't. A key that ran out changes nothing: a site is looked at without one.
pub fn sites(store: &Store, now_ms: i64) -> Result<(Vec<Site>, Vec<Unwatched>), StoreError> {
    let (mut sites, mut others) = (Vec::new(), Vec::new());
    let Some(service) = store.service()? else { return Ok((sites, others)) };
    let settings = store.service_settings(&service.id)?.unwrap_or_default();
    for project in store.projects(&service.id)?.into_iter().filter(|project| project.provider == Provider::Vercel) {
        let name = format!("vercel@{}", project.alias);
        let list = store.read(|view| view.progress(&service.id, DOMAINS, &name))?;
        let spot = Spot { service_id: service.id.clone(), project: name, target: TargetId(format!("site@{}", project.alias)) };
        // Without a connection the user no longer wants it to be watched.
        if project.connection_id.is_none() {
            others.push((spot, StatusReason::NotConnected));
            continue;
        }
        match list.as_ref().and_then(|list| Domains::from_cursor(&list.cursor, now_ms)) {
            Some(domains) => sites.push(Site { spot, domains, settings: settings.clone() }),
            None => others.push((spot, list.as_ref().and_then(why_unread).unwrap_or(StatusReason::NotCheckedYet))),
        }
    }
    Ok((sites, others))
}

/// Why nobody knows the domains
fn why_unread(list: &Progress) -> Option<StatusReason> {
    serde_json::from_value(list.cursor.pointer("/looks/reason")?.clone()).ok()
}

/// Said once. What was seen before counts no longer.
pub fn say_nobody_looks(store: &Store, spot: &Spot, reason: StatusReason, now_ms: i64) -> Result<(), TakeInError> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    for (collector, items) in [(LOOK, &SITE_ITEMS[..]), (FILES, &[ItemId::Se5])] {
        let progress = progress(store, spot, collector)?;
        let before = Tallies::from_cursor(&progress.cursor);
        if items.iter().all(|item| before.is_stopped(*item, reason)) {
            continue;
        }
        let tallies = items.iter().fold(before, |tallies, item| tallies.stopped(*item, reason, now_ms));
        let rows = items.iter().map(|item| tallies.coverage(*item, &spot.target, 0, now_ms)).collect::<Result<_, _>>()?;
        // Due as soon as somebody can look again.
        write(store, spot, collector, rows, Some(progress.on_to(tallies.to_cursor(), now_ms, 0)), now_ms)?;
    }
    Ok(())
}

/// What the look at a site came to
struct Online {
    is_so: Option<bool>,
    /// Why nothing can be said, if it isn't
    reason: StatusReason,
}

async fn look(prober: Arc<Prober>, store: Arc<Store>, site: Site, hour: Hour) {
    if let Err(error) = try_to_look(&prober, &store, &site, hour).await {
        log::warn!("what was seen of the site is not stored: {error}");
    }
}

pub async fn try_to_look(prober: &Prober, store: &Store, site: &Site, hour: Hour) -> Result<(), TakeInError> {
    let spot = &site.spot;
    let now_ms = hour.0.wall_ms;
    let Some(main) = site.domains.main(site.settings.main_domain.as_deref()) else {
        // On a page of the list nobody read there may be one.
        let items = if site.domains.is_whole { without_domain(&spot.target, &SITE_ITEMS, now_ms)? } else { Vec::new() };
        let progress = progress(store, spot, LOOK)?.on_to(Value::Null, now_ms + MINUTE_MS, 0);
        return store_look(store, spot, LOOK, items, Some(progress), now_ms);
    };
    let keyword = site.settings.site_keyword.as_deref();
    let Some(mut seen) = prober.look(&site.domains, main, keyword, Share::Detail, hour).await else { return Ok(()) };
    let mut health = match &site.settings.health_path {
        Some(path) => prober.is_healthy(main, path, hour).await,
        None => None,
    };
    let is_answered = seen.is_answered || matches!(health, Some(Ok(_)));
    let progress = progress(store, spot, LOOK)?;
    let before = Tallies::from_cursor(&progress.cursor);
    let silent_since_ms = before.silent_since_ms(ItemId::In1).unwrap_or(now_ms);
    let online = is_online(prober, store, spot, (is_answered, silent_since_ms), hour).await;
    if online.is_so == Some(true) && !is_answered {
        if matches!(seen.opening, Opening::Down(_)) {
            seen = prober.settle(seen, &site.domains, main, keyword, hour).await;
        }
        if let (Some(Err(_)), Some(path)) = (&health, &site.settings.health_path) {
            health = prober.is_healthy(main, path, hour).await;
        }
    }
    let mut told = Told::about(&spot.target, None, now_ms);
    told.has_health_path(site.settings.health_path.is_some())?;
    let mut items = Vec::new();
    if let Some(is_online) = online.is_so {
        told.seen(&seen, is_online)?;
        match health {
            Some(Ok(is_healthy)) => told.yes_or_no("probe.health_ok", is_healthy)?,
            Some(Err(_)) if is_online => told.yes_or_no("probe.health_ok", false)?,
            _ => {}
        }
        if is_online || online.reason == StatusReason::NetworkDown {
            let client = TargetId("client".to_owned());
            let mut control = Told::about(&client, None, now_ms);
            control.yes_or_no("probe.control_ok", is_online)?;
            items.extend(control.items);
        }
    }
    items.extend(told.items);
    let tallies = tally(before, &seen, &online, now_ms);
    for item in SITE_ITEMS {
        items.push(tallies.coverage(item, &spot.target, SITE_IS_GOOD_FOR_MS, now_ms)?);
    }
    let failures = tallies.failures(ItemId::In1);
    store_look(store, spot, LOOK, items, Some(progress.on_to(tallies.to_cursor(), now_ms + MINUTE_MS, failures)), now_ms)
}

/// The other domains, for the card. No rule reads them, so they get what the main ones left of the requests, and may take longer
/// than a minute.
async fn look_at_others(prober: Arc<Prober>, store: Arc<Store>, sites: Vec<Site>, hour: Hour, turn: usize) {
    for site in sites {
        if let Err(error) = try_to_look_at_others(&prober, &store, &site, hour, turn).await {
            log::warn!("what was seen of the other domains is not stored: {error}");
        }
    }
}

pub async fn try_to_look_at_others(prober: &Prober, store: &Store, site: &Site, hour: Hour, turn: usize) -> Result<(), TakeInError> {
    let Some(main) = site.domains.main(site.settings.main_domain.as_deref()) else { return Ok(()) };
    for domain in site.domains.others(main, MOST_OTHERS, turn) {
        let start = prober.now();
        // The time of the look, not of the round: one that waited long is not older for it.
        let at_ms = hour.at(start);
        let Some(seen) = prober.look(&site.domains, domain, None, Share::Backfill, hour).await else { break };
        if !seen.is_answered && prober.is_online(start, hour).await != Some(true) {
            break;
        }
        let mut told = Told::about(&site.spot.target, Some(domain), at_ms);
        told.seen(&seen, true)?;
        store_look(store, &site.spot, LOOK, told.items, None, at_ms)?;
    }
    Ok(())
}

async fn is_online(prober: &Prober, store: &Store, spot: &Spot, (is_answered, silent_since_ms): (bool, i64), hour: Hour) -> Online {
    let start = prober.now();
    if is_answered {
        return Online { is_so: Some(true), reason: StatusReason::NotCheckedYet };
    }
    let is_so = prober.is_online(start, hour).await;
    let is_only_us = is_so == Some(false) && somebody_answered(store, spot, silent_since_ms, hour.0.wall_ms);
    Online { is_so, reason: if is_only_us { StatusReason::BlockedOnTheWay } else { StatusReason::NetworkDown } }
}

/// Whether a provider answered since the first look that nobody answered. Then the internet is there, and only the direct way out is closed: this PC
/// needs a proxy, and through that a site can't be judged.
fn somebody_answered(store: &Store, spot: &Spot, since_ms: i64, now_ms: i64) -> bool {
    let coverage = store.read(|view| view.coverage(&spot.service_id, now_ms + MINUTE_MS)).unwrap_or_default();
    coverage.iter().any(|one| one.target != spot.target && one.success_ms.is_some_and(|at_ms| at_ms > since_ms))
}

/// Whether each item could be read
fn tally(tallies: Tallies, seen: &Seen, online: &Online, now_ms: i64) -> Tallies {
    let Some(is_online) = online.is_so else {
        // Nobody knows whose fault it is, unless the look itself says it.
        let reason = if let Opening::Unknown(reason) = seen.opening { reason } else { StatusReason::Timeout };
        let nothing = |tallies: Tallies, item| tallies.with(item, Err(reason), now_ms);
        return SITE_ITEMS.into_iter().fold(tallies, nothing);
    };
    let ours = if is_online { StatusReason::Timeout } else { online.reason };
    let opened = match seen.opening {
        Opening::Unknown(reason) => Err(reason),
        Opening::Down(_) if !is_online => Err(ours),
        Opening::Up | Opening::Down(_) => Ok(()),
    };
    let shown = match (seen.shown, seen.opening) {
        (Some(_), _) if is_online => Ok(()),
        (None, Opening::Unknown(reason)) => Err(reason),
        _ => Err(ours),
    };
    let leads = match seen.leads {
        Ok(super::site::Leads::Nowhere) if !is_online => Err(ours),
        Err(StatusReason::Timeout) => Err(ours),
        leads => leads.map(|_| ()),
    };
    tallies.with(ItemId::In1, opened, now_ms).with(ItemId::In2, shown, now_ms).with(ItemId::In3, leads, now_ms)
}

fn files_are_due(store: &Store, spot: &Spot, now_ms: i64) -> bool {
    progress(store, spot, FILES).is_ok_and(|progress| !(1..=DAY_MS).contains(&(progress.next_ms - now_ms)))
}

async fn look_for_files(prober: Arc<Prober>, store: Arc<Store>, site: Site, hour: Hour) {
    if let Err(error) = try_to_look_for_files(&prober, &store, &site, hour).await {
        log::warn!("what was seen of the files is not stored: {error}");
    }
}

pub async fn try_to_look_for_files(prober: &Prober, store: &Store, site: &Site, hour: Hour) -> Result<(), TakeInError> {
    let spot = &site.spot;
    let now_ms = hour.0.wall_ms;
    let before = progress(store, spot, FILES)?;
    let Some(main) = site.domains.main(site.settings.main_domain.as_deref()) else {
        let items = if site.domains.is_whole { without_domain(&spot.target, &[ItemId::Se5], now_ms)? } else { Vec::new() };
        return store_look(store, spot, FILES, items, Some(before.on_to(Value::Null, now_ms + HOUR_MS, 0)), now_ms);
    };
    let found = match nowhere() {
        Some(path) => prober.files(main, &path, hour).await,
        None => Err(StatusReason::NotCheckedYet),
    };
    let mut told = Told::about(&spot.target, None, now_ms);
    if let Ok(found) = &found
        && (found.but.is_none() || !found.open.is_empty())
    {
        told.files(&found.open, found.but.is_none())?;
    }
    let read = found.as_ref().map_err(|reason| *reason).and_then(|found| found.but.map_or(Ok(()), Err));
    // A file that was found open is told whatever became of the other paths. The list says itself that it isn't whole.
    let has_open = found.is_ok_and(|found| !found.open.is_empty());
    let is_quiet = read.is_ok() && !has_open;
    let read = if has_open { Ok(()) } else { read };
    let tallies = Tallies::from_cursor(&before.cursor).with(ItemId::Se5, read, now_ms);
    let mut items = told.items;
    items.push(tallies.coverage(ItemId::Se5, &spot.target, FILES_ARE_GOOD_FOR_MS, now_ms)?);
    // Whoever closes an open file should not have to wait until tomorrow to hear that it worked.
    let failures = tallies.failures(ItemId::Se5);
    let next_ms = now_ms + if is_quiet { DAY_MS } else { HOUR_MS };
    store_look(store, spot, FILES, items, Some(before.on_to(tallies.to_cursor(), next_ms, failures)), now_ms)
}

/// A path nobody has ever put a file at
fn nowhere() -> Option<String> {
    let number = getrandom::u64().map_err(|error| log::error!("there are no random numbers: {error}")).ok()?;
    Some(format!("/stackmooa-{number:016x}"))
}

fn without_domain(target: &TargetId, items: &[ItemId], now_ms: i64) -> Result<Vec<IngestItem>, StoreError> {
    items.iter().map(|item| no_domain(*item, target, now_ms)).collect()
}

fn progress(store: &Store, spot: &Spot, collector: &str) -> Result<Progress, StoreError> {
    let stored = store.read(|view| view.progress(&spot.service_id, collector, &spot.project))?;
    Ok(stored.unwrap_or_else(|| Progress {
        collector_id: collector.to_owned(),
        target_id: spot.project.clone(),
        next_ms: 0,
        cursor: Value::Null,
        follows: Value::Null,
        failures: 0,
    }))
}

/// Whoever writes asks first whether the connection is there. Nobody may write between the two, or a look that was on its way would come
/// after the note that nobody looks any more.
static WRITING: Mutex<()> = Mutex::new(());

/// What a look saw. Nothing if the connection was taken away in the meantime.
fn store_look(store: &Store, spot: &Spot, collector: &str, items: Vec<IngestItem>, progress: Option<Progress>, now_ms: i64) -> Result<(), TakeInError> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let is_watched = store.projects(&spot.service_id)?.iter().any(|one| spot.is_of(one) && one.connection_id.is_some());
    if is_watched { write(store, spot, collector, items, progress, now_ms) } else { Ok(()) }
}

fn write(store: &Store, spot: &Spot, collector: &str, items: Vec<IngestItem>, progress: Option<Progress>, now_ms: i64) -> Result<(), TakeInError> {
    if items.is_empty() && progress.is_none() {
        return Ok(());
    }
    let source = IngestSource { kind: SourceKind::Live, collector: collector.to_owned() };
    let batch = IngestBatch { schema_version: SchemaVersion, source, sent_at: iso(now_ms)?, items };
    store.take_in(Incoming { service_id: spot.service_id.clone(), batch, progress }, now_ms)?;
    Ok(())
}
