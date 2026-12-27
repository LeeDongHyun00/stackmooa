//! What is due, and what came of it. Knows nothing of the network, so every case can be tried without one.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::coverage::{self, Looks, Read};
use super::read::{self, Asked, Cells, CheckAnswer, Found, OwnChecks, Unread};
use super::spans::{self, Reach};
use super::timing::{Timing, longest_pause};
use crate::budget::{Moment, Share};
use crate::connect::{Missed, Question, collectors, status_pages};
use crate::contracts::SchemaVersion;
use crate::contracts::collectors::{Collector, CollectorAuth, CollectorRequest};
use crate::contracts::common::{ItemId, StatusReason};
use crate::contracts::ingest::{EventKind, IngestBatch, IngestItem, IngestSource, MetricSeries, Provider, SourceKind};
use crate::contracts::ipc::ConnectionStatus;
use crate::net::{Span, Values};
use crate::store::{Incoming, Progress, Store, StoreError, StoredConnection, StoredProject, TakeInError, iso};

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const HEALTH: &str = "supabase.health";
const EDGE_LOG: &str = "supabase.logs.edge";
const RECENT_COUNTS: &str = "supabase.usage_recent";
const DAILY_COUNTS: &str = "supabase.usage_daily";
const FUNCTIONS: &str = "supabase.functions";
const FUNCTION_STATS: &str = "supabase.function_stats";
const FUNCTION_LOG: &str = "supabase.logs.functions";
const ORGANIZATION: &str = "supabase.organization";
const PROJECT: &str = "supabase.project";
const ADVISORS: &str = "supabase.advisors";
/// The newest cells of a count still grow. So much of the end is not taken for final.
const UNSETTLED_MS: i64 = 2 * MINUTE_MS;
/// What is read less often than this is not read again at every start of the app.
const RARE_MS: i64 = HOUR_MS;

/// One question on its way
#[derive(Debug, Clone)]
pub struct Order {
    pub question: Question,
    /// The minutes of a log question
    cells: Option<Cells>,
    is_past: bool,
}

/// What a collector remembers over a restart. It is stored together with what was read.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    looks: Looks,
    memory: Value,
    reach: Reach,
}

struct Job {
    collector: &'static Collector,
    timing: Timing,
    is_asking: bool,
    is_asking_past: bool,
    progress: Progress,
    kept: Kept,
}

/// Everything about one project
struct Book {
    service_id: String,
    project: StoredProject,
    connection: StoredConnection,
    jobs: BTreeMap<&'static str, Job>,
    /// The provider said no to the key. Nothing more is asked with it.
    is_refused: bool,
}

pub struct Watch {
    store: Arc<Store>,
    /// By our own id of the project
    books: BTreeMap<String, Book>,
}

impl Watch {
    pub fn new(store: Arc<Store>) -> Self {
        Self { store, books: BTreeMap::new() }
    }

    pub fn due(&mut self, now: Moment, is_visible: bool) -> Vec<Order> {
        if let Err(error) = self.look_for_projects(now) {
            log::warn!("the projects can't be read: {error}");
            return Vec::new();
        }
        self.books.values_mut().filter(|book| !book.is_refused).flat_map(|book| book.due(now, is_visible)).collect()
    }

    /// Opens a book for what is new, and for a project whose key was swapped. Closes those of projects that can't be read any more.
    fn look_for_projects(&mut self, now: Moment) -> Result<(), StoreError> {
        let Some(service) = self.store.service()? else {
            self.books.clear();
            return Ok(());
        };
        let connections = self.store.connections()?;
        let mut open = BTreeMap::new();
        for project in self.store.projects(&service.id)?.into_iter().filter(|project| project.provider == Provider::Supabase) {
            let usable = connections.iter().find(|one| Some(&one.id) == project.connection_id.as_ref() && one.status == ConnectionStatus::Ok);
            let Some(connection) = usable else { continue };
            let same = self.books.remove(&project.id).filter(|book| book.is_about(&service.id, connection));
            let book = same.map_or_else(|| Book::open(&self.store, &service.id, project.clone(), connection.clone(), now), Ok)?;
            open.insert(project.id, book);
        }
        self.books = open;
        Ok(())
    }

