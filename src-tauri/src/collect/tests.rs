//! The whole way from "it is due" to the records, with answers made up here. No network, and a clock that is moved by hand.

use serde_json::{Value, json};

use super::*;
use crate::budget::{Moment, Share};
use crate::connect::{Permissions, known_items, note_permissions, place_of};
use crate::contracts::common::{Capability, ItemId, Reading, StatusReason};
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{ConnectionStatus, ExpirySource, ServiceSummary};
use crate::contracts::rules::Aggregation;
use crate::contracts::screen::FindingStatus;
use crate::store::{Answer, CoverageNow, Labels, MetricQuery, NewProject, Span, StoredConnection};
use crate::testing::TempDir;

pub(super) const START: i64 = 1_796_083_200_000;
const DAY_MS: i64 = 24 * HOUR_MS;
pub(super) const SERVICE: &str = "shop";

pub(super) type Said = Result<Vec<Vec<u8>>, Missed>;
type Answers = Box<dyn Fn(&Order, i64) -> Option<Said>>;

/// The collector, when, and the span
pub(super) type Asked = (String, i64, Option<(i64, i64)>);

pub(super) struct World {
    pub(super) store: Arc<Store>,
    pub(super) watch: Watch,
    pub(super) now: Moment,
    answers: Answers,
    pub(super) asked: Vec<Asked>,
    /// How far the clock of the PC is ahead
    ahead_ms: Option<i64>,
    /// How often it was asked until an answer came
    tries: usize,
    dir: TempDir,
}

fn connection(id: &str, secret: &str) -> StoredConnection {
    let status = ConnectionStatus::Ok;
    let expires_ms = Some(START + 30 * 24 * HOUR_MS);
    StoredConnection {
        id: id.to_owned(),
        provider: Provider::Supabase,
        secret_ref: secret.to_owned(),
        status,
        expires_ms,
        expiry_source: ExpirySource::User,
        created_ms: START,
    }
}

fn usual(id: &str) -> Value {
    match id {
        "supabase.projects" => json!([{"ref": "madeupref", "name": "Shop", "region": "eu-west-1", "status": "ACTIVE_HEALTHY"}]),
        "supabase.project" => json!({"status": "ACTIVE_HEALTHY", "region": "eu-west-1"}),
        "supabase.health" => {
            json!([{"name": "auth", "healthy": true, "status": "ACTIVE_HEALTHY"}, {"name": "db", "healthy": true, "status": "ACTIVE_HEALTHY"}])
        }
        "supabase.organization" => json!({"plan": "free"}),
        "supabase.disk" => json!({"timestamp": START, "metrics": {"fs_size_bytes": 8000, "fs_used_bytes": 2000}}),
        "supabase.readonly" => json!({"enabled": false}),
        "supabase.advisors" => json!({"lints": []}),
        "status.supabase" => json!({"incidents": []}),
        "status.supabase_components" => json!({"components": [{"name": "eu-west-1", "status": "operational"}]}),
        "vercel.project" => {
            json!({"id": "prj_made_up", "name": "Shop", "targets": {"production": {"id": "dpl_1", "aliasAssigned": START - HOUR_MS, "plan": "hobby"}}})
        }
        "vercel.deployments" => json!({"deployments": []}),
        "vercel.deployment_detail" => json!({"lambdas": [{"id": "l", "output": []}]}),
        "vercel.domains" => json!({"domains": [{"name": "shop.example", "verified": true}]}),
        "status.vercel" => json!({"incidents": []}),
        "supabase.functions" => json!([]),
        "supabase.backups" => json!({"pitr_enabled": false, "backups": []}),
        _ => json!({"result": []}),
    }
}

pub(super) fn say(body: &Value) -> Option<Said> {
    Some(Ok(vec![body.to_string().into_bytes()]))
}

pub(super) fn miss(reason: StatusReason, status: Option<u16>) -> Option<Said> {
    Some(Err(Missed { reason, status, sent: 1, ahead_ms: None }))
}

impl World {
    pub(super) fn new(answers: impl Fn(&Order, i64) -> Option<Said> + 'static) -> Self {
        Self::of(Provider::Supabase, answers)
    }

    pub(super) fn of(provider: Provider, answers: impl Fn(&Order, i64) -> Option<Said> + 'static) -> Self {
        let dir = TempDir::new();
        let store = Arc::new(Store::open(&dir.path().join("a.db")).unwrap());
        store.add_connection(&StoredConnection { provider, ..connection("key", "secret-1") }, &[]).unwrap();
        let project = NewProject {
            id: "project".to_owned(),
            connection_id: "key".to_owned(),
            provider,
            provider_id: if provider == Provider::Vercel { "prj_made_up" } else { "madeupref" }.to_owned(),
            name: "Shop".to_owned(),
            region: None,
            organization: Some("my-org".to_owned()),
        };
        assert!(store.create_service(&ServiceSummary { id: SERVICE.to_owned(), name: "Shop".to_owned() }, &[project], START).unwrap());
        let now = Moment { wall_ms: START, mono_ms: 0 };
        Self { watch: Watch::new(Arc::clone(&store)), store, now, answers: Box::new(answers), asked: Vec::new(), ahead_ms: None, tries: 1, dir }
    }

    /// Answers at once whatever is due, every five seconds.
    pub(super) fn runs(&mut self, for_ms: i64) {
        let end = self.now.mono_ms + for_ms;
        while self.now.mono_ms < end {
            let orders = self.watch.due(self.now, true);
            self.answer(orders);
            self.passes(5000);
        }
    }

    pub(super) fn answer(&mut self, orders: Vec<Order>) {
        for order in orders {
            let id = order.question.collector.id.clone();
            self.asked.push((id.clone(), self.now.wall_ms, order.question.span.map(|span| (span.start_ms, span.end_ms))));
            let page = b"node_memory_MemAvailable_bytes 5\nnode_memory_MemTotal_bytes 10\n".to_vec();
            let usual = || {
                if id == "supabase.metrics" { Ok(vec![page]) } else { Ok(order.question.each.iter().map(|_| usual(&id).to_string().into_bytes()).collect()) }
            };
            let answer = (self.answers)(&order, self.now.wall_ms).unwrap_or_else(usual);
            let answer = answer.map(|bodies| Reply { sent: self.tries * bodies.len(), bodies, ahead_ms: self.ahead_ms });
            // Whoever says no says when, and a timeout says nothing.
            let answer = answer.map_err(|missed| Missed { ahead_ms: self.ahead_ms.filter(|_| missed.status.is_some()), ..missed });
            if let Some(refused) = self.watch.take(order, answer, self.now) {
                self.store.refuse_connection(&refused.id, self.now.wall_ms).unwrap();
            }
        }
    }

    pub(super) fn passes(&mut self, ms: i64) {
        self.now = Moment { wall_ms: self.now.wall_ms + ms, mono_ms: self.now.mono_ms + ms };
    }

    /// Nobody answers. After a while the clock of the PC has to do, and only then is anything noted or judged.
    fn waits_for_the_time(&mut self) {
        for _ in 0..600 {
            self.watch.due(self.now, true);
            if self.watch.knows_the_time(self.now) {
                self.watch.due(self.now, true);
                return;
            }
            self.passes(1000);
        }
        panic!("the time is never known");
    }

    /// The app is closed and opened again.
    pub(super) fn restart(&mut self) {
        self.watch = Watch::new(Arc::clone(&self.store));
        self.asked.clear();
    }

    fn count(&self, id: &str) -> usize {
        self.asked.iter().filter(|(asked, _, _)| asked == id).count()
    }

    fn coverage(&self, item: ItemId) -> CoverageNow {
        let all = self.store.read(|view| view.coverage(SERVICE, self.time())).unwrap();
        all.into_iter().find(|one| one.item_id == item).unwrap()
    }

    /// Now, as whoever asks the records has to say it
    pub(super) fn time(&self) -> i64 {
        self.watch.time(self.now).wall_ms
    }

    pub(super) fn sql(&self, text: &str) {
        rusqlite::Connection::open(self.dir.path().join("a.db")).unwrap().execute_batch(text).unwrap();
    }

    fn state(&self, item: ItemId) -> (Option<Reading>, Option<StatusReason>) {
        let now = self.coverage(item);
        (now.reading, now.reason)
    }

    /// How many of the minutes between `ago` minutes and three minutes ago were read
    fn known_minutes(&self, metric: &str, target: &str, ago: i64) -> i64 {
        let query = MetricQuery { metric: metric.to_owned(), target: target.to_owned(), dims: Labels::new() };
        let (from, to) = (self.time() - ago * MINUTE_MS, self.time() - 3 * MINUTE_MS);
        self.store.read(|view| view.known_sum(SERVICE, &query, from, to)).unwrap().known_ms / MINUTE_MS
    }

    /// The sum of the last `window` milliseconds. None if not all of it is known.
    fn sum(&self, metric: &str, target: &str, window: i64) -> Option<f64> {
        let query = MetricQuery { metric: metric.to_owned(), target: target.to_owned(), dims: Labels::new() };
        let span = Span { agg: Aggregation::Sum, window, offset: 3 * MINUTE_MS, now: self.time(), min_known: 1.0, split: None };
        match self.store.read(|view| view.metric(SERVICE, &query, &span)).unwrap() {
            Answer::Known(value) => Some(value),
            _ => None,
        }
    }
}

