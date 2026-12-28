//! What is due, and what came of it. Knows nothing of the network, so every case can be tried without one.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::coverage::{self, Looks, Read};
use super::hands::{Hands, SLACK_MS};
use super::read::{self, Asked, Cells, Found, OwnChecks, Unread};
use super::spans::{self, Reach};
use super::timing::{Timing, longest_pause};
use crate::budget::{Moment, Share};
use crate::connect::{Missed, Question, Reply, collectors, status_pages};
use crate::contracts::SchemaVersion;
use crate::contracts::collectors::{Collector, CollectorAuth, CollectorRequest, Phase};
use crate::contracts::common::{ItemId, StatusReason};
use crate::contracts::ingest::{EventKind, IngestBatch, IngestItem, IngestSource, MetricSeries, Provider, SourceKind};
use crate::contracts::ipc::ConnectionStatus;
use crate::net::{Span, Values};
use crate::store::{Incoming, Progress, Store, StoreError, StoredConnection, StoredProject, TakeInError, iso, millis};

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const HEALTH: &str = "supabase.health";
const EDGE_LOG: &str = "supabase.logs.edge";
const RECENT_COUNTS: &str = "supabase.usage_recent";
const DAILY_COUNTS: &str = "supabase.usage_daily";
const FUNCTIONS: &str = "supabase.functions";
const FUNCTION_LOG: &str = "supabase.logs.functions";
pub(super) const LIFE: &str = "supabase.logs.life";
pub(super) const METRICS: &str = "supabase.metrics";
pub(super) const AUTH: &str = "supabase.logs.auth";
const ORGANIZATION: &str = "supabase.organization";
const PROJECT: &str = "supabase.project";
const VERCEL_PROJECT: &str = "vercel.project";
const DEPLOYMENT: &str = "vercel.deployment_detail";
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
    /// When it was given out
    given: Moment,
}

/// What a collector remembers over a restart. It is stored together with what was read.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Kept {
    /// Where the key lies in the vault. What another key could read says nothing about this one.
    pub(super) key: String,
    pub(super) looks: Looks,
    pub(super) memory: Value,
    pub(super) reach: Reach,
    /// The first minute the plain counts wrote about, while the log had not answered yet
    counted_from_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy)]
struct Rest {
    /// On the clock of the provider
    until_ms: i64,
    pause_ms: i64,
}

struct Job {
    collector: &'static Collector,
    timing: Timing,
    /// Read before the app started, and good until then or for this long at most. Nothing is asked before the time is known.
    rests: Option<Rest>,
    is_asking: bool,
    is_asking_past: bool,
    progress: Progress,
    kept: Kept,
    /// How often in a row the records did not take what was read
    not_stored: u32,
}

/// Everything about one project
struct Book {
    service_id: String,
    project: StoredProject,
    connection: StoredConnection,
    jobs: BTreeMap<&'static str, Job>,
    /// The id of the live deployment, only here and never in the records
    ids: Vec<String>,
    /// The provider said no to the key. Nothing more is asked with it.
    is_refused: bool,
    /// Somebody opened the window, and what people did is older than a minute.
    is_looked_at: bool,
}

pub struct Watch {
    store: Arc<Store>,
    /// By our own id of the project
    books: BTreeMap<String, Book>,
    hands: Hands,
    was_visible: bool,
}

impl Watch {
    pub fn new(store: Arc<Store>) -> Self {
        Self { store, books: BTreeMap::new(), hands: Hands::default(), was_visible: false }
    }

    /// Now, on the clock of the provider. Whoever asks the records about now has to use it too.
    pub fn time(&self, now: Moment) -> Moment {
        self.hands.right(now)
    }

    pub fn knows_the_time(&mut self, now: Moment) -> bool {
        self.hands.are_set(now)
    }

    pub fn is_sure_of_the_time(&self, now: Moment) -> bool {
        self.hands.are_sure(now)
    }