    /// Takes in what came back. Gives the connection if the provider said no to its key.
    pub fn take(&mut self, order: Order, answer: Result<Vec<Vec<u8>>, Missed>, now: Moment) -> Option<StoredConnection> {
        let Order { question, cells, is_past } = order;
        let book = self.books.get_mut(&question.project.id)?;
        // The answer to a question with an old key: the new book has its own.
        if !book.is_about(&book.service_id.clone(), &question.connection) || book.is_refused {
            return None;
        }
        let id = question.collector.id.as_str();
        let job = book.jobs.get_mut(id)?;
        if is_past {
            job.is_asking_past = false
        } else {
            job.is_asking = false
        }
        if id == HEALTH {
            job.kept.memory = with_own_checks(&job.kept.memory, &answer, now.wall_ms);
        }
        let result = answer.map_err(Trouble::Missed).and_then(|bodies| book.read(question.collector, &bodies, cells, now.wall_ms).map_err(Trouble::Unread));
        match (result, cells, is_past) {
            (Ok(found), _, false) => book.went_well(&self.store, question.collector, found, cells, now),
            (Ok(found), Some(cells), true) => book.past_went_well(&self.store, question.collector, found, cells, now),
            (Err(Trouble::Unread(Unread::Cut)), Some(cells), _) if book.halve(id, cells, now) => {}
            (Err(trouble), _, true) => book.past_failed(id, &trouble, now),
            (Err(trouble), _, false) => return book.failed(&self.store, question.collector, &trouble, now),
            (Ok(_), None, true) => {}
        }
        None
    }
}

#[derive(Debug, Clone, Copy)]
enum Trouble {
    Missed(Missed),
    Unread(Unread),
}

impl Trouble {
    fn reason(self) -> StatusReason {
        match self {
            Self::Missed(missed) => missed.reason,
            Self::Unread(Unread::Shape(_)) => StatusReason::FormatChanged,
            Self::Unread(Unread::Error) => StatusReason::ProviderError,
            Self::Unread(Unread::Cut) => StatusReason::LogLineLimit,
            Self::Unread(Unread::NotListed) => StatusReason::MissingPermission,
        }
    }
}

/// A look at the health is a request to the sign-in service, also if it failed. What the management API itself refused never got there.
fn with_own_checks(memory: &Value, answer: &Result<Vec<Vec<u8>>, Missed>, now_ms: i64) -> Value {
    let (count, told) = match answer {
        Ok(bodies) => (1, if bodies.first().is_none_or(|body| read::sign_in_is_well(body)) { CheckAnswer::Ok } else { CheckAnswer::Failed }),
        Err(missed) if missed.status.is_some_and(|status| status < 500) => (0, CheckAnswer::None),
        Err(missed) => (missed.sent, CheckAnswer::None),
    };
    let own = (0..count).fold(own_checks(memory), |own, _| own.with(now_ms, told));
    serde_json::to_value(own).unwrap_or_default()
}

fn own_checks(memory: &Value) -> OwnChecks {
    serde_json::from_value(memory.clone()).unwrap_or_default()
}