fn is(order: &Order, id: &str) -> bool {
    order.question.collector.id == id
}

const READ: (Option<Reading>, Option<StatusReason>) = (Some(Reading::Ok), None);

#[test]
fn everything_is_read_within_a_minute_and_says_so() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    for item in [ItemId::Db5, ItemId::Db6, ItemId::Db7, ItemId::Sb1, ItemId::Sb2, ItemId::Sb3, ItemId::Sb4, ItemId::Sb5, ItemId::Sb7] {
        assert_eq!(world.state(item), READ, "{item:?}");
    }
    assert_eq!((world.coverage(ItemId::Sb6).capability, world.state(ItemId::Sb6).1), (Capability::NotApplicable, Some(StatusReason::NoEdgeFunctions)));
    assert_eq!((world.coverage(ItemId::Op4).capability, world.state(ItemId::Op4).1), (Capability::NotApplicable, Some(StatusReason::PlanFree)));
    assert_eq!(world.count("supabase.logs.functions"), 0);
}

#[test]
fn no_minute_of_the_log_is_left_out_and_the_day_before_is_fetched() {
    let mut world = World::new(|_, _| None);
    world.runs(20 * MINUTE_MS);
    let day = 23 * 60;
    assert_eq!(world.known_minutes("http.requests", "data_api@r1", day), day - 3, "a whole day is known");
    // The PC sleeps for three hours.
    world.passes(3 * HOUR_MS);
    assert_eq!(world.sum("http.requests", "data_api@r1", 2 * HOUR_MS), None, "nobody knows yet");
    assert_eq!(world.state(ItemId::Sb4), (Some(Reading::Unavailable), world.state(ItemId::Sb4).1), "an old reading doesn't count");
    world.runs(10 * MINUTE_MS);
    assert_eq!(world.known_minutes("http.requests", "data_api@r1", day), day - 3, "and again, without a hole at the seams");
    assert_eq!(world.state(ItemId::Sb4), READ);
}

#[test]
fn a_provider_that_is_down_is_never_silence() {
    let mut world = World::new(|_, now| if now >= START + 10 * MINUTE_MS { miss(StatusReason::ProviderError, Some(503)) } else { None });
    world.runs(10 * MINUTE_MS);
    assert_eq!(world.state(ItemId::Sb4), READ);
    world.runs(20 * MINUTE_MS);
    for item in [ItemId::Db5, ItemId::Db7, ItemId::Sb1, ItemId::Sb4, ItemId::Sb5] {
        assert_eq!(world.state(item), (Some(Reading::Unavailable), Some(StatusReason::ProviderError)), "{item:?}");
    }
    assert_eq!(world.sum("http.requests", "data_api@r1", 10 * MINUTE_MS), None, "no zeros for what was not read");
    world.answers = Box::new(|_, _| None);
    world.runs(10 * MINUTE_MS);
    assert_eq!((world.state(ItemId::Sb4), world.sum("http.requests", "data_api@r1", 25 * MINUTE_MS)), (READ, Some(0.0)), "it is made up for afterwards");
}

#[test]
fn a_refused_key_is_not_used_again_and_every_item_says_why() {
    let mut world = World::new(|_, now| if now >= START + 5 * MINUTE_MS { miss(StatusReason::TokenInvalid, Some(401)) } else { None });
    world.runs(5 * MINUTE_MS);
    world.asked.clear();
    world.runs(HOUR_MS);
    let first = world.asked[0].1;
    assert!(world.asked.iter().all(|(_, at, _)| *at == first), "nothing is asked after the no");
    for item in [ItemId::Db5, ItemId::Db6, ItemId::Db7, ItemId::Sb1, ItemId::Sb3, ItemId::Sb4, ItemId::Sb5] {
        assert_eq!(world.state(item).1, Some(StatusReason::TokenInvalid), "{item:?}");
    }
    assert_eq!(world.store.connections().unwrap()[0].status, ConnectionStatus::Invalid);
}

#[test]
fn an_answer_to_an_old_key_says_nothing_about_the_new_one() {
    let mut world = World::new(|_, _| None);
    let old = world.watch.due(world.now, true).remove(0);
    world.store.change_secret("key", "secret-2", (None, ExpirySource::Unknown), &[], START).unwrap();
    let fresh = world.watch.due(world.now, true);
    assert!(!fresh.is_empty(), "the new key is tried at once");
    let refused = Err(Missed { reason: StatusReason::TokenInvalid, status: Some(401), sent: 1, ahead_ms: None });
    assert_eq!(world.watch.take(old, refused, world.now), None);
    world.answer(fresh);
    world.runs(MINUTE_MS);
    assert_eq!(world.state(ItemId::Sb1), READ);
}

#[test]
fn what_an_old_key_could_read_says_nothing_about_the_new_one() {
    let mut world = World::new(|_, _| None);
    world.runs(5 * MINUTE_MS);
    world.store.refuse_connection("key", world.now.wall_ms).unwrap();
    world.runs(5000);
    world.store.change_secret("key", "secret-2", (None, ExpirySource::Unknown), &[], world.now.wall_ms).unwrap();
    world.answers = Box::new(|order, _| if is(order, "supabase.advisors") { miss(StatusReason::MissingPermission, Some(403)) } else { None });
    world.asked.clear();
    world.runs(MINUTE_MS);
    assert_eq!((world.count("supabase.advisors"), world.count("supabase.backups")), (1, 1), "nothing rests on what the old one read");
    assert_eq!((world.state(ItemId::Sb3), world.state(ItemId::Sb1)), ((Some(Reading::Unavailable), Some(StatusReason::MissingPermission)), READ));
}

#[test]
fn a_missing_permission_is_named_and_the_rest_goes_on() {
    let mut world = World::new(|order, _| if is(order, "supabase.advisors") { miss(StatusReason::MissingPermission, Some(403)) } else { None });
    world.runs(MINUTE_MS);
    let advisors = world.coverage(ItemId::Sb3);
    assert_eq!((advisors.capability, advisors.missing_permissions), (Capability::NeedsSetup, vec!["Advisors".to_owned()]));
    assert_eq!(world.state(ItemId::Sb4), READ);
    world.answers = Box::new(|_, _| None);
    world.runs(11 * MINUTE_MS);
    assert_eq!(world.state(ItemId::Sb3), READ, "a permission that was added is noticed by itself");
}

#[test]
fn another_shape_is_no_zero() {
    let mut world = World::new(|order, _| if is(order, "supabase.logs.edge") { say(&json!({"rows": []})) } else { None });
    world.runs(5 * MINUTE_MS);
    assert_eq!(world.state(ItemId::Sb4), (Some(Reading::Unavailable), Some(StatusReason::FormatChanged)));
    assert_eq!(world.sum("http.server_errors", "data_api@r1", 2 * MINUTE_MS), None);
}

#[test]
fn a_look_of_the_apps_own_never_hides_somebody_who_signs_in() {
    let world = World::new(|order, _| {
        let span = order.question.span.filter(|_| is(order, "supabase.logs.edge"))?;
        let looks = (0..).map(|look| START + look * 5 * MINUTE_MS).take_while(|at| *at < span.end_ms).filter(|at| *at >= span.start_ms);
        let row = |at| json!({"minute": at, "service": "auth", "caller": "unknown", "requests": 1, "server_errors": 0, "client_errors": 0, "rate_limited": 0, "p95_ms": 9});
        say(&json!({"result": looks.map(row).collect::<Vec<_>>()}))
    });
    let mut world = world;
    world.runs(30 * MINUTE_MS);
    assert_eq!(world.sum("http.requests", "auth@r1", 20 * MINUTE_MS), Some(4.0), "the log leaves the app's own looks out by itself");
}

#[test]
fn a_restart_goes_on_where_it_stopped() {
    let mut world = World::new(|_, _| None);
    world.runs(10 * MINUTE_MS);
    let up_to = world.asked.iter().filter(|(id, _, _)| id == "supabase.logs.edge").filter_map(|(_, _, span)| span.map(|span| span.1)).max().unwrap();
    world.restart();
    world.passes(5 * MINUTE_MS);
    world.runs(MINUTE_MS);
    let first = world.asked.iter().find(|(id, _, _)| id == "supabase.logs.edge").unwrap().2.unwrap();
    assert_eq!(first.0, up_to - 5 * MINUTE_MS);
    assert_eq!((world.count("supabase.advisors"), world.count("supabase.backups")), (0, 0), "what is read a few times a day is still good");
    assert_eq!(world.state(ItemId::Sb6).1, Some(StatusReason::NoEdgeFunctions));
    assert!(world.dir.path().exists());
}