    pub fn due(&mut self, now: Moment, is_visible: bool) -> Vec<Order> {
        let is_timed = self.knows_the_time(now);
        let has_looked = !std::mem::replace(&mut self.was_visible, is_visible) && is_visible;
        let was_told = self.hands.have_heard(now);
        let now = self.time(now);
        if let Err(error) = self.look_for_projects(now) {
            log::warn!("the projects can't be read: {error}");
            return Vec::new();
        }
        let mut orders = Vec::new();
        for book in self.books.values_mut().filter(|book| !book.is_refused) {
            if was_told {
                book.wake(now);
            }
            if has_looked {
                book.look_at_life(now);
            }
            orders.extend(book.due(now, is_visible, is_timed));
        }
        orders
    }

    /// Opens a book for what is new, and for a project whose key was swapped. Closes those of projects that can't be read any more.
    fn look_for_projects(&mut self, now: Moment) -> Result<(), StoreError> {
        let Some(service) = self.store.service()? else {
            self.books.clear();
            return Ok(());
        };
        let connections = self.store.connections()?;
        let mut open = BTreeMap::new();
        for project in self.store.projects(&service.id)? {
            let Some(connection) = connections.iter().find(|one| Some(&one.id) == project.connection_id.as_ref()) else { continue };
            if connection.status != ConnectionStatus::Ok {
                // Somebody else heard the no. What was read before is no longer good either.
                if let Some(mut book) = self.books.remove(&project.id).filter(|book| book.is_about(&service.id, connection) && !book.is_refused) {
                    book.refused(&self.store, now);
                }
                continue;
            }
            let same = self.books.remove(&project.id).filter(|book| book.is_about(&service.id, connection));
            let book = same.map_or_else(|| Book::open(&self.store, &service.id, project.clone(), connection.clone(), now), Ok)?;
            open.insert(project.id, book);
        }
        self.books = open;
        Ok(())
    }

    /// Takes in what came back. Gives the connection if the provider said no to its key.
    pub fn take(&mut self, order: Order, answer: Result<Reply, Missed>, now: Moment) -> Option<StoredConnection> {
        let Order { question, cells, is_past, given } = order;
        self.hear(question.collector, &answer, now);
        let now = self.time(now);
        let book = self.books.get_mut(&question.project.id)?;
        // The answer to a question with an old key: the new book has its own.
        if !book.is_about(&book.service_id.clone(), &question.connection) || book.is_refused {
            return None;
        }
        let id = question.collector.id.as_str();
        let is_log_read = book.is_log_read();
        let job = book.jobs.get_mut(id)?;
        if is_past {
            job.is_asking_past = false
        } else {
            job.is_asking = false
        }
        // What was asked about may not have happened yet, or be older than what the log keeps.
        let given_ms = now.wall_ms - (now.mono_ms - given.mono_ms);
        if answer.is_ok() && cells.is_some_and(|cells| cells.to_ms() > given_ms || (given_ms - given.wall_ms).abs() >= SLACK_MS) {
            log::warn!("{id}: the clock of this PC was wrong, so it is asked again about the right minutes");
            job.timing = job.timing.at_once(now.mono_ms);
            return None;
        }
        // The log was faster, and it knows more.
        if id == RECENT_COUNTS && is_log_read {
            return None;
        }
        if id == HEALTH {
            job.kept.memory = with_own_checks(&job.kept.memory, &answer, now.wall_ms);
        }
        let result = answer
            .map_err(Trouble::Missed)
            .and_then(|reply| book.read(question.collector, &reply.bodies, (cells, is_past), given_ms, now).map_err(Trouble::Unread));
        let deployment = question.each.first().and_then(|values| values.get("deploymentId"));
        let result = result.map(|found| if let Some(id) = deployment { read::about(found, id) } else { found });
        match (result, cells, is_past) {
            (Ok(Found { items, but: Some(unread), .. }), _, false) => book.failed(&self.store, question.collector, &Trouble::Unread(unread), items, now),
            (Ok(found), _, false) => book.went_well(&self.store, question.collector, found, cells, now),
            (Ok(found), Some(cells), true) => book.past_went_well(&self.store, question.collector, found, cells, now),
            (Err(Trouble::Unread(Unread::Cut)), Some(cells), _) if book.halve(id, (cells, is_past), now) => {}
            (Err(trouble), _, _) if trouble.reason() == StatusReason::TokenInvalid => return Some(book.refused(&self.store, now)),
            (Err(trouble), Some(cells), true) => book.past_failed(id, &trouble, cells, now),
            (Err(trouble), _, false) => book.failed(&self.store, question.collector, &trouble, Vec::new(), now),
            (_, None, true) => {}
        }
        None
    }