impl Job {
    fn open(store: &Store, service_id: &str, collector: &'static Collector, target: &str, now: Moment) -> Result<Self, StoreError> {
        let stored = store.read(|snapshot| snapshot.progress(service_id, &collector.id, target))?;
        let progress = stored.unwrap_or_else(|| Progress {
            collector_id: collector.id.clone(),
            target_id: target.to_owned(),
            next_ms: 0,
            cursor: Value::Null,
            follows: Value::Null,
            failures: 0,
        });
        // Written by an older version, or never: it starts anew.
        let kept = serde_json::from_value(progress.cursor.clone()).unwrap_or_default();
        let rest = longest_pause(&collector.schedule).filter(|pause| *pause >= RARE_MS && progress.failures == 0);
        let rest_ms = rest.map_or(0, |pause| (progress.next_ms - now.wall_ms).clamp(0, pause));
        Ok(Self { collector, timing: Timing::start(collector, now.mono_ms, rest_ms), is_asking: false, is_asking_past: false, progress, kept })
    }
}

impl Book {
    fn open(store: &Store, service_id: &str, project: StoredProject, connection: StoredConnection, now: Moment) -> Result<Self, StoreError> {
        let target = format!("supabase@{}", project.alias);
        let all = collectors().iter().filter(|one| one.id.starts_with("supabase.")).chain(status_pages());
        let jobs = all.map(|one| Ok((one.id.as_str(), Job::open(store, service_id, one, &target, now)?))).collect::<Result<_, StoreError>>()?;
        Ok(Self { service_id: service_id.to_owned(), project, connection, jobs, is_refused: false })
    }

    fn is_about(&self, service_id: &str, connection: &StoredConnection) -> bool {
        self.service_id == service_id && self.connection.id == connection.id && self.connection.secret_ref == connection.secret_ref
    }

    fn memory(&self, id: &str) -> &Value {
        self.jobs.get(id).map_or(&Value::Null, |job| &job.kept.memory)
    }

    // ── What is due ──────────────────────────────────────────

    fn due(&mut self, now: Moment, is_visible: bool) -> Vec<Order> {
        let is_log_read = self.jobs.get(EDGE_LOG).is_some_and(|job| job.kept.looks.reason.is_none() && job.kept.looks.success_ms.is_some());
        let functions = read::function_ids(self.memory(FUNCTIONS)).unwrap_or_default();
        let has_region = region_of(self.memory(PROJECT)).is_some();
        let mut orders = Vec::new();
        let (project, connection) = (&self.project, &self.connection);
        for (id, job) in &mut self.jobs {
            let each = match *id {
                // The log knows more, so the plain counts only stand in for it.
                RECENT_COUNTS if is_log_read => continue,
                ORGANIZATION if project.organization.is_none() => continue,
                // Without the region nobody can tell whom an incident is about.
                _ if job.collector.auth == CollectorAuth::None && !has_region => continue,
                FUNCTION_STATS if functions.is_empty() => continue,
                FUNCTION_STATS => functions.iter().map(|id| Values::from([("functionId".to_owned(), id.clone())])).collect(),
                _ => vec![Values::new()],
            };
            let ask = |share, cells: Option<Cells>, is_past| Order {
                question: Question {
                    collector: job.collector,
                    connection: connection.clone(),
                    project: project.clone(),
                    share,
                    span: cells.map(|cells| Span { start_ms: cells.from_ms, end_ms: cells.to_ms() }),
                    each: each.clone(),
                    pause_ms: longest_pause(&job.collector.schedule),
                },
                cells,
                is_past,
            };
            let is_log = matches!(job.collector.request, CollectorRequest::Logs { .. });
            if !job.is_asking && job.timing.is_due(&job.collector.schedule, is_visible, now.mono_ms) {
                let cells = if is_log { job.kept.reach.recent(now.wall_ms) } else { None };
                if cells.is_some() || !is_log {
                    orders.push(ask(share_of(id), cells, false));
                    job.is_asking = true;
                    job.timing = Timing::started(now.mono_ms);
                }
            }
            let past = job.collector.backfill.as_ref().filter(|_| is_log && !job.is_asking_past);
            if let Some(cells) = past.and_then(|plan| job.kept.reach.past(now.wall_ms, plan)) {
                orders.push(ask(Share::Backfill, Some(cells), true));
                job.is_asking_past = true;
            }
        }
        orders
    }