#[test]
fn what_was_found_makes_others_look_sooner() {
    let world = World::new(|order, now| {
        let later = now >= START + 20 * MINUTE_MS;
        let version = if later { 2 } else { 1 };
        let error = json!({"minute": now.div_euclid(MINUTE_MS) * MINUTE_MS - 2 * MINUTE_MS, "sqlstate": "25006", "constraint_name": null, "errors": 1});
        match order.question.collector.id.as_str() {
            "supabase.functions" => say(&json!([{"id": "f1", "slug": "pay", "status": "ACTIVE", "version": version, "updated_at": START}])),
            "supabase.logs.edge" if later => failing(order, now),
            "supabase.logs.db_errors" if later => say(&json!({"result": [error]})),
            _ => None,
        }
    });
    let mut world = world;
    world.runs(20 * MINUTE_MS);
    assert_eq!((world.count("supabase.advisors"), world.count("supabase.logs.functions")), (1, 0));
    let read_only = world.count("supabase.readonly");
    world.runs(6 * MINUTE_MS);
    assert_eq!(world.count("supabase.advisors"), 2, "a function was deployed");
    assert!(world.count("supabase.logs.functions") >= 1, "a function failed");
    assert!(world.count("supabase.readonly") > read_only, "the database refused to write");
}

#[test]
fn an_answer_that_was_cut_off_is_asked_for_in_smaller_parts() {
    let world = World::new(|order, _| {
        let span = order.question.span.filter(|_| is(order, "supabase.logs.db_errors"))?;
        let minutes = (span.end_ms - span.start_ms) / MINUTE_MS;
        let row = json!({"minute": span.start_ms, "sqlstate": "23505", "constraint_name": null, "errors": 1});
        say(&json!({ "result": vec![row; if minutes > 10 { 1000 } else { 1 }] }))
    });
    let mut world = world;
    world.runs(10_000);
    assert_eq!(world.sum("db.errors", "database@r1", 30 * MINUTE_MS), None, "what was cut off is not known");
    world.runs(40 * MINUTE_MS);
    assert_eq!(world.state(ItemId::Db5), READ);
    assert!(world.sum("db.errors", "database@r1", 30 * MINUTE_MS).is_some(), "it is made up for");
}

#[test]
fn the_old_recent_counts_stop_once_the_log_answers() {
    let mut world = World::new(|_, _| None);
    world.runs(10 * MINUTE_MS);
    assert!(world.count("supabase.usage_recent") <= 1);
    let mut without = World::new(|order, _| if is(order, "supabase.logs.edge") { miss(StatusReason::Timeout, None) } else { None });
    without.runs(10 * MINUTE_MS);
    assert!(without.count("supabase.usage_recent") >= 9);
    assert_eq!(without.state(ItemId::Sb4), (Some(Reading::Unavailable), Some(StatusReason::Timeout)), "counts alone don't show a failure");
}

#[test]
fn nothing_is_asked_without_a_service() {
    let dir = TempDir::new();
    let mut watch = Watch::new(Arc::new(Store::open(&dir.path().join("a.db")).unwrap()));
    assert!(watch.due(Moment { wall_ms: START, mono_ms: 0 }, true).is_empty());
}

#[test]
fn the_records_are_told_every_minute_that_the_app_is_on() {
    let world = World::new(|_, _| None);
    let mut house = House::default();
    house.look_after(&world.store, START, false);
    assert_eq!((house.alive_ms, house.tidy_ms), (Some(START), None), "nothing is deleted before the provider told the time");
    house.look_after(&world.store, START, true);
    assert_eq!((house.alive_ms, house.tidy_ms), (Some(START), Some(START)));
    house.look_after(&world.store, START + MINUTE_MS - 1, false);
    assert_eq!(house.alive_ms, Some(START));
    house.look_after(&world.store, START + MINUTE_MS, false);
    assert_eq!((house.alive_ms, house.tidy_ms), (Some(START + MINUTE_MS), Some(START)));
    house.look_after(&world.store, START - HOUR_MS, false);
    assert_eq!(house.alive_ms, Some(START - HOUR_MS), "also after the clock was set back");
}

/// A log that counts one request to the Data API in every minute that is over, in the cells it was asked for
fn busy(order: &Order, provider_ms: i64) -> Option<Said> {
    let span = order.question.span.filter(|_| is(order, "supabase.logs.edge"))?;
    let mut cells = std::collections::BTreeMap::new();
    for at in (span.start_ms..span.end_ms.min(provider_ms)).step_by(60_000) {
        *cells.entry(at.div_euclid(i64::from(span.step_sec) * 1000) * i64::from(span.step_sec) * 1000).or_insert(0) += 1;
    }
    let row = |(at, count): (&i64, &i32)| json!({"minute": at, "service": "data_api", "caller": "browser", "requests": count, "server_errors": 0, "client_errors": 0, "rate_limited": 0, "p95_ms": 9});
    say(&json!({ "result": cells.iter().map(row).collect::<Vec<_>>() }))
}

#[test]
fn the_minutes_around_a_pause_are_counted_and_not_taken_for_silence() {
    let mut world = World::new(busy);
    world.runs(23 * MINUTE_MS);
    world.passes(HOUR_MS);
    world.runs(20 * MINUTE_MS);
    assert_eq!(world.sum("http.requests", "data_api@r1", 100 * MINUTE_MS), Some(100.0));
}

#[test]
fn a_pc_whose_clock_is_ahead_records_no_silence() {
    const AHEAD: i64 = 10 * MINUTE_MS;
    let mut world = World::new(|order, now| busy(order, now - AHEAD));
    world.ahead_ms = Some(AHEAD);
    world.runs(30 * MINUTE_MS);
    world.now.wall_ms -= AHEAD;
    assert_eq!(world.time(), world.now.wall_ms, "the clock was put right");
    assert_eq!(world.sum("http.requests", "data_api@r1", 15 * MINUTE_MS), Some(15.0));
}

#[test]
fn a_key_that_was_refused_elsewhere_leaves_nothing_looking_well() {
    let mut world = World::new(|_, _| None);
    world.runs(5 * MINUTE_MS);
    assert_eq!(world.state(ItemId::Sb4), READ);
    world.store.refuse_connection("key", world.now.wall_ms).unwrap();
    world.runs(5000);
    for item in [ItemId::Db5, ItemId::Db6, ItemId::Sb1, ItemId::Sb3, ItemId::Sb4, ItemId::Sb5] {
        assert_eq!(world.state(item).1, Some(StatusReason::TokenInvalid), "{item:?}");
    }
}

#[test]
fn a_no_to_a_question_about_the_past_counts_as_well() {
    let mut world = World::new(|order, _| if matches!(order.question.share, Share::Backfill) { miss(StatusReason::TokenInvalid, Some(401)) } else { None });
    world.runs(MINUTE_MS);
    assert_eq!(world.store.connections().unwrap()[0].status, ConnectionStatus::Invalid);
}

#[test]
fn answers_that_take_long_are_no_zeros_for_what_happened_meanwhile() {
    let mut world = World::new(|order, _| if is(order, "supabase.logs.edge") { miss(StatusReason::Timeout, None) } else { None });
    world.runs(5000);
    let orders = world.watch.due(Moment { wall_ms: world.now.wall_ms + HOUR_MS, mono_ms: world.now.mono_ms + HOUR_MS }, true);
    assert!(orders.iter().any(|order| is(order, "supabase.usage_recent")));
    world.passes(HOUR_MS + 10 * MINUTE_MS);
    world.answer(orders);
    assert_eq!(world.known_minutes("http.requests", "auth@r1", 10), 0);
    assert!(world.known_minutes("http.requests", "auth@r1", 30) > 15);
}

#[test]
fn a_site_without_functions_is_read_and_looks_healthy() {
    let mut world = World::of(Provider::Vercel, |_, _| None);
    world.runs(5 * MINUTE_MS);
    assert_eq!(world.state(ItemId::Op1), READ);
    assert_eq!((world.coverage(ItemId::Ap4).capability, world.state(ItemId::Ap4).1), (Capability::NotApplicable, Some(StatusReason::NoFunctions)));
    assert_eq!(world.state(ItemId::In1).1, Some(StatusReason::NotCheckedYet), "nobody has opened the site yet");
    assert_eq!((world.count("vercel.deployment_detail"), world.count("vercel.runtime_logs"), world.count("vercel.projects")), (1, 0, 0));
    assert!(!world.asked.iter().any(|(id, _, _)| id.contains("supabase")));
}

#[test]
fn a_new_deployment_is_looked_at_and_its_functions_are_not_called_well() {
    let world = World::of(Provider::Vercel, |order, now| {
        let is_new = now >= START + 10 * MINUTE_MS;
        let live =
            json!({"id": "prj_made_up", "name": "Shop", "targets": {"production": {"id": "dpl_2", "aliasAssigned": START + 9 * MINUTE_MS, "plan": "hobby"}}});
        let detail = json!({"lambdas": [{"id": "l", "output": [{"path": "api"}]}]});
        match order.question.collector.id.as_str() {
            "vercel.project" if is_new => say(&live),
            "vercel.deployment_detail" if is_new => {
                assert_eq!(order.question.each[0]["deploymentId"], "dpl_2");
                say(&detail)
            }
            _ => None,
        }
    });
    let mut world = world;
    world.runs(12 * MINUTE_MS);
    assert_eq!(world.count("vercel.deployment_detail"), 2);
    let functions = world.coverage(ItemId::Ap4);
    assert_eq!((functions.capability, functions.reading, functions.reason), (Capability::Unsupported, None, Some(StatusReason::NotBuilt)));
}