    /// What time it is, by whoever answered
    fn hear(&mut self, collector: &Collector, answer: &Result<Reply, Missed>, now: Moment) {
        let is_cached = collector.auth == CollectorAuth::None;
        match answer {
            Ok(Reply { ahead_ms, .. }) | Err(Missed { ahead_ms, .. }) if is_cached => self.hands.hear_roughly(*ahead_ms, now),
            Ok(reply) => self.hands.hear(reply.ahead_ms, now),
            Err(Missed { ahead_ms: Some(ahead_ms), .. }) => self.hands.hear(Some(*ahead_ms), now),
            Err(_) => {}
        }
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
            Self::Unread(Unread::Shape(_) | Unread::Elsewhere) => StatusReason::FormatChanged,
            Self::Unread(Unread::Error) => StatusReason::ProviderError,
            Self::Unread(Unread::Cut) => StatusReason::LogLineLimit,
            Self::Unread(Unread::NotListed) => StatusReason::MissingPermission,
        }
    }
}

/// A look at the health is a request to the sign-in service, also if it failed. What the management API itself refused never got there.
fn with_own_checks(memory: &Value, answer: &Result<Reply, Missed>, now_ms: i64) -> Value {
    let count = match answer {
        Ok(reply) => reply.sent,
        Err(missed) if missed.status.is_some_and(|status| status < 500) => 0,
        Err(missed) => missed.sent,
    };
    let own = (0..count).fold(own_checks(memory), |own, _| own.with(now_ms));
    serde_json::to_value(own).unwrap_or_default()
}

fn own_checks(memory: &Value) -> OwnChecks {
    serde_json::from_value(memory.clone()).unwrap_or_default()
}

impl Job {
    fn open(store: &Store, (service_id, key): (&str, &str), collector: &'static Collector, target: &str, now: Moment) -> Result<Self, StoreError> {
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
        let kept: Kept = serde_json::from_value(progress.cursor.clone()).unwrap_or_default();
        let is_same_key = kept.key == key;
        // What can't be read any more is read anew, or a full day would look like a quiet one.
        let is_lost = collector.id == LIFE && read::life::remembered(&kept.memory).is_none();
        let kept = if is_lost { Kept { memory: Value::Null, reach: Reach::default(), ..kept } } else { kept };
        let kept = if is_same_key { kept } else { Kept { key: key.to_owned(), looks: Looks::default(), ..kept } };
        let is_rare = |pause: &i64| is_same_key && *pause >= RARE_MS && progress.failures == 0;
        let rests = longest_pause(&collector.schedule).filter(is_rare).map(|pause_ms| Rest { until_ms: progress.next_ms, pause_ms });
        Ok(Self { collector, timing: Timing::start(collector, now.mono_ms, 0), rests, is_asking: false, is_asking_past: false, progress, kept, not_stored: 0 })
    }
}