    // ── What came back ───────────────────────────────────────

    fn read(&self, collector: &Collector, bodies: &[Vec<u8>], cells: Option<Cells>, now_ms: i64) -> Result<Found, Unread> {
        let kept = self.jobs.get(collector.id.as_str()).map(|job| &job.kept);
        let asked = Asked {
            collector,
            alias: &self.project.alias,
            provider_id: &self.project.provider_id,
            region: region_of(self.memory(PROJECT)),
            as_of_ms: now_ms,
            cells: cells.or_else(|| counted_cells(&collector.id, now_ms)),
            is_whole: cells.is_none() || kept.is_some_and(|kept| kept.reach.is_whole()),
            own: &own_checks(self.memory(HEALTH)),
            memory: kept.map_or(&Value::Null, |kept| &kept.memory),
        };
        match bodies {
            _ if collector.id == FUNCTION_STATS => read::read_stats(&asked, bodies),
            [body] => read::read(&asked, body),
            _ => Err(Unread::Shape("answers")),
        }
    }

    fn went_well(&mut self, store: &Store, collector: &'static Collector, found: Found, cells: Option<Cells>, now: Moment) {
        let reasons = sooner(&found);
        let Some(job) = self.jobs.get_mut(collector.id.as_str()) else { return };
        let before = (job.kept.clone(), job.timing);
        job.kept.looks = Looks::went_well(now.wall_ms);
        // The checks of the app itself were noted already.
        if collector.id != HEALTH {
            job.kept.memory = found.memory.clone();
        }
        if let Some(cells) = cells {
            job.kept.reach = job.kept.reach.read_recent(cells, now.wall_ms, collector.backfill.as_ref());
        }
        let days_left = (collector.id == HEALTH).then(|| self.days_left(now.wall_ms)).flatten();
        let items = found.items.into_iter().chain(days_left).collect();
        match self.keep(store, collector, items, now) {
            Ok(()) => self.look_sooner(&reasons, now),
            Err(error) => {
                // Nothing was stored, so nothing counts as read: the same is asked again.
                if let Some(job) = self.jobs.get_mut(collector.id.as_str()) {
                    (job.kept, job.timing) = before;
                }
                self.not_stored(store, collector, &error, now);
            }
        }
    }

    fn not_stored(&mut self, store: &Store, collector: &'static Collector, error: &TakeInError, now: Moment) {
        log::error!("{}: what was read could not be stored: {error}", collector.id);
        if matches!(error, TakeInError::Invalid(_)) {
            self.failed(store, collector, &Trouble::Unread(Unread::Shape("batch")), now);
        } else if let Some(job) = self.jobs.get_mut(collector.id.as_str()) {
            job.timing = job.timing.failed(&collector.schedule, 1, StatusReason::NotCheckedYet, now.mono_ms);
        }
    }

    /// Only what was found and how far it goes. That the past was read says nothing about now.
    fn past_went_well(&mut self, store: &Store, collector: &'static Collector, found: Found, cells: Cells, now: Moment) {
        let Some(job) = self.jobs.get_mut(collector.id.as_str()) else { return };
        let before = job.kept.reach.clone();
        job.kept.reach = before.read_past(cells);
        let looks = job.kept.looks.clone();
        if let Err(error) = self.keep(store, collector, found.items, now)
            && let Some(job) = self.jobs.get_mut(collector.id.as_str())
        {
            log::error!("{}: the past could not be stored: {error}", collector.id);
            job.kept = Kept { looks, reach: before.past_later(now.wall_ms), ..job.kept.clone() };
        }
    }

    fn past_failed(&mut self, id: &str, trouble: &Trouble, now: Moment) {
        log::warn!("{id}: a part of the past could not be read: {:?}", trouble.reason());
        if let Some(job) = self.jobs.get_mut(id) {
            job.kept.reach = job.kept.reach.past_later(now.wall_ms);
        }
    }