#[test]
fn a_refused_vercel_key_is_said_everywhere_and_not_used_again() {
    let mut world = World::of(Provider::Vercel, |_, now| if now >= START + 5 * MINUTE_MS { miss(StatusReason::TokenInvalid, Some(403)) } else { None });
    world.runs(10 * MINUTE_MS);
    assert_eq!([ItemId::Op1, ItemId::Ap4].map(|item| world.state(item).1), [Some(StatusReason::TokenInvalid); 2]);
    assert_eq!(world.store.connections().unwrap()[0].status, ConnectionStatus::Invalid);
}

#[test]
fn a_new_deployment_nobody_could_look_at_is_not_one_without_functions() {
    let world = World::of(Provider::Vercel, |order, now| {
        let live =
            json!({"id": "prj_made_up", "name": "Shop", "targets": {"production": {"id": "dpl_2", "aliasAssigned": START + 9 * MINUTE_MS, "plan": "hobby"}}});
        match order.question.collector.id.as_str() {
            _ if now < START + 10 * MINUTE_MS => None,
            "vercel.project" => say(&live),
            "vercel.deployment_detail" => miss(StatusReason::ProviderError, Some(500)),
            _ => None,
        }
    });
    let mut world = world;
    world.runs(9 * MINUTE_MS);
    assert_eq!(world.coverage(ItemId::Ap4).capability, Capability::NotApplicable);
    world.restart();
    world.runs(10 * MINUTE_MS);
    assert_eq!((world.coverage(ItemId::Ap4).capability, world.state(ItemId::Ap4)), (Capability::Unsupported, (None, Some(StatusReason::NotBuilt))));
}

#[test]
fn the_window_hears_that_a_key_was_refused_but_not_about_a_swapped_one() {
    let world = World::new(|_, _| None);
    let connections = Connections::new("io.example.app");
    let hear = |one: &StoredConnection| tauri::async_runtime::block_on(refused(&connections, &world.store, one, START));
    let stored = world.store.connections().unwrap().remove(0);
    let old = StoredConnection { secret_ref: "an older one".to_owned(), ..stored.clone() };
    assert_eq!(hear(&old), None);
    assert_eq!(hear(&stored), Some(ConnectionChanged { provider: Provider::Supabase, status: ConnectionStatus::Invalid }));
}

#[test]
fn what_does_not_apply_ends_with_the_answer_it_rests_on() {
    let no = |order: &Order, _| {
        let is_lost = is(order, "supabase.functions") || is(order, "supabase.organization");
        if is_lost { miss(StatusReason::MissingPermission, Some(403)) } else { None }
    };
    for is_swapped in [false, true] {
        let mut world = World::new(|_, _| None);
        world.runs(MINUTE_MS);
        assert_eq!([ItemId::Sb6, ItemId::Op4].map(|item| world.coverage(item).capability), [Capability::NotApplicable; 2]);
        world.answers = Box::new(no);
        if is_swapped {
            world.store.change_secret("key", "secret-2", (None, ExpirySource::Unknown), &[], world.now.wall_ms).unwrap();
            world.runs(MINUTE_MS);
        } else {
            world.passes(24 * HOUR_MS);
            world.runs(10 * MINUTE_MS);
        }
        let now = [ItemId::Sb6, ItemId::Op4].map(|item| world.coverage(item)).map(|row| (row.capability, row.reason));
        // The log decides about functions, and it still answers.
        assert_eq!(now, [(Capability::On, None), (Capability::On, Some(StatusReason::MissingPermission))], "swapped: {is_swapped}");
    }
}

#[test]
fn one_missed_answer_does_not_bring_back_what_does_not_apply() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    world.answers = Box::new(|order, _| if is(order, "supabase.functions") { miss(StatusReason::Timeout, None) } else { None });
    world.runs(4 * MINUTE_MS + 15_000);
    assert_eq!((world.count("supabase.functions"), world.coverage(ItemId::Sb6).capability), (2, Capability::NotApplicable));
    world.runs(5 * MINUTE_MS);
    assert_eq!(world.state(ItemId::Sb6), (Some(Reading::Ok), None), "the log says how functions do, whether or not there is a list");
}

/// An Edge Function that is called once a minute and always fails
fn failing(order: &Order, provider_ms: i64) -> Option<Said> {
    if is(order, "supabase.functions") {
        return say(&json!([{"id": "f1", "slug": "pay", "status": "ACTIVE", "version": 1, "updated_at": START}]));
    }
    let Ok(bodies) = busy(order, provider_ms)? else { return None };
    let calls: Value = serde_json::from_slice(&bodies[0]).unwrap();
    let failed = calls["result"].as_array()?.iter().map(|row| {
        let failed = json!({"minute": row["minute"], "service": "functions", "caller": "browser", "requests": row["requests"], "server_errors": row["requests"], "client_errors": 0, "rate_limited": 0, "p95_ms": 9});
        [row.clone(), failed]
    });
    say(&json!({ "result": failed.flatten().collect::<Vec<_>>() }))
}

#[test]
fn a_pc_whose_clock_is_wrong_reads_the_same_as_one_that_is_right() {
    for ahead in [0, 10 * MINUTE_MS, -10 * MINUTE_MS, 2 * HOUR_MS, -2 * HOUR_MS, 25 * HOUR_MS, -25 * HOUR_MS] {
        let mut world = World::new(move |order, now| failing(order, now - ahead));
        world.ahead_ms = Some(ahead);
        world.runs(70 * MINUTE_MS);
        assert_eq!(world.time(), world.now.wall_ms - ahead);
        assert_eq!(world.sum("http.server_errors", "edge_functions@r1", HOUR_MS), Some(60.0), "{ahead}");
        assert_eq!(world.sum("http.requests", "data_api@r1", HOUR_MS), Some(60.0), "{ahead}");
        assert_eq!(world.known_minutes("http.requests", "data_api@r1", 23 * 60), 23 * 60 - 3, "{ahead}");
        assert_eq!((world.state(ItemId::Sb4), world.state(ItemId::Sb6)), (READ, READ), "{ahead}");
        assert!(world.count("supabase.logs.functions") > 5, "{ahead}");
    }
}

#[test]
fn facts_and_lists_count_at_once_after_a_wrong_clock_was_put_right() {
    for ahead in [2 * HOUR_MS, 25 * HOUR_MS] {
        let mut world = World::new(|_, _| None);
        world.ahead_ms = Some(ahead);
        world.runs(5 * MINUTE_MS);
        world.now.wall_ms -= ahead;
        world.ahead_ms = Some(0);
        let lint = json!({"name": "rls_disabled", "title": "t", "level": "ERROR", "categories": ["SECURITY"], "cache_key": "k", "metadata": {"schema": "public", "name": "orders", "type": "table"}});
        world.answers = Box::new(move |order, _| match order.question.collector.id.as_str() {
            "supabase.readonly" => say(&json!({"enabled": true})),
            "supabase.advisors" => say(&json!({"lints": [lint]})),
            _ => None,
        });
        world.runs(11 * MINUTE_MS);
        let is_locked = world.store.read(|view| view.fact(SERVICE, "db.read_only", "database@r1", world.time())).unwrap();
        assert!(format!("{is_locked:?}").contains("Bool(true)"), "{ahead}: {is_locked:?}");
        world.passes(6 * HOUR_MS);
        world.runs(MINUTE_MS);
        let list = world.store.read(|view| view.objects(SERVICE, "advisor.security", "supabase@r1", world.time())).unwrap();
        assert_eq!(list.map(|list| list.objects.len()), Some(1), "{ahead}");
    }
}

/// `busy`, and plain counts that say three requests in every minute
fn counted_twice(order: &Order, now: i64) -> Option<Said> {
    let minute = now.div_euclid(MINUTE_MS) * MINUTE_MS;
    let row = |ago: i64| {
        let time = crate::store::iso(minute - ago * MINUTE_MS).unwrap().0;
        json!({"timestamp": time, "total_rest_requests": 3, "total_auth_requests": 0, "total_storage_requests": 0, "total_realtime_requests": 0})
    };
    if is(order, "supabase.usage_recent") { say(&json!({"result": (0..60).map(row).collect::<Vec<_>>()})) } else { busy(order, now) }
}

#[test]
fn a_timeout_of_the_log_does_not_bring_back_the_plain_counts() {
    let mut world = World::new(counted_twice);
    world.runs(40 * MINUTE_MS);
    assert_eq!(world.sum("http.requests", "data_api@r1", 2 * HOUR_MS), Some(120.0));
    world.answers = Box::new(|order, now| if is(order, "supabase.logs.edge") { miss(StatusReason::Timeout, None) } else { counted_twice(order, now) });
    let before = world.count("supabase.usage_recent");
    world.runs(20 * MINUTE_MS);
    assert_eq!(world.count("supabase.usage_recent"), before);
    world.answers = Box::new(counted_twice);
    world.runs(20 * MINUTE_MS);
    assert_eq!(world.sum("http.requests", "data_api@r1", 2 * HOUR_MS), Some(120.0), "the log wins");
}