impl Book {
    fn open(store: &Store, service_id: &str, project: StoredProject, connection: StoredConnection, now: Moment) -> Result<Self, StoreError> {
        let name = name_of(project.provider);
        let target = format!("{name}@{}", project.alias);
        let is_mine = |one: &&Collector| one.id.split('.').any(|part| part == name || part.strip_prefix(name).is_some_and(|rest| rest.starts_with('_')));
        let all = collectors().iter().chain(status_pages()).filter(is_mine);
        let jobs = all
            .map(|one| Ok((one.id.as_str(), Job::open(store, (service_id, &connection.secret_ref), one, &target, now)?)))
            .collect::<Result<_, StoreError>>()?;
        Ok(Self { service_id: service_id.to_owned(), project, connection, jobs, ids: Vec::new(), is_refused: false, is_looked_at: false })
    }

    fn is_about(&self, service_id: &str, connection: &StoredConnection) -> bool {
        self.service_id == service_id && self.connection.id == connection.id && self.connection.secret_ref == connection.secret_ref
    }

    fn memory(&self, id: &str) -> &Value {
        self.jobs.get(id).map_or(&Value::Null, |job| &job.kept.memory)
    }

    /// Null if the last answer no longer counts
    fn still_known(&self, id: &str, now_ms: i64) -> &Value {
        let job = self.jobs.get(id).filter(|job| coverage::is_good(job.collector, &job.kept.looks, now_ms));
        job.map_or(&Value::Null, |job| &job.kept.memory)
    }

    fn is_log_read(&self) -> bool {
        self.jobs.get(EDGE_LOG).is_some_and(|job| job.kept.reach.has_begun())
    }

    // ── What is due ──────────────────────────────────────────

    /// Now that the time is known, what is read seldom learns how long it can still wait. More than its pause can't be true.
    fn wake(&mut self, now: Moment) {
        for job in self.jobs.values_mut() {
            let Some(rest) = job.rests.take() else { continue };
            let left_ms = Some(rest.until_ms - now.wall_ms).filter(|left| (0..=rest.pause_ms).contains(left)).unwrap_or(0);
            job.timing = Timing::start(job.collector, now.mono_ms, left_ms);
        }
    }

    /// After a failure it waits its time as always: looking again and again must not ask again and again.
    fn look_at_life(&mut self, now: Moment) {
        let Some(job) =
            self.jobs.get_mut(LIFE).filter(|job| !job.is_asking && job.kept.looks.failures == 0 && job.timing.is_older_than(MINUTE_MS, now.mono_ms))
        else {
            return;
        };
        job.timing = job.timing.at_once(now.mono_ms);
        self.is_looked_at = true;
    }

    /// The other questions to the log find trouble, and all share a few places a minute. So what people did waits until none of
    /// them is due or on its way, and its past until theirs was read.
    fn turn_of_life(&self, now: Moment, is_visible: bool) -> (bool, bool) {
        let others = || {
            let is_other = |job: &&Job| matches!(job.collector.request, CollectorRequest::Logs { .. }) && job.collector.id != LIFE;
            self.jobs.values().filter(is_other)
        };
        let is_due = |job: &Job| job.rests.is_none() && job.timing.is_due(&job.collector.schedule, is_visible, now.mono_ms);
        let is_quiet = others().all(|job| !job.is_asking && !is_due(job) && (job.timing.has_begun() || job.collector.schedule.phase == Phase::Demand));
        let is_past_read = others().all(|job| {
            let is_missing = job.collector.backfill.as_ref().is_some_and(|plan| job.kept.reach.past(now.wall_ms, plan).is_some());
            !job.is_asking_past && !is_missing
        });
        (is_quiet, is_quiet && is_past_read)
    }