    /// False if the question can't get any smaller.
    fn halve(&mut self, id: &str, cells: Cells, now: Moment) -> bool {
        let Some(job) = self.jobs.get_mut(id) else { return false };
        let Some(reach) = job.kept.reach.halved(cells) else { return false };
        job.kept.reach = reach;
        job.timing = job.timing.at_once(now.mono_ms);
        true
    }

    fn failed(&mut self, store: &Store, collector: &'static Collector, trouble: &Trouble, now: Moment) -> Option<StoredConnection> {
        if let Trouble::Unread(unread) = trouble {
            log::warn!("{}: the answer can't be used: {unread:?}", collector.id);
        }
        let reason = trouble.reason();
        if reason == StatusReason::TokenInvalid {
            return self.refused(store, collector, now);
        }
        let missing = if reason == StatusReason::MissingPermission { collector.permissions.clone() } else { Vec::new() };
        let job = self.jobs.get_mut(collector.id.as_str())?;
        job.kept.looks = job.kept.looks.failed(now.wall_ms, reason, missing);
        job.timing = job.timing.failed(&collector.schedule, job.kept.looks.failures, reason, now.mono_ms);
        if let Err(error) = self.keep(store, collector, Vec::new(), now) {
            log::error!("{}: that it failed could not be stored: {error}", collector.id);
        }
        None
    }

    /// Without the key nothing can be read any more, and every item says so at once.
    fn refused(&mut self, store: &Store, collector: &'static Collector, now: Moment) -> Option<StoredConnection> {
        self.is_refused = true;
        let is_over = self.connection.expires_ms.is_some_and(|end| end <= now.wall_ms);
        let reason = if is_over { StatusReason::TokenExpired } else { StatusReason::TokenInvalid };
        for job in self.jobs.values_mut() {
            job.kept.looks = job.kept.looks.failed(now.wall_ms, reason, Vec::new());
        }
        let others = self.jobs.values().map(|job| job.collector).filter(|one| one.id != collector.id);
        let items = others.map(|one| self.coverage_after(one, now.wall_ms)).collect::<Result<Vec<_>, _>>();
        let stored = items.map_err(TakeInError::from).and_then(|items| self.keep(store, collector, items.into_iter().flatten().collect(), now));
        if let Err(error) = stored {
            log::error!("that the key was refused could not be stored: {error}");
        }
        Some(self.connection.clone())
    }