#[test]
fn once_the_log_answers_it_replaces_what_the_plain_counts_said() {
    let mut world =
        World::new(
            |order, now| {
                if is(order, "supabase.logs.edge") && now < START + 90 * MINUTE_MS { miss(StatusReason::Timeout, None) } else { counted_twice(order, now) }
            },
        );
    world.runs(80 * MINUTE_MS);
    assert_eq!(world.sum("http.requests", "data_api@r1", HOUR_MS), Some(168.0), "until then they stand in, without the twelve looks of the app itself");
    world.runs(40 * MINUTE_MS);
    assert_eq!(world.sum("http.requests", "data_api@r1", 4 * HOUR_MS), Some(240.0));
}

#[test]
fn what_was_read_is_not_remembered_if_it_could_not_be_stored() {
    let version = |now: i64| if now >= START + 10 * MINUTE_MS { 2 } else { 1 };
    let mut world = World::new(move |order, now| {
        let list = || say(&json!([{"id": "f1", "slug": "pay", "status": "ACTIVE", "version": version(now), "updated_at": now}]));
        if is(order, "supabase.functions") { list() } else { None }
    });
    world.runs(9 * MINUTE_MS);
    world.sql("CREATE TRIGGER trouble BEFORE INSERT ON event BEGIN SELECT RAISE(ABORT, 'trouble'); END;");
    world.asked.clear();
    world.runs(HOUR_MS);
    let deployed = |world: &World| world.store.read(|view| view.events_between(SERVICE, START, world.time())).unwrap().len();
    assert_eq!(deployed(&world), 0);
    assert!(world.count("supabase.functions") <= 16, "it is tried less and less often, not {} times", world.count("supabase.functions"));
    world.sql("DROP TRIGGER trouble;");
    world.runs(6 * MINUTE_MS);
    assert_eq!(deployed(&world), 1, "the new version is told as soon as it can be stored");
}

#[test]
fn a_first_failure_with_a_new_key_is_not_covered_by_what_the_old_one_read() {
    let mut world = World::new(|_, _| None);
    world.runs(5 * MINUTE_MS);
    world.store.change_secret("key", "secret-2", (None, ExpirySource::Unknown), &[], world.now.wall_ms).unwrap();
    world.answers = Box::new(|order, _| if is(order, "supabase.advisors") { miss(StatusReason::ProviderError, Some(500)) } else { None });
    world.runs(10_000);
    assert_eq!(world.state(ItemId::Sb3), (Some(Reading::Unavailable), Some(StatusReason::ProviderError)));
}

#[test]
fn trouble_on_the_status_page_begins_at_the_right_time_after_a_restart_with_a_wrong_clock() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    world.answers = Box::new(|order, _| {
        let part = json!({"components": [{"name": "eu-west-1", "status": "major_outage"}]});
        if is(order, "status.supabase_components") { say(&part) } else { None }
    });
    world.restart();
    world.now.wall_ms += 2 * HOUR_MS;
    world.ahead_ms = Some(2 * HOUR_MS);
    world.runs(6 * MINUTE_MS);
    let told = world.store.read(|view| view.events_between(SERVICE, START, START + DAY_MS)).unwrap();
    assert_eq!(told.len(), 1);
    assert!(crate::store::millis(&told[0].at).unwrap() < START + 10 * MINUTE_MS);
}

#[test]
fn an_outage_is_noted_at_the_right_time_also_if_nobody_else_answers_well() {
    for status in [Some(503), None] {
        for ahead in [2 * HOUR_MS, -2 * HOUR_MS] {
            let mut world = World::new(|_, _| None);
            world.runs(MINUTE_MS);
            world.answers = Box::new(move |order, _| match order.question.collector.id.as_str() {
                "status.supabase_components" => say(&json!({"components": [{"name": "eu-west-1", "status": "major_outage"}]})),
                id if id.starts_with("status.") => None,
                _ => miss(StatusReason::Timeout, status),
            });
            world.restart();
            world.now.wall_ms += ahead;
            world.ahead_ms = Some(ahead);
            world.runs(8 * MINUTE_MS);
            let told = world.store.read(|view| view.events_between(SERVICE, START - DAY_MS, START + DAY_MS)).unwrap();
            let at: Vec<_> = told.iter().map(|one| crate::store::millis(&one.at).unwrap()).collect();
            assert_eq!(at.len(), 1, "{status:?} {ahead}");
            assert!((START..START + 10 * MINUTE_MS).contains(&at[0]), "{status:?} {ahead}: {}", at[0] - START);
        }
    }
}

#[test]
fn errors_alone_put_a_clock_right_that_is_wrong_by_hours_but_make_nothing_sure() {
    for (reason, is_heard) in [(StatusReason::ProviderError, true), (StatusReason::BlockedOnTheWay, false)] {
        let mut world = World::new(move |_, _| miss(reason, Some(403)));
        (world.now.wall_ms, world.ahead_ms) = (START + 2 * HOUR_MS, Some(2 * HOUR_MS));
        world.runs(30_000);
        assert_eq!((world.time() == world.now.wall_ms - 2 * HOUR_MS, world.watch.is_sure_of_the_time(world.now)), (is_heard, false), "{reason:?}");
    }
    let mut world = World::new(|_, _| Some(Ok(vec![b" <html>Sign in to the network</html>".to_vec()])));
    world.ahead_ms = Some(2 * HOUR_MS);
    world.runs(30_000);
    assert!(!world.watch.is_sure_of_the_time(world.now) && world.time() == world.now.wall_ms, "a page is not from the provider");
    let mut world = World::new(|_, _| say(&json!({"error": "blocked"})));
    world.ahead_ms = Some(2 * HOUR_MS);
    world.now.wall_ms += 2 * HOUR_MS;
    world.runs(30_000);
    assert!(!world.watch.is_sure_of_the_time(world.now), "nor is something that means nothing here");
}

/// The picture at this moment, after the app has noted that it is on
fn picture_of(world: &World) -> crate::contracts::screen::HomeSnapshot {
    world.store.alive(world.time()).unwrap();
    picture::make(&world.store, SERVICE, Known { ahead_ms: 0, is_starting: false }, world.now.wall_ms).unwrap().home
}

#[test]
fn taking_the_connection_away_is_no_recovery() {
    for (reason, status, rule) in [(StatusReason::ProviderError, 503, "a-6.no-data"), (StatusReason::TokenInvalid, 401, "a-6.reconnect")] {
        let mut world = World::new(|_, _| None);
        world.runs(5 * MINUTE_MS);
        picture_of(&world);
        world.answers = Box::new(move |_, _| miss(reason, Some(status)));
        let each_minute = |world: &mut World, minutes: i64| (0..minutes).map(|_| (world.runs(MINUTE_MS), picture_of(world)).1).last().unwrap();
        let told = serde_json::to_string(&each_minute(&mut world, 45)).unwrap();
        assert!(told.contains(&format!("rule.{rule}.title")), "{told}");
        world.store.remove_connection("key").unwrap();
        let told = serde_json::to_string(&each_minute(&mut world, 15)).unwrap();
        assert!(!told.contains(&format!("rule.{rule}.resolved")), "{told}");
        assert!(!told.contains("warming_up_where"), "nobody collects anything: {told}");
        let records = rusqlite::Connection::open(world.dir.path().join("a.db")).unwrap();
        let is_no_recovery = "SELECT count(*) FROM finding WHERE rule_id = ?1 AND body_json ->> '$.recovery' IS NULL";
        let ended: i64 = records.query_row(is_no_recovery, [rule], |row| row.get(0)).unwrap();
        assert_eq!(ended, 1, "it may end, but nobody says that all is well");
    }
}

#[test]
fn a_connection_taken_away_just_before_the_end_is_noted_at_the_next_start() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    world.store.remove_connection("key").unwrap();
    world.restart();
    assert!(world.watch.due(world.now, true).is_empty());
    assert_eq!(world.state(ItemId::Sb3), (Some(Reading::Unavailable), Some(StatusReason::NotConnected)));
    assert!(world.watch.has_changed() && !world.watch.can_ask(), "the picture is made anew, and nobody waits for the time");
    world.watch.due(world.now, true);
    assert!(!world.watch.has_changed(), "once is enough");
}

#[test]
fn what_does_not_exist_yet_is_not_about_to_come() {
    let mut world = World::of(Provider::Vercel, |order, _| {
        is(order, "vercel.deployment_detail").then(|| say(&json!({"lambdas": [{"id": "l", "output": [{"type": "lambda", "path": "api"}]}]}))).flatten()
    });
    world.runs(MINUTE_MS);
    assert_eq!((world.coverage(ItemId::Ap4).capability, world.state(ItemId::Ap4)), (Capability::Unsupported, (None, Some(StatusReason::NotBuilt))));
    // The look from outside has its own hour, and doesn't run here.
    for item in [ItemId::In1, ItemId::In2, ItemId::In3, ItemId::Se5] {
        assert_eq!(world.state(item), (Some(Reading::Unavailable), Some(StatusReason::NotCheckedYet)), "{item:?}");
    }
    let told = serde_json::to_string(&picture_of(&world)).unwrap();
    assert!(!told.contains("warming_up"), "{told}");
}