    fn due(&mut self, now: Moment, is_visible: bool, is_timed: bool) -> Vec<Order> {
        let is_log_read = self.is_log_read();
        let (is_turn_of_life, is_turn_of_its_past) = self.turn_of_life(now, is_visible);
        let life_share = if self.is_looked_at { Share::Demand } else { Share::Backfill };
        let mut is_life_asked = false;
        let is_placed = project_is_placed(self);
        let mut orders = Vec::new();
        let (project, connection, ids) = (&self.project, &self.connection, &self.ids);
        for (id, job) in &mut self.jobs {
            // It stays open, so it can't be asked again and again like the others.
            if matches!(job.collector.request, CollectorRequest::Stream { .. }) {
                continue;
            }
            let each = match *id {
                // The plain counts only stand in until the log answers for the first time. Later they would write over what it knows.
                RECENT_COUNTS if is_log_read => continue,
                LIFE if !is_turn_of_life => continue,
                ORGANIZATION if project.organization.is_none() => continue,
                // Without the region nobody can tell whom an incident is about.
                // The page doesn't tell the time either, and when trouble was first seen can't be put right later.
                _ if job.collector.auth == CollectorAuth::None && !(is_placed && is_timed) => continue,
                DEPLOYMENT if ids.is_empty() => continue,
                DEPLOYMENT => ids.iter().map(|id| Values::from([("deploymentId".to_owned(), id.clone())])).collect(),
                _ => vec![Values::new()],
            };
            let ask = |share, cells: Option<Cells>, is_past| Order {
                question: Question {
                    collector: job.collector,
                    connection: connection.clone(),
                    project: project.clone(),
                    share,
                    span: cells.map(|cells| Span { start_ms: cells.from_ms, end_ms: cells.to_ms(), step_sec: cells.step_sec }),
                    each: each.clone(),
                    pause_ms: longest_pause(&job.collector.schedule),
                },
                cells,
                is_past,
                given: now,
            };
            let is_log = matches!(job.collector.request, CollectorRequest::Logs { .. });
            if !job.is_asking && job.rests.is_none() && job.timing.is_due(&job.collector.schedule, is_visible, now.mono_ms) {
                let cells = if is_log { job.kept.reach.recent(now.wall_ms) } else { None };
                if cells.is_some() || !is_log {
                    orders.push(ask(if *id == LIFE { life_share } else { share_of(id) }, cells, false));
                    is_life_asked |= *id == LIFE;
                    job.is_asking = true;
                    job.timing = Timing::started(now.mono_ms);
                }
            }
            let past = job.collector.backfill.as_ref().filter(|_| is_log && !job.is_asking_past && (*id != LIFE || is_turn_of_its_past));
            if let Some(cells) = past.and_then(|plan| job.kept.reach.past(now.wall_ms, plan)) {
                orders.push(ask(Share::Backfill, Some(cells), true));
                job.is_asking_past = true;
            }
        }
        self.is_looked_at &= !is_life_asked;
        orders
    }

    // ── What came back ───────────────────────────────────────

    fn read(&self, collector: &Collector, bodies: &[Vec<u8>], (cells, is_past): (Option<Cells>, bool), given_ms: i64, now: Moment) -> Result<Found, Unread> {
        let kept = self.jobs.get(collector.id.as_str()).map(|job| &job.kept);
        let after =
            |kept: &Kept, cells| if is_past { kept.reach.read_past(cells) } else { kept.reach.read_recent(cells, now.wall_ms, collector.backfill.as_ref()) };
        let reach = cells.and_then(|cells| Some(after(kept?, cells)));
        let asked = Asked {
            collector,
            provider: self.project.provider,
            alias: &self.project.alias,
            provider_id: &self.project.provider_id,
            region: region_of(self.memory(PROJECT)),
            as_of_ms: now.wall_ms,
            cells: cells.or_else(|| counted_cells(&collector.id, (given_ms, now.wall_ms))),
            is_whole: cells.is_none() || reach.as_ref().is_some_and(Reach::is_whole),
            open: &reach.as_ref().map(Reach::open).unwrap_or_default(),
            own: &own_checks(self.memory(HEALTH)),
            memory: kept.map_or(&Value::Null, |kept| &kept.memory),
        };
        match bodies {
            [body] => read::read(&asked, body),
            _ => Err(Unread::Shape("answers")),
        }
    }