    fn look_sooner(&mut self, ids: &[&'static str], now: Moment) {
        for id in ids {
            if let Some(job) = self.jobs.get_mut(id) {
                job.timing = job.timing.sooner(now.mono_ms);
            }
        }
    }

    // ── Into the records ─────────────────────────────────────

    /// What there is nothing to watch of in this project
    fn absent(&self) -> BTreeMap<ItemId, StatusReason> {
        let has_none = read::function_ids(self.memory(FUNCTIONS)).is_some_and(|ids| ids.is_empty());
        let plan = self.memory(ORGANIZATION).get("plan").and_then(Value::as_str);
        let on_plan = plan.map(|plan| if plan == "free" { (ItemId::Op4, StatusReason::PlanFree) } else { (ItemId::Sb2, StatusReason::PlanNotFree) });
        has_none.then_some((ItemId::Sb6, StatusReason::NoEdgeFunctions)).into_iter().chain(on_plan).collect()
    }

    fn coverage_after(&self, collector: &Collector, now_ms: i64) -> Result<Vec<IngestItem>, StoreError> {
        let all: Vec<Read<'_>> = self.jobs.values().map(|job| (job.collector, &job.kept.looks)).collect();
        coverage::after(collector, &all, &self.absent(), &self.project.alias, now_ms)
    }

    /// Stores the items, what can be said about the watching now, and where the collector goes on, all or nothing.
    fn keep(&mut self, store: &Store, collector: &'static Collector, items: Vec<IngestItem>, now: Moment) -> Result<(), TakeInError> {
        let items = items.into_iter().chain(self.coverage_after(collector, now.wall_ms)?).collect();
        let Some(job) = self.jobs.get_mut(collector.id.as_str()) else { return Ok(()) };
        let cursor = serde_json::to_value(&job.kept).map_err(|_| TakeInError::Invalid("a cursor"))?;
        let next_ms = now.wall_ms + longest_pause(&collector.schedule).unwrap_or(0);
        let progress = job.progress.clone().on_to(cursor, next_ms, job.kept.looks.failures);
        let source = IngestSource { kind: SourceKind::Live, collector: collector.id.clone() };
        let batch = IngestBatch { schema_version: SchemaVersion, source, sent_at: iso(now.wall_ms)?, items };
        let taken = store.take_in(Incoming { service_id: self.service_id.clone(), batch, progress: Some(progress.clone()) }, now.wall_ms)?;
        job.progress = progress;
        if taken.skipped.progress {
            // Something in between was lost. The stored one knows from where to go on.
            let fresh = Job::open(store, &self.service_id, collector, &job.progress.target_id, now)?;
            (job.progress, job.kept) = (fresh.progress, fresh.kept);
        }
        Ok(())
    }

    fn days_left(&self, now_ms: i64) -> Option<IngestItem> {
        read::days_left(&self.project.alias, self.connection.expires_ms?, now_ms).ok().flatten()
    }
}

fn region_of(memory: &Value) -> Option<&str> {
    memory.get("region")?.as_str()
}

fn share_of(id: &str) -> Share {
    match id {
        EDGE_LOG => Share::Pulse,
        FUNCTION_LOG => Share::Demand,
        _ => Share::Detail,
    }
}

/// The cells a count that names no stretch of time is about, seen from now: `1hr` is the last hour, `7day` the last seven days.
fn counted_cells(id: &str, now_ms: i64) -> Option<Cells> {
    match id {
        // It writes about the same as the log, whose past is read in longer cells.
        RECENT_COUNTS => Some(Cells::between(spans::seam_after(now_ms - HOUR_MS), now_ms - UNSETTLED_MS, 60)),
        FUNCTION_STATS => Some(Cells::between(now_ms - HOUR_MS + MINUTE_MS, now_ms - UNSETTLED_MS, 60)),
        // The first of the seven may have begun before the answer does, and today is not over.
        DAILY_COUNTS => Some(Cells::between(now_ms - 7 * DAY_MS, now_ms, 86_400)),
        _ => None,
    }
}

/// Which other collectors know more about what was just found
fn sooner(found: &Found) -> Vec<&'static str> {
    let is_deployed = found.items.iter().any(|item| matches!(item, IngestItem::Event(event) if event.kind == EventKind::FunctionDeployed));
    let asked = collectors().iter().filter(|one| one.id.starts_with("supabase.") && one.schedule.sooner_when.is_some());
    let by_file = asked.filter(|one| found.items.iter().any(|item| matches!(item, IngestItem::Metric(series) if is_wanted(one, series))));
    let fails = read::has_failures(found)
        && found.items.iter().any(|item| matches!(item, IngestItem::Metric(series) if series.target.0.starts_with("edge_functions@")));
    by_file.map(|one| one.id.as_str()).chain(is_deployed.then_some(ADVISORS)).chain(fails.then_some(FUNCTION_LOG)).collect()
}

fn is_wanted(collector: &Collector, series: &MetricSeries) -> bool {
    let Some(when) = &collector.schedule.sooner_when else { return false };
    let has = |name: &String, value: &String| series.dims.as_ref().and_then(|dims| dims.get(name)) == Some(value);
    series.metric == when.metric && when.dims.iter().flatten().all(|(name, value)| has(name, value)) && series.values.iter().flatten().any(|value| *value > 0.0)
}