#[test]
fn every_item_has_a_row_before_anything_answered() {
    for provider in [Provider::Supabase, Provider::Vercel] {
        let mut world = World::of(provider, |_, _| None);
        world.waits_for_the_time();
        let rows = || world.store.read(|view| view.coverage(SERVICE, world.time())).unwrap();
        let known: Vec<ItemId> = known_items().into_iter().filter(|item| place_of(*item).unwrap().0 == provider).collect();
        assert_eq!(known.iter().filter(|item| !rows().iter().any(|row| row.item_id == **item)).count(), 0, "{:?}", rows());
        assert_eq!(rows().len(), known.len());
        for row in rows() {
            assert_ne!(row.reading, Some(Reading::Ok), "{row:?}");
            assert!(row.since_ms.is_some() || row.item_id == ItemId::Ap4, "how long it is unread is counted from here: {row:?}");
        }
    }
}

#[test]
fn what_was_read_before_a_start_stays_and_a_row_that_is_missing_is_added() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    world.sql("DELETE FROM coverage WHERE item_id = 'SB-4'; UPDATE coverage SET reading = 'unavailable', reason = 'timeout' WHERE item_id = 'SB-1'");
    world.restart();
    world.waits_for_the_time();
    assert_eq!(world.state(ItemId::Sb1), (Some(Reading::Unavailable), Some(StatusReason::Timeout)), "a row that is there is left alone");
    assert_eq!(world.state(ItemId::Sb4), READ, "it is still known how the last look went");
}

#[test]
fn a_refusal_is_noted_once() {
    let mut world = World::new(|_, _| miss(StatusReason::TokenInvalid, Some(401)));
    world.sql(
        "CREATE TABLE writes (n); CREATE TRIGGER counts AFTER INSERT ON coverage WHEN NEW.item_id = 'SB-4' BEGIN INSERT INTO writes VALUES (1); END;
        CREATE TRIGGER counts_again AFTER UPDATE ON coverage WHEN NEW.item_id = 'SB-4' BEGIN INSERT INTO writes VALUES (1); END;",
    );
    world.runs(MINUTE_MS);
    let records = rusqlite::Connection::open(world.dir.path().join("a.db")).unwrap();
    assert_eq!(records.query_row("SELECT count(*) FROM writes", [], |row| row.get::<_, i64>(0)).unwrap(), 1);
}

#[test]
fn an_old_date_of_a_cached_page_moves_no_incident() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    world.answers = Box::new(|order, _| {
        let is_down = json!({"components": [{"name": "eu-west-1", "status": "major_outage"}]});
        if is(order, "status.supabase_components") { say(&is_down) } else { miss(StatusReason::Timeout, None) }
    });
    world.ahead_ms = Some(10 * MINUTE_MS);
    world.runs(6 * MINUTE_MS);
    let told = world.store.read(|view| view.events_between(SERVICE, START - DAY_MS, START + DAY_MS)).unwrap();
    assert_eq!(told.len(), 1);
    assert!(crate::store::millis(&told[0].at).unwrap() >= START + MINUTE_MS, "it can't have begun before it was seen: {:?}", told[0].at);
}

#[test]
fn that_nobody_reads_any_more_is_noted_again_until_the_records_take_it() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    world.store.remove_connection("key").unwrap();
    world.sql("CREATE TRIGGER full BEFORE UPDATE ON coverage BEGIN SELECT RAISE(ABORT, 'full'); END;");
    world.runs(5000);
    assert_eq!(world.state(ItemId::Sb4), READ);
    world.sql("DROP TRIGGER full;");
    world.runs(15_000);
    assert_eq!(world.state(ItemId::Sb4).1, Some(StatusReason::NotConnected));
}

#[test]
fn nothing_counts_as_read_once_the_connection_is_gone() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    let items = [ItemId::Sb1, ItemId::Sb3, ItemId::Sb4, ItemId::Sb7, ItemId::Db6];
    assert_eq!(items.map(|item| world.state(item)), [READ; 5]);
    world.store.remove_connection("key").unwrap();
    world.runs(5000);
    assert_eq!(items.map(|item| world.state(item)), [(Some(Reading::Unavailable), Some(StatusReason::NotConnected)); 5]);
    assert_eq!(world.coverage(ItemId::Op4).capability, Capability::On, "what plan it is is not known either");
}

#[test]
fn what_is_read_seldom_is_read_in_time_whatever_the_clock_says_at_the_start() {
    for ahead in [0, 5 * HOUR_MS, -5 * HOUR_MS, 40 * DAY_MS, -40 * DAY_MS] {
        let mut world = World::new(|_, _| None);
        world.runs(MINUTE_MS);
        world.restart();
        world.now.wall_ms += ahead;
        world.ahead_ms = Some(ahead);
        world.runs(MINUTE_MS);
        assert_eq!((world.count("supabase.advisors"), world.count("supabase.backups")), (0, 0), "{ahead}: still good");
        world.passes(DAY_MS);
        world.restart();
        world.runs(MINUTE_MS);
        assert_eq!((world.count("supabase.advisors"), world.count("supabase.backups")), (1, 1), "{ahead}: a day later");
    }
}

#[test]
fn a_function_deployed_while_the_app_was_closed_is_looked_into_at_once() {
    let version = |number: i64| json!([{"id": "f1", "slug": "pay", "status": "ACTIVE", "version": number, "updated_at": START}]);
    let mut world = World::new(move |order, _| if is(order, "supabase.functions") { say(&version(1)) } else { None });
    world.runs(MINUTE_MS);
    world.answers = Box::new(move |order, _| if is(order, "supabase.functions") { say(&version(2)) } else { None });
    world.passes(HOUR_MS);
    world.restart();
    world.runs(MINUTE_MS);
    assert_eq!((world.count("supabase.advisors"), world.count("supabase.backups")), (1, 0));
}

#[test]
fn the_first_screen_waits_until_everything_it_needs_has_answered_or_failed() {
    let mut world = World::new(|order, _| if is(order, "supabase.health") { miss(StatusReason::Timeout, None) } else { None });
    let mut orders = world.watch.due(world.now, true);
    assert!(world.watch.is_starting(world.now));
    let last = orders.pop().unwrap();
    world.answer(orders);
    assert!(world.watch.is_starting(world.now), "one is missing");
    let late = Moment { mono_ms: world.now.mono_ms + 2 * MINUTE_MS, ..world.now };
    assert!(!world.watch.is_starting(late), "nobody waits for ever");
    world.answer(vec![last]);
    assert!(!world.watch.is_starting(world.now), "a failure is an answer too");
    world.restart();
    world.runs(5000);
    assert!(!world.watch.is_starting(world.now));
}

#[test]
fn what_was_read_becomes_the_picture_of_the_own_service() {
    let mut world = World::new(busy);
    world.ahead_ms = Some(2 * HOUR_MS);
    world.now.wall_ms += 2 * HOUR_MS;
    world.answers = Box::new(|order, now| busy(order, now - 2 * HOUR_MS));
    world.runs(20 * MINUTE_MS);
    world.store.alive(world.time()).unwrap();
    let known = Known { ahead_ms: world.now.wall_ms - world.time(), is_starting: world.watch.is_starting(world.now) };
    let picture = picture::make(&world.store, SERVICE, known, world.now.wall_ms).unwrap().home;
    assert_eq!((crate::store::millis(&picture.as_of), picture.monitor.clock_skew_sec), (Some(world.time()), Some(7200)));
    assert!(picture.nodes.iter().any(|node| node.id.0 == "data_api@r1"), "{:?}", picture.nodes);
    let ago = picture.monitor.last_checked_at.map(|at| world.time() - crate::store::millis(&at).unwrap());
    assert!(ago.is_some_and(|ago| ago <= 5 * MINUTE_MS), "as old as what is asked the least often: {ago:?}");
    assert!(picture::make(&world.store, "another", known, world.now.wall_ms).is_err());
}

#[test]
fn a_stored_problem_that_can_not_be_read_is_left_out_and_told() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    let known = Known { ahead_ms: 0, is_starting: false };
    let make = |world: &World| picture::make(&world.store, SERVICE, known, world.now.wall_ms).unwrap();
    assert!(make(&world).not_understood.is_empty());
    world.sql("UPDATE rule_state SET about_json = '{}'");
    assert!(!make(&world).not_understood.is_empty());
}