    fn went_well(&mut self, store: &Store, collector: &'static Collector, found: Found, cells: Option<Cells>, now: Moment) {
        let reasons = sooner(&found);
        let is_replaced = collector.id == VERCEL_PROJECT && self.ids != found.ids;
        if collector.id == VERCEL_PROJECT {
            self.ids.clone_from(&found.ids);
        }
        if is_replaced && let Some(job) = self.jobs.get_mut(DEPLOYMENT) {
            job.timing = job.timing.at_once(now.mono_ms);
            job.rests = None;
        }
        let counted_from_ms = self.jobs.get(RECENT_COUNTS).and_then(|job| job.kept.counted_from_ms);
        let Some(job) = self.jobs.get_mut(collector.id.as_str()) else { return };
        let before = (job.kept.clone(), job.timing);
        if collector.id == RECENT_COUNTS {
            job.kept.counted_from_ms = job.kept.counted_from_ms.or_else(|| first_cell(&found.items));
        }
        job.kept.looks = Looks::went_well(now.wall_ms);
        // The checks of the app itself were noted already.
        if collector.id != HEALTH {
            job.kept.memory = found.memory.clone();
        }
        if let Some(cells) = cells {
            let is_first = collector.id == EDGE_LOG && !job.kept.reach.has_begun();
            let reach = job.kept.reach.read_recent(cells, now.wall_ms, collector.backfill.as_ref());
            job.kept.reach = counted_from_ms.filter(|_| is_first).map_or_else(|| reach.clone(), |from| reach.in_minutes_since(from));
        }
        if found.is_doubtful {
            job.timing = job.timing.at_once(now.mono_ms + MINUTE_MS);
        }
        if cells.is_some() && job.kept.reach.is_behind(now.wall_ms) {
            job.timing = job.timing.at_once(now.mono_ms);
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
            self.failed(store, collector, &Trouble::Unread(Unread::Shape("batch")), Vec::new(), now);
        } else if let Some(job) = self.jobs.get_mut(collector.id.as_str()) {
            job.not_stored = job.not_stored.saturating_add(1);
            job.timing = job.timing.failed(&collector.schedule, job.not_stored, StatusReason::NotCheckedYet, now.mono_ms);
        }
    }

    /// Only what was found and how far it goes. That the past was read says nothing about now.
    fn past_went_well(&mut self, store: &Store, collector: &'static Collector, found: Found, cells: Cells, now: Moment) {
        let Some(job) = self.jobs.get_mut(collector.id.as_str()) else { return };
        let before = job.kept.clone();
        let memory = if found.memory.is_null() { before.memory.clone() } else { found.memory };
        job.kept = Kept { reach: before.reach.read_past(cells), memory, ..before.clone() };
        if let Err(error) = self.keep(store, collector, found.items, now)
            && let Some(job) = self.jobs.get_mut(collector.id.as_str())
        {
            log::error!("{}: the past could not be stored: {error}", collector.id);
            job.kept = Kept { reach: before.reach.past_failed(cells, now.wall_ms), ..before };
        }
    }

    fn past_failed(&mut self, id: &str, trouble: &Trouble, cells: Cells, now: Moment) {
        log::warn!("{id}: a part of the past could not be read: {:?}", trouble.reason());
        if let Some(job) = self.jobs.get_mut(id) {
            let is_slow = id == LIFE && trouble.reason() == StatusReason::Timeout;
            let reach = &job.kept.reach;
            job.kept.reach = if is_slow { reach.past_was_slow(cells, now.wall_ms) } else { reach.past_failed(cells, now.wall_ms) };
        }
    }

    /// False if the question can't get any smaller.
    fn halve(&mut self, id: &str, (cells, is_past): (Cells, bool), now: Moment) -> bool {
        let Some(job) = self.jobs.get_mut(id) else { return false };
        let Some(reach) = job.kept.reach.halved(cells, is_past) else { return false };
        job.kept.reach = reach;
        if !is_past {
            job.timing = job.timing.at_once(now.mono_ms);
        }
        true
    }

    /// `items`: what could be understood all the same
    fn failed(&mut self, store: &Store, collector: &'static Collector, trouble: &Trouble, items: Vec<IngestItem>, now: Moment) {
        if let Trouble::Unread(unread) = trouble {
            log::warn!("{}: the answer can't be used: {unread:?}", collector.id);
        }
        let reason = trouble.reason();
        let missing = if reason == StatusReason::MissingPermission { collector.permissions.clone() } else { Vec::new() };
        let Some(job) = self.jobs.get_mut(collector.id.as_str()) else { return };
        job.kept.looks = job.kept.looks.failed(now.wall_ms, reason, missing);
        job.timing = job.timing.failed(&collector.schedule, job.kept.looks.failures, reason, now.mono_ms);
        let has_items = !items.is_empty();
        let kept = self.keep(store, collector, items, now);
        // That it failed has to be known, whatever is wrong with the rest.
        let kept = if has_items && matches!(kept, Err(TakeInError::Invalid(_))) { self.keep(store, collector, Vec::new(), now) } else { kept };
        if let Err(error) = kept {
            log::error!("{}: that it failed could not be stored: {error}", collector.id);
        }
    }

    /// Without the key nothing can be read any more, and every item says so at once.
    fn refused(&mut self, store: &Store, now: Moment) -> StoredConnection {
        self.is_refused = true;
        let is_over = self.connection.expires_ms.is_some_and(|end| end <= now.wall_ms);
        let reason = if is_over { StatusReason::TokenExpired } else { StatusReason::TokenInvalid };
        for job in self.jobs.values_mut() {
            job.kept.looks = job.kept.looks.failed(now.wall_ms, reason, Vec::new());
        }
        // The pages everybody can read need no key.
        let all: Vec<_> = self.jobs.values().map(|job| job.collector).filter(|one| one.auth != CollectorAuth::None).collect();
        let main = if self.project.provider == Provider::Vercel { VERCEL_PROJECT } else { PROJECT };
        let items = all.iter().filter(|one| one.id != main).map(|one| self.coverage_after(one, now.wall_ms)).collect::<Result<Vec<_>, _>>();
        let items = items.map(|items| items.into_iter().flatten().collect()).map_err(TakeInError::from);
        let stored = all.iter().find(|one| one.id == main).map_or(Ok(()), |one| items.and_then(|items| self.keep(store, one, items, now)));
        if let Err(error) = stored {
            log::error!("that the key was refused could not be stored: {error}");
        }
        self.connection.clone()
    }

    fn look_sooner(&mut self, ids: &[&'static str], now: Moment) {
        for id in ids {
            if let Some(job) = self.jobs.get_mut(id) {
                job.timing = job.timing.sooner(now.mono_ms);
                job.rests = None;
            }
        }
    }

    // ── Into the records ─────────────────────────────────────

    /// What there is nothing to watch of in this project. Only as long as the answer that said so counts: a function or a plan
    /// can have come since.
    fn absent(&self, now_ms: i64) -> BTreeMap<ItemId, StatusReason> {
        let has_none = read::has_no_functions(self.still_known(FUNCTIONS, now_ms));
        let plan = self.still_known(ORGANIZATION, now_ms).get("plan").and_then(Value::as_str);
        let on_plan = plan.map(|plan| if plan == "free" { (ItemId::Op4, StatusReason::PlanFree) } else { (ItemId::Sb2, StatusReason::PlanNotFree) });
        let is_static = read::has_no_vercel_functions(self.still_known(DEPLOYMENT, now_ms), self.still_known(VERCEL_PROJECT, now_ms));
        let is_static = is_static.then_some((ItemId::Ap4, StatusReason::NoFunctions));
        has_none.then_some((ItemId::Sb6, StatusReason::NoEdgeFunctions)).into_iter().chain(is_static).chain(on_plan).collect()
    }

    fn coverage_after(&self, collector: &Collector, now_ms: i64) -> Result<Vec<IngestItem>, StoreError> {
        let all: Vec<Read<'_>> = self.jobs.values().map(|job| (job.collector, &job.kept.looks)).collect();
        // Which deployment is live only the project knows, and the details of one are asked for once. So what is said about its
        // functions rests on every look at the project.
        let resting = self.jobs.get(DEPLOYMENT).filter(|_| collector.id == VERCEL_PROJECT).map(|job| job.collector);
        let absent = self.absent(now_ms);
        let about = |one| coverage::after(one, &all, &absent, &self.project.alias, now_ms);
        Ok(std::iter::once(collector).chain(resting).map(about).collect::<Result<Vec<_>, _>>()?.concat())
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
        job.not_stored = 0;
        if taken.skipped.progress {
            // Something in between was lost. The stored one knows from where to go on.
            let fresh = Job::open(store, (&self.service_id, &self.connection.secret_ref), collector, &job.progress.target_id, now)?;
            (job.progress, job.kept) = (fresh.progress, fresh.kept);
        }
        Ok(())
    }

    fn days_left(&self, now_ms: i64) -> Option<IngestItem> {
        read::days_left(&self.project.alias, self.connection.expires_ms?, now_ms).ok().flatten()
    }
}

fn name_of(provider: Provider) -> &'static str {
    match provider {
        Provider::Supabase => "supabase",
        Provider::Vercel => "vercel",
    }
}