#[test]
fn the_list_of_what_is_watched_goes_by_the_clock_it_was_written_with() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    let app = tauri::test::mock_app();
    app.manage(AppState::new(world.dir.path().join("a.db")));
    app.manage(RightNow::default());
    let reading = || {
        let rows = crate::commands::coverage::coverage_list(app.state(), app.state(), SERVICE.to_owned());
        tauri::async_runtime::block_on(rows).unwrap().into_iter().find(|row| row.item_id == ItemId::Sb4).unwrap().reading
    };
    assert_eq!(reading(), Some(Reading::Unavailable), "by the clock of this PC it is long over");
    app.state::<RightNow>().set(Known { ahead_ms: crate::state::now_ms() - world.time(), is_starting: false });
    assert_eq!(reading(), Some(Reading::Ok));
}

/// One turn of the loop, and the one after it, which finds the picture finished
fn makes(picture: &mut Picture, app: &tauri::AppHandle<tauri::test::MockRuntime>, world: &World) {
    tauri::async_runtime::block_on(async {
        picture.keep_up(app, &world.store, world.now).await;
        picture.settle().await;
    });
}

#[test]
fn the_own_picture_waits_behind_a_demo_and_is_there_again_right_after_it() {
    let app = tauri::test::mock_app();
    app.manage(crate::home::Feed::default());
    app.manage(crate::demo::Demo::default());
    app.manage(crate::window::Visits::default());
    app.manage(RightNow::default());
    let app = app.handle();
    let is_shown = || app.state::<crate::home::Feed>().subscribe(SERVICE, tauri::ipc::Channel::new(|_| Ok(()))).is_ok();
    let mut world = World::new(busy);
    world.runs(MINUTE_MS);
    world.store.alive(world.time()).unwrap();
    let mut picture = Picture::default();
    makes(&mut picture, app, &world);
    assert!(is_shown());
    let demo = crate::demo::list().unwrap().remove(0).id;
    crate::demo::start(app, &demo, false).unwrap();
    picture.changed();
    makes(&mut picture, app, &world);
    assert!(!is_shown(), "the window belongs to the demo");
    crate::demo::stop(app);
    makes(&mut picture, app, &world);
    assert!(is_shown(), "nothing new came in, and nobody has to wait for the next minute");
    crate::demo::start(app, &demo, false).unwrap();
    crate::demo::stop(app);
    makes(&mut picture, app, &world);
    assert!(is_shown(), "also if the demo was over before anybody looked");
}

#[test]
fn what_was_to_wait_longer_than_it_ever_does_is_asked_at_once() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    world.sql("UPDATE collector_state SET next_ms = next_ms + 9000000000;");
    world.restart();
    world.runs(MINUTE_MS);
    assert_eq!(world.count("supabase.advisors"), 1);
}

#[test]
fn a_failed_deployment_is_kept_from_a_list_that_does_not_count_as_read() {
    let mut world = World::of(Provider::Vercel, |order, _| {
        let row = |id: &str, target: &str| json!({"uid": id, "createdAt": START - MINUTE_MS, "readyState": "ERROR", "target": target});
        if is(order, "vercel.deployments") { say(&json!({"deployments": [row("dpl_8", "elsewhere"), row("dpl_9", "production")]})) } else { None }
    });
    world.runs(15 * MINUTE_MS);
    let all = world.store.read(|view| view.events_between(SERVICE, START - DAY_MS, world.time())).unwrap();
    assert_eq!(all.iter().filter(|one| one.kind == crate::contracts::ingest::EventKind::DeploymentFailed).count(), 1);
    assert_eq!(world.state(ItemId::Op1), (Some(Reading::Unavailable), Some(StatusReason::FormatChanged)));
}

#[test]
fn a_status_page_is_read_also_while_the_provider_itself_is_down() {
    let mut world = World::new(|_, _| None);
    world.runs(MINUTE_MS);
    world.answers = Box::new(|order, _| if order.question.collector.id.starts_with("status.") { None } else { miss(StatusReason::ProviderError, Some(503)) });
    world.restart();
    world.passes(HOUR_MS);
    world.runs(2 * MINUTE_MS);
    assert_eq!(world.state(ItemId::Sb7), READ);
}

#[test]
fn an_empty_answer_about_a_day_the_log_no_longer_keeps_is_no_silence() {
    let mut world = World::new(busy);
    world.runs(30 * MINUTE_MS);
    let day_later = 25 * HOUR_MS;
    world.passes(day_later);
    world.restart();
    // The clock of the PC stood still, and the log only knows the last day.
    world.now.wall_ms -= day_later;
    world.ahead_ms = Some(-day_later);
    world.answers = Box::new(move |order, now| {
        let is_kept = order.question.span.is_none_or(|span| span.start_ms > now + day_later - 24 * HOUR_MS);
        if is_kept { busy(order, now + day_later) } else { None }
    });
    world.runs(MINUTE_MS);
    let query = MetricQuery { metric: "http.requests".to_owned(), target: "data_api@r1".to_owned(), dims: Labels::new() };
    let read = world.store.read(|view| view.known_sum(SERVICE, &query, START, START + 25 * MINUTE_MS)).unwrap();
    assert!((read.sum - 25.0).abs() < 0.1, "{read:?}");
}

#[test]
fn a_site_is_without_functions_only_as_long_as_its_project_can_be_read() {
    let mut world = World::of(Provider::Vercel, |_, now| if now >= START + 5 * MINUTE_MS { miss(StatusReason::MissingPermission, Some(403)) } else { None });
    world.runs(5 * MINUTE_MS);
    assert_eq!(world.coverage(ItemId::Ap4).capability, Capability::NotApplicable);
    world.runs(5 * MINUTE_MS);
    assert_eq!((world.coverage(ItemId::Ap4).capability, world.state(ItemId::Ap4).1), (Capability::Unsupported, Some(StatusReason::NotBuilt)));
}

#[test]
fn a_project_whose_live_deployment_went_missing_is_not_called_read() {
    let mut world = World::of(Provider::Vercel, |order, now| {
        let is_cut = is(order, "vercel.project") && (START + 5 * MINUTE_MS..START + 15 * MINUTE_MS).contains(&now);
        if is_cut { say(&json!({"id": "prj_made_up", "name": "Shop"})) } else { None }
    });
    let lives = |world: &World| {
        let all = world.store.read(|view| view.events_between(SERVICE, START - 30 * DAY_MS, world.time())).unwrap();
        all.iter().filter(|one| one.kind == crate::contracts::ingest::EventKind::DeploymentLive).count()
    };
    world.runs(5 * MINUTE_MS);
    let before = lives(&world);
    world.runs(5 * MINUTE_MS);
    assert_eq!(world.state(ItemId::Op1), (Some(Reading::Unavailable), Some(StatusReason::FormatChanged)));
    assert_eq!(world.coverage(ItemId::Ap4).capability, Capability::Unsupported);
    world.runs(10 * MINUTE_MS);
    assert_eq!((world.state(ItemId::Op1), lives(&world)), (READ, before), "the same one is not told as new");
}

#[test]
fn of_a_project_that_was_never_live_nobody_knows_whether_it_has_functions() {
    let mut world =
        World::of(
            Provider::Vercel,
            |order, _| {
                if is(order, "vercel.project") { say(&json!({"id": "prj_made_up", "name": "Shop", "targets": {}})) } else { None }
            },
        );
    world.runs(5 * MINUTE_MS);
    assert_eq!((world.state(ItemId::Op1), world.state(ItemId::Ap4)), (READ, (None, Some(StatusReason::NotBuilt))));
}

#[test]
fn a_failed_deployment_is_one_event_also_with_a_clock_that_is_behind() {
    let mut world = World::of(Provider::Vercel, |order, now| {
        let failed = json!({"uid": "dpl_9", "createdAt": START + 9 * MINUTE_MS, "readyState": "ERROR", "target": "production"});
        let is_there = is(order, "vercel.deployments") && now >= START;
        if is_there { say(&json!({ "deployments": [failed] })) } else { None }
    });
    world.ahead_ms = Some(-10 * MINUTE_MS);
    world.runs(15 * MINUTE_MS);
    let all = world.store.read(|view| view.events_between(SERVICE, START - DAY_MS, world.time())).unwrap();
    assert_eq!(all.iter().filter(|one| one.kind == crate::contracts::ingest::EventKind::DeploymentFailed).count(), 1);
}

#[test]
fn a_look_that_had_to_be_repeated_is_no_visitor_either() {
    let mut world = World::new(|order, _| {
        if is(order, "supabase.logs.edge") {
            return miss(StatusReason::Timeout, None);
        }
        let time = crate::store::iso(START).unwrap().0;
        let row = json!({"timestamp": time, "total_rest_requests": 3, "total_auth_requests": 3, "total_storage_requests": 1, "total_realtime_requests": 0});
        if is(order, "supabase.usage_recent") { say(&json!({"result": [row]})) } else { None }
    });
    world.tries = 3;
    world.runs(4 * MINUTE_MS);
    assert_eq!(world.sum("http.requests", "auth@r1", 30 * MINUTE_MS), Some(0.0), "all three came from the app");
}

#[test]
fn a_token_that_is_about_to_run_out_is_said_for_both_providers() {
    for (provider, group) in [(Provider::Supabase, "supabase@r1"), (Provider::Vercel, "vercel@r1")] {
        let mut world = World::of(provider, |_, _| None);
        world.passes(28 * 24 * HOUR_MS);
        world.runs(10 * MINUTE_MS);
        let expiring: Vec<_> =
            picture_of(&world).findings.into_iter().filter(|one| one.rule_id == "a-6.token-expiring").map(|one| one.targets[0].0.clone()).collect();
        assert_eq!(expiring, [group]);
    }
}