/// Whether it is known whom a note on the status page is about. Vercel's don't depend on it.
fn project_is_placed(book: &Book) -> bool {
    book.project.provider == Provider::Vercel || region_of(book.memory(PROJECT)).is_some()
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

/// The cells a count that names no stretch of time is about: `1hr` is the last hour, `7day` the last seven days. An answer can
/// take long, so what it knows goes from when it came to when it was asked for.
fn counted_cells(id: &str, (given_ms, now_ms): (i64, i64)) -> Option<Cells> {
    match id {
        // It writes about the same as the log, whose past is read in longer cells.
        RECENT_COUNTS => Some(Cells::between(spans::seam_after(now_ms - HOUR_MS), given_ms - UNSETTLED_MS, 60)),
        // The first of the seven may have begun before the answer does, and today is not over.
        DAILY_COUNTS => Some(Cells::between(now_ms - 7 * DAY_MS, given_ms, 86_400)),
        _ => None,
    }
}

fn first_cell(items: &[IngestItem]) -> Option<i64> {
    items.iter().filter_map(|item| if let IngestItem::Metric(series) = item { millis(&series.start) } else { None }).min()
}

/// Which other collectors know more about what was just found
fn sooner(found: &Found) -> Vec<&'static str> {
    let is_deployed = found.items.iter().any(|item| matches!(item, IngestItem::Event(event) if event.kind == EventKind::FunctionDeployed));
    let asked = collectors().iter().filter(|one| one.id.starts_with("supabase.") && one.schedule.sooner_when.is_some());
    let by_file = asked.filter(|one| found.items.iter().any(|item| matches!(item, IngestItem::Metric(series) if is_wanted(one, series))));
    let fails = found.items.iter().any(|item| matches!(item, IngestItem::Metric(series) if is_failing_function(series)));
    by_file.map(|one| one.id.as_str()).chain(is_deployed.then_some(ADVISORS)).chain(fails.then_some(FUNCTION_LOG)).collect()
}

fn is_failing_function(series: &MetricSeries) -> bool {
    series.metric == "http.server_errors" && series.target.0.starts_with("edge_functions@") && series.values.iter().flatten().any(|value| *value > 0.0)
}

fn is_wanted(collector: &Collector, series: &MetricSeries) -> bool {
    let Some(when) = &collector.schedule.sooner_when else { return false };
    let has = |name: &String, value: &String| series.dims.as_ref().and_then(|dims| dims.get(name)) == Some(value);
    series.metric == when.metric && when.dims.iter().flatten().all(|(name, value)| has(name, value)) && series.values.iter().flatten().any(|value| *value > 0.0)
}