#[test]
fn a_permission_that_was_lost_is_a_problem_and_one_that_was_never_there_is_not() {
    let lost = |world: &World| picture_of(world).findings.into_iter().filter(|one| one.rule_id == "a-6.permission-lost").count();
    let no = |order: &Order, _: i64| if is(order, "supabase.logs.edge") { miss(StatusReason::MissingPermission, Some(403)) } else { None };
    let mut world = World::new(no);
    world.runs(5 * MINUTE_MS);
    assert_eq!((world.coverage(ItemId::Sb4).capability, lost(&world)), (Capability::NeedsSetup, 0));

    let mut world = World::new(|_, _| None);
    world.runs(5 * MINUTE_MS);
    world.answers = Box::new(no);
    world.runs(5 * MINUTE_MS);
    assert_eq!((world.state(ItemId::Sb4), lost(&world)), ((Some(Reading::Unavailable), Some(StatusReason::MissingPermission)), 1));
}

#[test]
fn a_past_the_log_dropped_while_the_question_waited_is_no_silence() {
    let mut world = World::new(|_, _| None);
    // The plain counts know the last hour, so it is about an older part.
    let is_past = |order: &Order| is(order, "supabase.logs.edge") && order.is_past && order.question.span.is_some_and(|span| span.end_ms <= START - HOUR_MS);
    let mut waiting = None;
    while waiting.is_none() {
        let (past, other): (Vec<_>, Vec<_>) = world.watch.due(world.now, true).into_iter().partition(is_past);
        world.answer(other);
        world.passes(5000);
        waiting = past.into_iter().next();
    }
    world.passes(24 * HOUR_MS);
    let order = waiting.unwrap();
    let span = order.question.span.unwrap();
    world.answer(vec![order]);
    let query = MetricQuery { metric: "http.requests".to_owned(), target: "data_api@r1".to_owned(), dims: Labels::new() };
    assert_eq!(world.store.read(|view| view.known_sum(SERVICE, &query, span.start_ms, span.end_ms)).unwrap().known_ms, 0);
}

/// What the timeline says about reading again
fn said_again(world: &World) -> Vec<String> {
    let keys = picture_of(world).timeline.into_iter().map(|one| one.message.key);
    keys.filter(|key| key.starts_with("rule.a-6") && key.ends_with(".resolved")).collect()
}

#[test]
fn a_new_token_that_still_lacks_it_reads_nothing_again() {
    let no =
        |order: &Order, _: i64| if order.question.collector.id.starts_with("supabase.logs.") { miss(StatusReason::MissingPermission, Some(403)) } else { None };
    // A lost permission, a refused key and a provider that is down: each time the new token lacks the logs.
    for (reason, status, rule) in [
        (StatusReason::MissingPermission, 403, "a-6.permission-lost"),
        (StatusReason::TokenInvalid, 401, "a-6.reconnect"),
        (StatusReason::ProviderError, 503, "a-6.no-data"),
    ] {
        let mut world = World::new(|_, _| None);
        world.runs(5 * MINUTE_MS);
        world.answers = Box::new(move |order, now| if reason == StatusReason::MissingPermission { no(order, now) } else { miss(reason, Some(status)) });
        judged(&mut world, 45);
        assert!(picture_of(&world).findings.iter().any(|one| one.rule_id == rule), "{rule}");
        world.store.change_secret("key", "secret-2", (None, ExpirySource::Unknown), &[], world.now.wall_ms).unwrap();
        world.answers = Box::new(no);
        judged(&mut world, 30);
        assert_eq!((said_again(&world), world.state(ItemId::Sb4).1), (vec![], Some(StatusReason::MissingPermission)), "{rule}");
        world.answers = Box::new(|_, _| None);
        judged(&mut world, 30);
        assert!(!said_again(&world).is_empty() && world.state(ItemId::Sb4) == READ, "once it was read it is said: {rule}");
    }
}

#[test]
fn a_lost_permission_is_told_as_back_only_once_it_was_read_again() {
    let no = |order: &Order, _: i64| if is(order, "supabase.logs.edge") { miss(StatusReason::MissingPermission, Some(403)) } else { None };
    let mut world = World::new(|_, _| None);
    world.runs(5 * MINUTE_MS);
    world.answers = Box::new(no);
    judged(&mut world, 2);
    let is_warned = |world: &World| {
        let mut open = picture_of(world).findings.into_iter().filter(|one| one.rule_id == "a-6.permission-lost" && one.status == FindingStatus::Open);
        open.next().is_some() && said_again(world).is_empty()
    };
    assert!(is_warned(&world));

    world.store.change_secret("key", "secret-2", (None, ExpirySource::Unknown), &[], world.now.wall_ms).unwrap();
    let note = |world: &World, missing: &[&str], given: &[&str], is_new_key| {
        let names = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect();
        let found = Permissions { missing: names(missing), given: names(given), is_new_key };
        note_permissions(&world.store, SERVICE, Provider::Supabase, &found, world.now.wall_ms).unwrap();
        assert!(is_warned(world), "missing {missing:?}, given {given:?}, new {is_new_key}");
    };
    note(&world, &["Logs"], &[], true);
    judged(&mut world, 12);
    assert!(is_warned(&world), "a new token without the permission");
    for _ in 0..2 {
        note(&world, &["Logs"], &[], false);
        judged(&mut world, 2);
        assert!(is_warned(&world), "\"Look again\" with the same token");
    }

    note(&world, &[], &["Logs"], false);
    world.answers = Box::new(|_, _| None);
    world.watch.try_what_is_missing(world.now);
    judged(&mut world, 1);
    assert_eq!((said_again(&world), world.state(ItemId::Sb4)), (vec!["rule.a-6.permission-lost.resolved".to_owned()], READ));
}

/// The app runs for so many minutes. In the first one it looks at the rules after every answer, for that is when a token was swapped.
fn judged(world: &mut World, minutes: usize) {
    for step in std::iter::repeat_n(5000, 12).chain(std::iter::repeat_n(MINUTE_MS, minutes)) {
        world.runs(step);
        picture_of(world);
    }
}

#[test]
fn a_permission_that_was_given_is_tried_at_once() {
    let no = |order: &Order, _: i64| if is(order, "supabase.advisors") { miss(StatusReason::MissingPermission, Some(403)) } else { None };
    let mut world = World::new(no);
    world.runs(MINUTE_MS);
    world.answers = Box::new(|_, _| None);
    world.runs(MINUTE_MS);
    assert_eq!(world.coverage(ItemId::Sb3).capability, Capability::NeedsSetup);
    world.watch.try_what_is_missing(world.now);
    world.runs(5000);
    assert_eq!(world.state(ItemId::Sb3), READ);

    // The no to an older question comes back only after the permission was given.
    let mut world = World::new(no);
    world.runs(MINUTE_MS);
    world.passes(10 * MINUTE_MS);
    let (late, others): (Vec<_>, Vec<_>) = world.watch.due(world.now, true).into_iter().partition(|order| is(order, "supabase.advisors"));
    assert_eq!(late.len(), 1);
    world.answer(others);
    world.watch.try_what_is_missing(world.now);
    world.answer(late);
    assert_eq!(world.state(ItemId::Sb3).1, Some(StatusReason::MissingPermission));
    world.answers = Box::new(|_, _| None);
    world.runs(10_000);
    assert_eq!(world.state(ItemId::Sb3), READ);
}

#[test]
fn a_part_that_no_token_ever_read_ends_no_problem_either() {
    let no = |ids: &'static [&'static str]| {
        move |order: &Order, _: i64| if ids.iter().any(|id| is(order, id)) { miss(StatusReason::MissingPermission, Some(403)) } else { None }
    };
    let mut world = World::new(no(&["supabase.disk"]));
    world.runs(5 * MINUTE_MS);
    let both = &["supabase.disk", "supabase.readonly"];
    world.answers = Box::new(no(both));
    judged(&mut world, 45);
    assert!(picture_of(&world).findings.iter().any(|one| one.rule_id == "a-6.permission-lost"));
    world.store.change_secret("key", "secret-2", (None, ExpirySource::Unknown), &[], world.now.wall_ms).unwrap();
    // What was read before answers first, and the other one only later.
    let orders = world.watch.due(world.now, true);
    world.answer(orders);
    world.passes(5000);
    let (slow, fast): (Vec<_>, Vec<_>) = world.watch.due(world.now, true).into_iter().partition(|order| is(order, "supabase.disk"));
    assert!(!slow.is_empty() && fast.iter().any(|order| is(order, "supabase.readonly")));
    world.answer(fast);
    assert_eq!((said_again(&world), world.state(ItemId::Db6).1), (vec![], Some(StatusReason::MissingPermission)));
    world.answer(slow);
    judged(&mut world, 5);
    assert_eq!(said_again(&world), Vec::<String>::new());
}
