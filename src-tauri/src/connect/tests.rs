//! Against a provider on this PC, a vault in memory and keys that belong to nobody

use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use secrecy::SecretString;
use tauri::async_runtime::block_on;

use super::calls::collectors;
use super::check::PROBES;
use super::*;
use crate::budget::testing::START_MS;
use crate::contracts::SchemaVersion;
use crate::contracts::common::{Capability, IsoTime, ItemId, Reading, StatusReason, Verdict};
use crate::contracts::ingest::{CoverageTag, CoverageUpdate, IngestBatch, IngestItem, IngestSource, SourceKind};
use crate::contracts::ipc::{Connection, ConnectionCheck, ConnectionStatus, ErrorCode, ExpirySource, ServiceSummary};
use crate::net::fake::{Reply, Seen, Server, mute, reply};
use crate::secrets::Secret;
use crate::secrets::tests::{FakeShelf, Slow, jwt, made_up_token};
use crate::store::{Incoming, iso};
use crate::testing::{TempDir, logged};

const NOW: i64 = START_MS;
const MINUTE: i64 = 60_000;
const SHOP: &str = "abcdefghijklmnopqrst";
const BLOG: &str = "bcdefghijklmnopqrstu";

fn vercel_key() -> String {
    format!("vcp_{}", "0a1b2c3d4e".repeat(4))
}

/// What the provider answers to a path, or nothing special
type Special = Box<dyn Fn(&str) -> Option<(u16, String)> + Send>;

struct Setup {
    connections: Connections,
    store: Arc<Store>,
    shelf: FakeShelf,
    server: Server,
    special: Arc<Mutex<Special>>,
    _dir: TempDir,
}

fn supabase_project(id: &str, name: &str, status: &str) -> String {
    format!(r#"{{"ref":"{id}","name":"{name}","region":"eu-west-1","organization_slug":"my-org","status":"{status}"}}"#)
}

fn vercel_page(names: &[&str], next: &str) -> String {
    let rows: Vec<String> = names.iter().map(|name| format!(r#"{{"id":"prj_{name}","name":"{name}","env":[{{"value":"hidden"}}]}}"#)).collect();
    format!(r#"{{"projects":[{}],"pagination":{{"count":1,"next":{next}}}}}"#, rows.join(","))
}

fn usual(target: &str) -> (u16, String) {
    match target {
        // What nobody can see doesn't reach the window.
        "/v1/projects" => (200, format!("[{},{}]", supabase_project(SHOP, "My\u{202e} Shop", "ACTIVE_HEALTHY"), supabase_project(BLOG, "blog", "INACTIVE"))),
        "/v10/projects?limit=20" => (200, vercel_page(&["my-shop-web"], "null")),
        "/v5/user/tokens/current" => (404, r#"{"error":{"code":"not_found"}}"#.to_owned()),
        _ => (200, "{}".to_owned()),
    }
}

fn answer(special: &Mutex<Special>, seen: &Seen) -> Reply {
    let (status, body) = special.lock().unwrap()(&seen.target).unwrap_or_else(|| usual(&seen.target));
    reply(status, &[], body.as_bytes())
}

/// The clients for these two addresses. The clock is the real one: some of the time limits here are real too.
fn way_to(provider: &str, pages: &str) -> WayOut {
    let gate = Arc::new(Gate::new(Limits::new(Table::built_in().unwrap()), Arc::new(SystemClock::new()), Box::new(|_| {})));
    WayOut { net: Arc::new(Net::on_this_pc(Arc::clone(&gate), provider, pages)), gate }
}

impl Setup {
    fn new() -> Self {
        let special: Arc<Mutex<Special>> = Arc::new(Mutex::new(Box::new(|_| None)));
        let asked = Arc::clone(&special);
        let server = Server::start(move |_, seen| answer(&asked, seen));
        let dir = TempDir::new();
        let store = Arc::new(Store::open(&dir.path().join("a.db")).unwrap());
        let shelf = FakeShelf::default();
        let connections = Connections::new("io.example.app");
        *connections.way_out.lock().unwrap() = Some(way_to(&server.url, &Server::answering(200, "{}").url));
        *connections.vault.lock().unwrap() = Some(Arc::new(shelf.vault()));
        Self { connections, store, shelf, server, special, _dir: dir }
    }

    fn answers(&self, special: impl Fn(&str) -> Option<(u16, String)> + Send + 'static) {
        *self.special.lock().unwrap() = Box::new(special);
    }

    fn check(&self, provider: Provider, key: &str) -> Result<ConnectionCheck, AppError> {
        block_on(self.connections.check(&self.store, provider, SecretString::from(key), NOW))
    }

    fn checked(&self, provider: Provider) -> String {
        let key = if provider == Provider::Supabase { made_up_token() } else { vercel_key() };
        self.check(provider, &key).unwrap().check_id.unwrap()
    }

    fn save(&self, check_id: &str) -> Result<Connection, AppError> {
        block_on(self.connections.save(&self.store, check_id, None, NOW))
    }

    fn connected(&self, provider: Provider) -> Connection {
        self.save(&self.checked(provider)).unwrap()
    }

    fn replace(&self, id: &str, check_id: &str) -> Result<Connection, AppError> {
        block_on(self.connections.replace(&self.store, id, check_id, None, NOW))
    }

    /// Both providers, and the service made of what the app suggests
    fn service(&self) -> ServiceSummary {
        self.connected(Provider::Supabase);
        self.connected(Provider::Vercel);
        let found = block_on(self.connections.candidates(&self.store, NOW)).unwrap().suggestion.unwrap();
        self.create(found.vercel.as_deref(), found.supabase.as_deref()).unwrap()
    }

    fn create(&self, vercel: Option<&str>, supabase: Option<&str>) -> Result<ServiceSummary, AppError> {
        block_on(self.connections.create(&self.store, "Shop", vercel, supabase, NOW))
    }

    fn status(&self, provider: Provider) -> ConnectionStatus {
        connections(&self.store, NOW).unwrap().into_iter().find(|one| one.provider == provider).unwrap().status
    }

    /// Both keys are saved, and what their projects were called is forgotten.
    fn both_after_a_restart(&self) {
        self.connected(Provider::Supabase);
        self.connected(Provider::Vercel);
        self.connections.lists.lock().unwrap().clear();
    }

    fn vault_values(&self) -> Vec<String> {
        self.shelf.entries().into_values().collect()
    }

    fn items(&self, service: &ServiceSummary, item: ItemId) -> crate::contracts::screen::CoverageRow {
        coverage_rows(&self.store, &service.id, NOW).unwrap().into_iter().find(|row| row.item_id == item).unwrap()
    }
}

fn key_of(error: &AppError) -> (ErrorCode, &str) {
    (error.code, error.message.key.as_str())
}

fn forbidden() -> Option<(u16, String)> {
    Some((403, r#"{"message":"Forbidden"}"#.to_owned()))
}

// ── Checking ────────────────────────────────────────────────

#[test]
fn keys_that_open_everything_are_refused_before_anything_is_sent() {
    let setup = Setup::new();
    let service_role = jwt(r#"{"role":"service_role"}"#);
    for (key, words) in [
        (service_role.as_str(), "error.key_service_role"),
        ("sb_secret_made_up", "error.key_secret"),
        ("  ", "error.key_empty"),
        ("two words", "error.key_not_a_key"),
        (&"a".repeat(2000), "error.key_too_long"),
    ] {
        let error = setup.check(Provider::Supabase, key).unwrap_err();
        assert_eq!(key_of(&error), (ErrorCode::InvalidInput, words));
        assert!(key.trim().is_empty() || !serde_json::to_string(&error).unwrap().contains(key.trim()));
    }
    let in_a_file = format!("VERCEL_TOKEN=\"{}\"", vercel_key());
    for (provider, key) in [(Provider::Vercel, made_up_token()), (Provider::Supabase, vercel_key()), (Provider::Supabase, in_a_file)] {
        assert_eq!(setup.check(provider, &key).unwrap_err().code, ErrorCode::WrongProvider, "the other provider never sees it");
    }
    assert_eq!(setup.server.count(), 0);
}

#[test]
fn a_password_or_the_key_of_something_else_never_leaves_the_pc() {
    let setup = Setup::new();
    let long = "0a1b2c3d4e".repeat(4);
    let anon = jwt(r#"{"role":"anon"}"#);
    let others = [
        "MyDogRex2019!".to_owned(),
        "postgresql://postgres:MyDogRex2019@db.example.com:5432/postgres".to_owned(),
        format!("ghp_{long}"),
        format!("sb_publishable_{long}"),
        anon,
        format!("KEY={long}"),
        "0a1b2c3d-4e5f-4a1b-8c2d-3e4f5a6b7c8d".to_owned(),
    ];
    for (provider, own, words) in [
        (Provider::Supabase, ["sbp_MyDogRex".to_owned(), "a1".repeat(12), format!("TOKEN={}", made_up_token())], "error.key_not_supabase"),
        (Provider::Vercel, [format!("vck_{long}"), format!("vcr_{long}"), "a".repeat(23)], "error.key_not_vercel"),
    ] {
        for key in others.iter().chain(&own) {
            let error = setup.check(provider, key).unwrap_err();
            assert_eq!(key_of(&error), (ErrorCode::InvalidInput, words), "{provider:?} {key}");
        }
    }
    assert_eq!(setup.server.count(), 0);
    assert!(setup.check(Provider::Vercel, &"a1B2".repeat(6)).unwrap().ok, "an older token of Vercel has no beginning");
}

#[test]
fn a_good_key_shows_its_projects_and_never_their_real_ids() {
    let setup = Setup::new();
    let check = setup.check(Provider::Supabase, &made_up_token()).unwrap();
    assert!(check.ok && check.all_projects && check.check_id.is_some());
    assert_eq!((check.missing_permissions.len(), check.unchecked_permissions.len()), (0, 0));
    let shown: Vec<_> = check.projects.iter().map(|one| (one.name.as_str(), one.paused)).collect();
    assert_eq!(shown, [("My Shop", false), ("blog", true)]);
    let text = serde_json::to_string(&check).unwrap();
    assert!(!text.contains(SHOP) && !text.contains(&made_up_token()));

    let asked: Vec<String> = setup.server.seen().into_iter().map(|seen| seen.target).collect();
    assert_eq!(asked.len(), PROBES.len() + 1, "one question for each permission: {asked:?}");
    assert!(asked.iter().all(|target| !target.contains(BLOG)), "a project that sleeps is not the one to try with");
    assert!(setup.server.seen().iter().all(|seen| seen.method == "GET"));
}

#[test]
fn the_probes_cover_every_permission_the_collectors_need() {
    let sorted = |ids: Option<&[&str]>| {
        let used = collectors().iter().filter(|one| ids.is_none_or(|ids| ids.contains(&one.id.as_str())));
        let mut names: Vec<&str> = used.flat_map(|one| &one.permissions).map(String::as_str).collect();
        names.sort_unstable();
        names.dedup();
        names
    };
    let probed: Vec<&str> = PROBES.into_iter().chain(["supabase.projects"]).collect();
    assert_eq!(sorted(Some(&probed)), sorted(None));
    assert_eq!(sorted(None).len(), 11);
}

#[test]
fn missing_and_could_not_be_checked_are_two_different_things() {
    let setup = Setup::new();
    setup.answers(|target| match target {
        "/v1/organizations/my-org" => forbidden(),
        target if target.ends_with("/database/backups") => Some((404, "{}".to_owned())),
        target if target.ends_with("/readonly") => Some((403, "<html>a firewall</html>".to_owned())),
        target if target.ends_with("/functions") => Some((400, "{}".to_owned())),
        _ => None,
    });
    let check = setup.check(Provider::Supabase, &made_up_token()).unwrap();
    assert!(check.ok, "going on is allowed");
    assert_eq!(check.missing_permissions, ["Organizations", "Organization settings"]);
    assert_eq!(check.unchecked_permissions, ["Read-only mode", "Edge Functions", "Backups"]);
}

#[test]
fn without_a_project_no_permission_can_be_checked() {
    let setup = Setup::new();
    setup.answers(|target| (target == "/v1/projects").then(|| (200, "[]".to_owned())));
    let check = setup.check(Provider::Supabase, &made_up_token()).unwrap();
    assert!(check.ok && check.projects.is_empty() && check.all_projects && check.missing_permissions.is_empty());
    assert_eq!(check.unchecked_permissions.len(), 10);
}

#[test]
fn a_question_that_hangs_does_not_hold_up_the_answer() {
    let setup = Setup::new();
    let slow = Server::start(|_, seen| match seen.target.as_str() {
        target if target.ends_with("/config/disk/util") => Reply::Stalls(Vec::new()),
        target => reply(200, &[], usual(target).1.as_bytes()),
    });
    *setup.connections.way_out.lock().unwrap() = Some(way_to(&slow.url, &slow.url));
    let connections = Connections { times: Times { permissions: Duration::from_secs(1), ..TIMES }, ..setup.connections };
    let started = Instant::now();
    let check = block_on(connections.check(&setup.store, Provider::Supabase, made_up_token().into(), NOW)).unwrap();
    assert_eq!((check.unchecked_permissions, check.missing_permissions.len()), (vec!["Disk config".to_owned()], 0));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_key_the_provider_does_not_take_is_an_answer_and_is_not_kept() {
    let setup = Setup::new();
    for (provider, target, status, body, reason, missing) in [
        (Provider::Supabase, "/v1/projects", 401, "{}", StatusReason::TokenInvalid, vec![]),
        (Provider::Supabase, "/v1/projects", 403, r#"{"message":"Forbidden"}"#, StatusReason::MissingPermission, vec!["Projects"]),
        (Provider::Vercel, "/v10/projects?limit=20", 403, r#"{"error":{"invalidToken":true}}"#, StatusReason::TokenInvalid, vec![]),
    ] {
        setup.answers(move |asked| (asked == target).then(|| (status, body.to_owned())));
        let key = if provider == Provider::Supabase { made_up_token() } else { vercel_key() };
        let check = setup.check(provider, &key).unwrap();
        assert_eq!((check.ok, check.check_id, check.reason), (false, None, Some(reason)));
        assert_eq!(check.missing_permissions, missing);
    }
    assert!(setup.connections.checked.lock().unwrap().is_empty());
}

#[test]
fn no_internet_no_answer_and_nobody_knows_are_told_apart_and_blame_no_key() {
    let setup = Setup::new();
    setup.answers(|_| Some((400, "{}".to_owned())));
    let error = setup.check(Provider::Supabase, &made_up_token()).unwrap_err();
    assert_eq!((key_of(&error), error.reason), ((ErrorCode::ReadFailed, "connect.no_answer"), Some(StatusReason::ProviderError)));
    setup.answers(|_| Some((200, "this is no list".to_owned())));
    let error = setup.check(Provider::Vercel, &vercel_key()).unwrap_err();
    assert_eq!((error.code, error.reason), (ErrorCode::ReadFailed, Some(StatusReason::FormatChanged)));
    setup.answers(|_| Some((429, "{}".to_owned())));
    assert_eq!(setup.check(Provider::Supabase, &made_up_token()).unwrap_err().code, ErrorCode::RateLimited);

    use crate::net::{Failed, Failure, Online};
    let failed =
        |online| Failure::Failed(Failed { reason: StatusReason::Timeout, online, status: None, missing_permissions: Vec::new(), tries: 1, ahead_ms: None });
    assert_eq!(calls::not_read(failed(Online::No)).code, ErrorCode::NetworkDown);
    let unknown = calls::not_read(failed(Online::Unknown));
    assert_eq!((unknown.code, unknown.reason), (ErrorCode::ReadFailed, None), "nobody is blamed");
    assert_eq!(calls::not_read(failed(Online::Yes)).reason, Some(StatusReason::Timeout));
}

#[test]
fn a_provider_that_hangs_up_ends_within_the_time_limit() {
    let setup = Setup::new();
    let silent = mute();
    *setup.connections.way_out.lock().unwrap() = Some(way_to(&silent.url, &silent.url));
    let connections = Connections { times: Times { list: Duration::from_millis(500), ..TIMES }, ..setup.connections };
    let check = || block_on(connections.check(&setup.store, Provider::Supabase, made_up_token().into(), NOW)).unwrap_err();
    let error = check();
    assert_eq!((key_of(&error), error.reason), ((ErrorCode::NetworkDown, "error.network_down"), Some(StatusReason::Timeout)), "nobody at all answers");
    *connections.way_out.lock().unwrap() = Some(way_to(&silent.url, &Server::answering(200, "{}").url));
    let error = check();
    assert_eq!((key_of(&error), error.reason), ((ErrorCode::ReadFailed, "connect.no_answer"), Some(StatusReason::Timeout)), "only the provider is silent");
}

/// A Wi-Fi without internet behind it: the packets are lost, and nobody says so.
#[test]
fn a_line_that_swallows_everything_is_no_internet() {
    let setup = Setup::new();
    let silent = Server::start(|_, _| Reply::Stalls(Vec::new()));
    *setup.connections.way_out.lock().unwrap() = Some(way_to(&silent.url, &silent.url));
    let connections = Connections { times: Times { list: Duration::from_secs(1), ..TIMES }, ..setup.connections };
    let error = block_on(connections.check(&setup.store, Provider::Supabase, made_up_token().into(), NOW)).unwrap_err();
    assert_eq!(key_of(&error), (ErrorCode::NetworkDown, "error.network_down"));
}

#[test]
fn a_long_list_is_read_to_its_end_or_says_that_it_is_not() {
    let next = |from: &str| format!("/v10/projects?from={from}&limit=100");
    let names = |check: ConnectionCheck| (check.projects.into_iter().map(|one| one.name).collect::<Vec<_>>(), check.all_projects);
    let read = |second: Option<(u16, String)>, first_next: &'static str| {
        let setup = Setup::new();
        let wanted = next("ABC2");
        setup.answers(move |target| match target {
            "/v10/projects?limit=20" => Some((200, vercel_page(&["a", "b"], first_next))),
            target if target == wanted => second.clone(),
            _ => None,
        });
        names(setup.check(Provider::Vercel, &vercel_key()).unwrap())
    };
    let all = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
    assert_eq!(read(Some((200, vercel_page(&["b", "c"], "null"))), r#""ABC2""#), (all(&["a", "b", "c"]), true));
    assert_eq!(read(Some((200, vercel_page(&["a", "b"], r#""ABC2""#))), r#""ABC2""#), (all(&["a", "b"]), false), "the same page again");
    assert_eq!(read(Some((400, "{}".to_owned())), r#""ABC2""#), (all(&["a", "b"]), false));
    assert_eq!(read(None, r#""not a/shape we send""#), (all(&["a", "b"]), false));
    assert_eq!(read(None, "false"), (all(&["a", "b"]), false), "nobody said whether there is more");
}

#[test]
fn a_row_that_makes_no_sense_is_missed_and_a_deleted_project_is_not() {
    let setup = Setup::new();
    let list = |other: &str| format!("[{},{other}]", supabase_project(SHOP, "Shop", "ACTIVE_HEALTHY"));
    for (other, is_whole) in [(r#"{"name":"no ref"}"#.to_owned(), false), (supabase_project(BLOG, "gone", "REMOVED"), true)] {
        let body = list(&other);
        setup.answers(move |target| (target == "/v1/projects").then(|| (200, body.clone())));
        let check = setup.check(Provider::Supabase, &made_up_token()).unwrap();
        assert_eq!((check.projects.len(), check.all_projects), (1, is_whole), "{other}");
    }
}

#[test]
fn says_which_keys_can_change_things() {
    let setup = Setup::new();
    let writes = |provider, key: &str| setup.check(provider, key).unwrap().can_write;
    assert!(writes(Provider::Vercel, &vercel_key()));
    assert!(writes(Provider::Supabase, &made_up_token()), "an old key without a scope may do everything");
    assert!(!writes(Provider::Supabase, "sbp_fc_made_up_for_tests"));
    let by_chance = format!("sbp_fc{}", "0a".repeat(19));
    assert!(writes(Provider::Supabase, &by_chance), "an old key can begin like a scoped one");
}

// ── Keeping ─────────────────────────────────────────────────

#[test]
fn a_saved_key_is_in_the_vault_and_only_its_name_in_the_file() {
    let setup = Setup::new();
    let lines = logged(|| {
        let saved = setup.connected(Provider::Supabase);
        assert_eq!((saved.status, saved.project_count, saved.expiry_source), (ConnectionStatus::Ok, 0, ExpirySource::Unknown));
    });
    assert_eq!(setup.vault_values(), [made_up_token()]);
    let row = setup.store.connections().unwrap().remove(0);
    assert!(setup.shelf.entries().contains_key(&row.secret_ref));
    assert!(lines.iter().all(|line| !line.contains(&made_up_token())), "{lines:?}");
    for entry in std::fs::read_dir(setup._dir.path()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        assert!(!bytes.windows(made_up_token().len()).any(|part| part == made_up_token().as_bytes()));
    }
}

#[test]
fn a_check_can_be_saved_once_and_for_ten_minutes() {
    let setup = Setup::new();
    let check_id = setup.checked(Provider::Supabase);
    setup.save(&check_id).unwrap();
    assert_eq!(key_of(&setup.save(&check_id).unwrap_err()).1, "connect.saved_already");
    assert_eq!(setup.save("nobody").unwrap_err().code, ErrorCode::NotFound);

    let late = setup.checked(Provider::Vercel);
    setup.connections.tick(NOW + 9 * MINUTE);
    assert_eq!(setup.connections.checked.lock().unwrap().len(), 1);
    // They begin when the answer is there, a moment after the question.
    setup.connections.tick(NOW + 11 * MINUTE);
    assert!(setup.connections.checked.lock().unwrap().is_empty(), "nobody has to ask for it to go");
    assert_eq!(setup.save(&late).unwrap_err().code, ErrorCode::Expired);
    assert_eq!(setup.vault_values().len(), 1);
}

#[test]
fn a_vault_that_refuses_or_hangs_keeps_nothing_and_the_same_check_works_later() {
    let setup = Setup::new();
    let check_id = setup.checked(Provider::Supabase);
    setup.shelf.fail_with(|| keyring_core::Error::NoDefaultStore);
    assert_eq!(setup.save(&check_id).unwrap_err().code, ErrorCode::SecretStoreUnavailable);
    assert!(setup.store.connections().unwrap().is_empty());
    setup.shelf.work_again();

    let slow = Slow(setup.shelf.clone(), Box::new(|| sleep(Duration::from_millis(400))));
    *setup.connections.vault.lock().unwrap() = Some(Arc::new(slow.vault()));
    let mut connections = setup.connections;
    connections.times.vault = Duration::from_millis(50);
    let error = block_on(connections.save(&setup.store, &check_id, None, NOW)).unwrap_err();
    assert_eq!((error.code, error.retryable), (ErrorCode::SecretStoreUnavailable, true));
    assert!(setup.store.connections().unwrap().is_empty());
    connections.times.vault = Duration::from_secs(10);
    block_on(connections.save(&setup.store, &check_id, None, NOW)).unwrap();
    assert_eq!(setup.shelf.entries().len(), 1, "the entry of the try that nobody waited for is gone");
}

#[test]
fn a_row_that_can_not_be_written_leaves_no_key_behind() {
    let setup = Setup::new();
    let check_id = setup.checked(Provider::Supabase);
    let beside = rusqlite::Connection::open(setup._dir.path().join("a.db")).unwrap();
    beside.execute_batch("CREATE TRIGGER no BEFORE INSERT ON connection BEGIN SELECT RAISE(ABORT, 'no'); END").unwrap();
    assert!(setup.save(&check_id).is_err());
    assert!(setup.shelf.entries().is_empty());
}

#[test]
fn starting_anew_takes_the_place_of_a_key_nobody_uses_but_never_of_one_in_use() {
    let setup = Setup::new();
    let first = setup.connected(Provider::Supabase);
    let second = setup.connected(Provider::Supabase);
    assert_ne!(first.id, second.id);
    assert_eq!((setup.store.connections().unwrap().len(), setup.shelf.entries().len()), (1, 1));

    let supabase = block_on(setup.connections.candidates(&setup.store, NOW)).unwrap().supabase.remove(0);
    setup.create(None, Some(&supabase.choice_id)).unwrap();
    let error = setup.save(&setup.checked(Provider::Supabase)).unwrap_err();
    assert_eq!(key_of(&error).1, "connect.already_connected");
    assert_eq!(setup.shelf.entries().len(), 1);
}

#[test]
fn the_day_a_key_runs_out_comes_from_the_provider_or_from_the_person() {
    let setup = Setup::new();
    let save = |check_id: &str, day: &str| block_on(setup.connections.save(&setup.store, check_id, Some(IsoTime(day.to_owned())), NOW));
    let check_id = setup.checked(Provider::Supabase);
    for day in ["2020-01-01T00:00:00Z", "tomorrow"] {
        assert_eq!(save(&check_id, day).unwrap_err().code, ErrorCode::InvalidInput);
    }
    let saved = save(&check_id, "2027-01-03T00:00:00Z").unwrap();
    assert_eq!((saved.expiry_source, saved.expires_at.unwrap().0.as_str()), (ExpirySource::User, "2027-01-03T00:00:00Z"));
    let status = |now| connections(&setup.store, now).unwrap()[0].status;
    assert_eq!((status(NOW), status(NOW + 30 * 24 * 60 * MINUTE)), (ConnectionStatus::Ok, ConnectionStatus::Expired));

    for body in [r#"{"token":{"expiresAt":1800000000000}}"#, r#"{"token":{"expiresAt":"1800000000000"}}"#] {
        setup.answers(move |target| (target == "/v5/user/tokens/current").then(|| (200, body.to_owned())));
        let check = setup.check(Provider::Vercel, &vercel_key()).unwrap();
        assert_eq!(check.expires_at.unwrap().0, "2027-01-15T08:00:00Z");
        assert_eq!(save(&check.check_id.unwrap(), "2027-01-03T00:00:00Z").unwrap().expiry_source, ExpirySource::Provider);
    }
}

// ── Swapping and removing ───────────────────────────────────

#[test]
fn a_swapped_key_keeps_the_service_and_leaves_no_old_key() {
    let setup = Setup::new();
    let service = setup.service();
    let old = setup.store.connections().unwrap().into_iter().find(|one| one.provider == Provider::Supabase).unwrap();
    let projects = setup.store.projects(&service.id).unwrap();

    let foreign = setup.checked(Provider::Vercel);
    assert_eq!(setup.replace(&old.id, &foreign).unwrap_err().code, ErrorCode::WrongProvider);
    setup.answers(|target| (target == "/v1/projects").then(|| (200, format!("[{}]", supabase_project(BLOG, "blog", "ACTIVE_HEALTHY")))));
    assert_eq!(setup.replace(&old.id, &setup.checked(Provider::Supabase)).unwrap_err().code, ErrorCode::ProjectNotVisible);
    setup.answers(|target| (target == "/v1/projects").then(|| (200, r#"[{"name":"unreadable"}]"#.to_owned())));
    let half = setup.replace(&old.id, &setup.checked(Provider::Supabase)).unwrap_err();
    assert_eq!(key_of(&half), (ErrorCode::ReadFailed, "connect.list_not_whole"), "it may be there");
    assert!(setup.shelf.entries().contains_key(&old.secret_ref), "a refusal leaves the old key in use");

    setup.answers(|_| None);
    let new = setup.replace(&old.id, &setup.checked(Provider::Supabase)).unwrap();
    assert_eq!((new.id.as_str(), new.project_count), (old.id.as_str(), 1));
    assert_eq!(setup.store.projects(&service.id).unwrap(), projects);
    assert!(!setup.shelf.entries().contains_key(&old.secret_ref));
    assert_eq!(setup.shelf.entries().len(), 2);
}

#[test]
fn removing_goes_vault_first_and_the_project_comes_back_under_its_old_name() {
    let setup = Setup::new();
    let service = setup.service();
    let before = setup.store.projects(&service.id).unwrap();
    let old = setup.store.connections().unwrap().into_iter().find(|one| one.provider == Provider::Supabase).unwrap();

    setup.shelf.fail_with(|| keyring_core::Error::NoDefaultStore);
    let remove = |id: &str| block_on(setup.connections.remove(&setup.store, id));
    assert_eq!(remove(&old.id).unwrap_err().code, ErrorCode::SecretStoreUnavailable);
    assert_eq!(setup.store.connections().unwrap().len(), 2, "the row stays as long as the key does");
    setup.shelf.work_again();
    remove(&old.id).unwrap();
    assert_eq!(remove(&old.id).unwrap_err().code, ErrorCode::NotFound);
    assert_eq!(setup.vault_values(), [vercel_key()]);
    assert_eq!(setup.store.service().unwrap(), Some(service.clone()));

    let again = setup.connected(Provider::Supabase);
    assert_eq!(again.project_count, 1);
    let after = setup.store.projects(&service.id).unwrap();
    let names = |all: &[crate::store::StoredProject]| all.iter().map(|one| (one.alias.clone(), one.provider_id.clone())).collect::<Vec<_>>();
    assert_eq!(names(&before), names(&after));
}

#[test]
fn a_removed_service_leaves_no_key_and_no_record_and_can_be_made_again() {
    let setup = Setup::new();
    let service = setup.service();
    let remove = |id: &str| block_on(setup.connections.remove_service(&setup.store, id));
    assert_eq!(remove("other").unwrap_err().code, ErrorCode::NotFound);
    setup.shelf.fail_with(|| keyring_core::Error::NoDefaultStore);
    assert!(remove(&service.id).is_err());
    assert_eq!(setup.store.service().unwrap(), Some(service.clone()), "nothing is lost while a key can't be removed");
    setup.shelf.work_again();
    remove(&service.id).unwrap();
    assert!(setup.shelf.entries().is_empty() && setup.store.connections().unwrap().is_empty());
    assert_eq!(setup.store.service().unwrap(), None);
    setup.service();
}

// ── The service ─────────────────────────────────────────────

#[test]
fn the_pair_is_suggested_and_there_is_one_service() {
    let setup = Setup::new();
    let service = setup.service();
    let projects = setup.store.projects(&service.id).unwrap();
    let kept: Vec<_> = projects.iter().map(|one| (one.alias.as_str(), one.provider_id.as_str(), one.organization.as_deref())).collect();
    assert_eq!(kept, [("r1", "prj_my-shop-web", None), ("r2", SHOP, Some("my-org"))]);
    let found = block_on(setup.connections.candidates(&setup.store, NOW)).unwrap();
    let error = setup.create(None, Some(&found.supabase[0].choice_id)).unwrap_err();
    assert_eq!(key_of(&error), (ErrorCode::InvalidInput, "connect.one_service"));
}

#[test]
fn a_choice_must_come_from_the_right_list() {
    let setup = Setup::new();
    setup.connected(Provider::Supabase);
    let choice = block_on(setup.connections.candidates(&setup.store, NOW)).unwrap().supabase.remove(0).choice_id;
    assert_eq!(setup.create(Some(&choice), None).unwrap_err().code, ErrorCode::NotFound);
    assert_eq!(setup.create(None, None).unwrap_err().code, ErrorCode::InvalidInput);
    for name in ["", "  ", "\u{202e}", &"a".repeat(81)] {
        let made = block_on(setup.connections.create(&setup.store, name, None, Some(&choice), NOW));
        assert_eq!(made.unwrap_err().code, ErrorCode::InvalidInput);
    }
    assert_eq!(setup.store.service().unwrap(), None);
}

#[test]
fn the_other_provider_can_be_added_later() {
    let setup = Setup::new();
    setup.connected(Provider::Supabase);
    let found = block_on(setup.connections.candidates(&setup.store, NOW)).unwrap();
    let service = setup.create(None, Some(&found.supabase[0].choice_id)).unwrap();
    setup.connected(Provider::Vercel);
    let site = block_on(setup.connections.candidates(&setup.store, NOW)).unwrap().vercel.remove(0).choice_id;
    let add = |choice: &str| block_on(setup.connections.add(&setup.store, &service.id, choice, NOW));
    add(&site).unwrap();
    assert_eq!(setup.store.projects(&service.id).unwrap().len(), 2);
    assert_eq!(key_of(&add(&found.supabase[1].choice_id).unwrap_err()).1, "connect.already_connected");
    assert_eq!(add("nobody").unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn after_a_restart_the_projects_are_asked_for_with_the_key_from_the_vault() {
    let setup = Setup::new();
    setup.connected(Provider::Supabase);
    setup.connections.lists.lock().unwrap().clear();
    let before = setup.server.count();
    assert_eq!(block_on(setup.connections.candidates(&setup.store, NOW)).unwrap().supabase.len(), 2);
    let asked = setup.server.seen().split_off(before);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].headers["authorization"], format!("Bearer {}", made_up_token()));

    setup.connections.lists.lock().unwrap().clear();
    setup.answers(|_| Some((401, "{}".to_owned())));
    let error = block_on(setup.connections.candidates(&setup.store, NOW)).unwrap_err();
    assert_eq!((error.code, error.reason), (ErrorCode::ProviderRefused, Some(StatusReason::TokenInvalid)));
}

// ── What can be watched ─────────────────────────────────────

#[test]
fn nothing_is_called_read_or_fine_before_it_was() {
    let setup = Setup::new();
    let service = setup.service();
    let rows = coverage_rows(&setup.store, &service.id, NOW).unwrap();
    assert_eq!(rows.len(), 17, "every item once");
    for row in rows {
        assert_eq!((row.reading, row.verdict), (Some(Reading::Unavailable), Verdict::Unavailable), "{:?}", row.item_id);
        assert_eq!((row.reason, row.last_success_at), (Some(StatusReason::NotCheckedYet), None));
    }
    assert_eq!(setup.items(&service, ItemId::Sb4).target.0, "data_api@r2");
    assert_eq!(setup.items(&service, ItemId::Op1).target.0, "vercel@r1");
    assert_eq!(coverage_rows(&setup.store, "other", NOW).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn a_missing_permission_stands_at_its_items_until_a_new_look_finds_it() {
    let setup = Setup::new();
    setup.answers(|target| (target == "/v1/organizations/my-org").then(forbidden).flatten());
    let service = setup.service();
    let state = |item| {
        let row = setup.items(&service, item);
        (row.capability, row.reason, row.missing_permissions.len(), row.verdict)
    };
    let missing = (Capability::NeedsSetup, Some(StatusReason::MissingPermission), 2, Verdict::Unavailable);
    let not_yet = (Capability::On, Some(StatusReason::NotCheckedYet), 0, Verdict::Unavailable);
    assert_eq!([ItemId::Sb2, ItemId::Op4, ItemId::Sb4].map(state), [missing, missing, not_yet]);

    let look = |items: &[ItemId]| block_on(setup.connections.recheck(&setup.store, &service.id, items, NOW + MINUTE));
    let recheck = |items: &[ItemId]| look(items).unwrap();
    setup.answers(|target| (target == "/v1/organizations/my-org").then(|| (400, "{}".to_owned())));
    let unheard = || key_of(&look(&[ItemId::Sb2]).unwrap_err()).1.to_owned();
    assert_eq!(unheard(), "connect.not_looked_again", "it is not said again that the permission is missing");
    assert_eq!(state(ItemId::Sb2), missing, "an answer that says nothing changes nothing");
    setup.answers(|_| None);
    recheck(&[ItemId::Sb2, ItemId::Op4]);
    assert_eq!([ItemId::Sb2, ItemId::Op4].map(state), [not_yet, not_yet], "given is not read");
}

#[test]
fn a_permission_that_was_lost_stays_so_until_something_was_read() {
    let setup = Setup::new();
    let service = setup.service();
    // What the collectors leave behind once the permission for the advisors is gone.
    let lost = CoverageUpdate {
        tag: CoverageTag,
        item_id: ItemId::Sb3,
        target: setup.items(&service, ItemId::Sb3).target,
        capability: Capability::On,
        reading: Some(Reading::Unavailable),
        reason: Some(StatusReason::MissingPermission),
        missing_permissions: Some(vec!["Advisors".to_owned()]),
        last_success_at: Some(iso(NOW).unwrap()),
        last_attempt_at: Some(iso(NOW).unwrap()),
        stale_after: None,
    };
    let source = IngestSource { kind: SourceKind::Live, collector: "supabase.advisors".to_owned() };
    let batch = IngestBatch { schema_version: SchemaVersion, source, sent_at: iso(NOW).unwrap(), items: vec![IngestItem::Coverage(lost)] };
    setup.store.take_in(Incoming { service_id: service.id.clone(), batch, progress: None }, NOW).unwrap();
    let state = || {
        let row = setup.items(&service, ItemId::Sb3);
        (row.capability, row.reading, row.reason, row.missing_permissions.len())
    };
    let is_lost = (Capability::On, Some(Reading::Unavailable), Some(StatusReason::MissingPermission), 1);
    let look = || block_on(setup.connections.recheck(&setup.store, &service.id, &[ItemId::Sb3], NOW + MINUTE)).unwrap().remove(0);

    setup.answers(|target| target.ends_with("/advisors/security").then(forbidden).flatten());
    assert_eq!((look().reason, state()), (Some(StatusReason::MissingPermission), is_lost));
    let id = setup.store.connections().unwrap().into_iter().find(|one| one.provider == Provider::Supabase).unwrap().id;
    setup.replace(&id, &setup.checked(Provider::Supabase)).unwrap();
    assert_eq!((state(), setup.connections.was_permission_given()), (is_lost, false), "a new token lacks it too");

    setup.answers(|_| None);
    assert_eq!((look().reason, state()), (Some(StatusReason::NotCheckedYet), is_lost), "given, and not read yet");
    assert!(setup.connections.was_permission_given() && !setup.connections.was_permission_given(), "the loop hears it once");
}

#[test]
fn a_provider_that_is_down_is_not_a_permission_that_is_still_missing() {
    let mut setup = Setup::new();
    setup.answers(|target| (target.ends_with("/advisors/security")).then(forbidden).flatten());
    let service = setup.service();
    setup.connections.times.permissions = Duration::from_secs(1);
    setup.answers(|_| Some((503, "{}".to_owned())));
    let error = block_on(setup.connections.recheck(&setup.store, &service.id, &[ItemId::Sb3], NOW)).unwrap_err();
    assert_eq!((key_of(&error), error.retryable), ((ErrorCode::ReadFailed, "connect.not_looked_again"), true));
}

#[test]
fn whoever_asks_at_the_same_time_hears_of_the_refusal_too() {
    let setup = Setup::new();
    let service = setup.service();
    setup.answers(|_| {
        sleep(Duration::from_millis(300));
        Some((401, "{}".to_owned()))
    });
    let look = &|item| block_on(setup.connections.recheck(&setup.store, &service.id, &[item], NOW)).unwrap_err().reason;
    std::thread::scope(|scope| {
        let both = [ItemId::Sb3, ItemId::Op4].map(|item| scope.spawn(move || look(item)));
        assert!(both.into_iter().all(|one| one.join().unwrap() == Some(StatusReason::TokenInvalid)));
    });
}

#[test]
fn a_project_without_its_organization_can_be_checked_again() {
    let setup = Setup::new();
    setup.answers(|target| (target == "/v1/projects").then(|| (200, format!(r#"[{{"ref":"{SHOP}","name":"Shop","status":"ACTIVE_HEALTHY"}}]"#))));
    let check = setup.check(Provider::Supabase, &made_up_token()).unwrap();
    setup.save(&check.check_id.unwrap()).unwrap();
    let service = setup.create(None, Some(&check.projects[0].choice_id)).unwrap();
    setup.answers(|target| target.ends_with("/database/backups").then(|| (400, "{}".to_owned())));
    let look = block_on(setup.connections.recheck(&setup.store, &service.id, &[ItemId::Op4], NOW));
    assert_eq!(key_of(&look.unwrap_err()).1, "connect.not_looked_again");
}

#[test]
fn a_new_key_brings_its_own_permissions() {
    let setup = Setup::new();
    let service = setup.service();
    let connection = setup.store.connections().unwrap().into_iter().find(|one| one.provider == Provider::Supabase).unwrap();
    let missing = || setup.items(&service, ItemId::Sb2).missing_permissions.len();
    setup.answers(|target| (target == "/v1/organizations/my-org").then(forbidden).flatten());
    setup.replace(&connection.id, &setup.checked(Provider::Supabase)).unwrap();
    assert_eq!(missing(), 2);
    block_on(setup.connections.remove(&setup.store, &connection.id)).unwrap();
    setup.answers(|_| None);
    setup.connected(Provider::Supabase);
    assert_eq!(missing(), 0);

    setup.answers(|target| (target == "/v1/organizations/my-org").then(forbidden).flatten());
    let id = setup.store.connections().unwrap().into_iter().find(|one| one.provider == Provider::Supabase).unwrap().id;
    setup.replace(&id, &setup.checked(Provider::Supabase)).unwrap();
    assert_eq!(missing(), 2);
    setup.answers(|target| (target == "/v1/organizations/my-org").then(|| (400, "{}".to_owned())));
    setup.replace(&id, &setup.checked(Provider::Supabase)).unwrap();
    assert_eq!(missing(), 0, "nobody said it about the new key");
}

#[test]
fn a_look_at_one_item_forgets_nothing_about_the_others() {
    let setup = Setup::new();
    let shut = |target: &str| target.contains("disk") || target.contains("readonly");
    setup.answers(move |target| shut(target).then(forbidden).flatten());
    let service = setup.service();
    let lacking = || setup.items(&service, ItemId::Db6).missing_permissions;
    let before = lacking();
    assert!(before.len() >= 2, "{before:?}");
    block_on(setup.connections.recheck(&setup.store, &service.id, &[ItemId::Sb4], NOW + MINUTE)).unwrap();
    assert_eq!(lacking(), before);
}

#[test]
fn whoever_added_the_permission_for_the_log_is_told_so_at_once() {
    let setup = Setup::new();
    setup.answers(|target| target.contains("/analytics/").then(forbidden).flatten());
    let service = setup.service();
    let items = [ItemId::Sb4, ItemId::Sb5, ItemId::Sb6];
    let lacking = || items.map(|item| setup.items(&service, item).missing_permissions.len());
    assert_eq!(lacking(), [1; 3]);
    setup.answers(|_| None);
    block_on(setup.connections.recheck(&setup.store, &service.id, &[ItemId::Sb6], NOW + MINUTE)).unwrap();
    assert_eq!(lacking(), [0; 3]);
}

#[test]
fn what_was_tried_in_one_organization_is_not_said_of_another() {
    let setup = Setup::new();
    setup.answers(|target| match target {
        "/v1/projects" => {
            let other = supabase_project(BLOG, "blog", "ACTIVE_HEALTHY").replace("my-org", "other-org");
            Some((200, format!("[{},{other}]", supabase_project(SHOP, "Shop", "ACTIVE_HEALTHY"))))
        }
        "/v1/organizations/my-org" => forbidden(),
        _ => None,
    });
    let check = setup.check(Provider::Supabase, &made_up_token()).unwrap();
    setup.save(&check.check_id.unwrap()).unwrap();
    let blog = check.projects.iter().find(|project| project.name == "blog").unwrap();
    let service = setup.create(None, Some(&blog.choice_id)).unwrap();
    assert_eq!(setup.items(&service, ItemId::Sb2).reason, Some(StatusReason::NotCheckedYet));
}

#[test]
fn a_key_that_was_revoked_is_not_passed_over_in_silence() {
    let setup = Setup::new();
    let service = setup.service();
    setup.answers(|_| Some((401, "{}".to_owned())));
    let error = block_on(setup.connections.recheck(&setup.store, &service.id, &[ItemId::Sb4], NOW)).unwrap_err();
    assert_eq!((error.code, error.reason), (ErrorCode::ProviderRefused, Some(StatusReason::TokenInvalid)));
    let status = |provider| setup.status(provider);
    assert_eq!((status(Provider::Supabase), status(Provider::Vercel)), (ConnectionStatus::Invalid, ConnectionStatus::Ok));
}

#[test]
fn checking_again_what_only_vercel_has_asks_vercel() {
    let setup = Setup::new();
    let service = setup.service();
    let item = coverage_rows(&setup.store, &service.id, NOW).unwrap().into_iter().find(|row| row.target.0.ends_with("@r1")).unwrap().item_id;
    let look = || block_on(setup.connections.recheck(&setup.store, &service.id, &[item], NOW));
    let before = setup.server.count();
    assert_eq!(look().unwrap()[0].reason, Some(StatusReason::NotCheckedYet), "asked, but nothing was read");
    assert!(setup.server.seen()[before..].iter().any(|seen| seen.target.starts_with("/v10/projects")));
    setup.answers(|_| Some((400, "{}".to_owned())));
    assert_eq!(key_of(&look().unwrap_err()).1, "connect.not_looked_again");
    setup.answers(|_| Some((403, r#"{"error":{"invalidToken":true}}"#.to_owned())));
    assert_eq!(look().unwrap_err().reason, Some(StatusReason::TokenInvalid));
    assert_eq!(setup.status(Provider::Vercel), ConnectionStatus::Invalid);
}

#[test]
fn an_answer_that_comes_too_late_changes_nothing() {
    let setup = Setup::new();
    let service = setup.service();
    let id = setup.store.connections().unwrap().into_iter().find(|one| one.provider == Provider::Supabase).unwrap().id;
    let slowly = |target: &str| {
        sleep(Duration::from_millis(600));
        if target == "/v1/projects" { None } else { forbidden() }
    };
    setup.answers(slowly);
    setup.connections.lists.lock().unwrap().clear();
    let new = setup.connections.held.hold(Provider::Supabase, Secret::accept(&SecretString::from(made_up_token())).unwrap(), NOW).unwrap();
    let list = List { provider: Provider::Supabase, projects: vec![project_of(SHOP)], is_complete: true, missing: vec![], given: vec![], tried_in: None };
    setup.connections.checked.lock().unwrap().insert(new.clone(), Checked { connection_id: "x".to_owned(), list, expires_ms: None });
    std::thread::scope(|scope| {
        let candidates = scope.spawn(|| block_on(setup.connections.candidates(&setup.store, NOW)));
        let look = scope.spawn(|| block_on(setup.connections.recheck(&setup.store, &service.id, &[ItemId::Sb4], NOW)));
        sleep(Duration::from_millis(200));
        setup.replace(&id, &new).unwrap();
        assert_eq!(candidates.join().unwrap().unwrap().supabase.len(), 1, "the list of the new key");
        look.join().unwrap().unwrap();
    });
    assert_eq!(setup.items(&service, ItemId::Sb4).reason, Some(StatusReason::NotCheckedYet), "said about the old key");
    assert_eq!(setup.connections.lists.lock().unwrap()[&id].projects.len(), 1);
}

fn project_of(id: &str) -> projects::Project {
    projects::Project { choice_id: "c".to_owned(), provider_id: id.to_owned(), name: "Shop".to_owned(), region: None, organization: None, is_paused: false }
}

#[test]
fn one_provider_that_does_not_answer_leaves_the_other_one_to_choose_from() {
    let setup = Setup::new();
    setup.both_after_a_restart();
    setup.answers(|target| (target == "/v1/projects").then(|| (400, "{}".to_owned())));
    let found = block_on(setup.connections.candidates(&setup.store, NOW)).unwrap();
    assert_eq!((found.vercel.len(), found.supabase.len(), found.incomplete), (1, 0, vec![Provider::Supabase]));
    assert_eq!(found.suggestion, None, "nobody knows whether it is the only one");
    assert_eq!(setup.status(Provider::Supabase), ConnectionStatus::Ok, "no answer says nothing about the key");
}

#[test]
fn a_list_that_was_not_read_to_its_end_is_asked_for_again() {
    let setup = Setup::new();
    let pages = |second: Option<(u16, String)>| {
        move |target: &str| match target {
            "/v10/projects?limit=20" => Some((200, vercel_page(&["a"], r#""ABC2""#))),
            target if target.starts_with("/v10/projects?from=") => second.clone(),
            _ => None,
        }
    };
    let look = || block_on(setup.connections.candidates(&setup.store, NOW)).unwrap();
    setup.answers(pages(Some((400, "{}".to_owned()))));
    setup.connected(Provider::Vercel);
    let half = look();
    assert_eq!((half.vercel.len(), half.incomplete), (1, vec![Provider::Vercel]));

    setup.answers(|_| Some((400, "{}".to_owned())));
    assert_eq!(look().vercel, half.vercel, "nobody answers, so what was read stays");

    setup.answers(pages(Some((200, vercel_page(&["b"], "null")))));
    let whole = look();
    assert_eq!((whole.vercel.len(), whole.incomplete), (2, vec![]));
    assert_eq!(whole.vercel[0], half.vercel[0], "the window may still show the first list");
    let asked = setup.server.seen().len();
    look();
    assert_eq!(setup.server.seen().len(), asked, "a whole list is not asked for again");
}

#[test]
fn a_list_that_breaks_off_earlier_takes_no_project_away() {
    let of = |ids: &[&str], is_complete| List {
        provider: Provider::Vercel,
        projects: ids.iter().map(|id| project_of(id)).collect(),
        is_complete,
        missing: vec!["Logs".to_owned()],
        given: vec![],
        tried_in: None,
    };
    let ids = |list: List| list.projects.into_iter().map(|one| one.provider_id).collect::<Vec<_>>();
    let new = List { missing: vec![], ..of(&["a"], false) }.instead_of(&of(&["a", "b"], false));
    assert_eq!(new.missing, ["Logs"], "what the check found out stays");
    assert_eq!(ids(new), ["a", "b"]);
    assert_eq!(ids(of(&["a"], true).instead_of(&of(&["a", "b"], false))), ["a"], "a whole list says that b is gone");
}

#[test]
fn a_key_that_no_longer_works_is_not_called_fine_after_a_restart() {
    let setup = Setup::new();
    setup.both_after_a_restart();
    setup.answers(|target| (target == "/v1/projects").then(|| (401, "{}".to_owned())));
    let found = block_on(setup.connections.candidates(&setup.store, NOW)).unwrap();
    assert_eq!((found.incomplete, found.suggestion), (vec![Provider::Supabase], None));
    assert_eq!((setup.status(Provider::Supabase), setup.status(Provider::Vercel)), (ConnectionStatus::Invalid, ConnectionStatus::Ok));
}

#[test]
fn a_key_that_is_gone_from_the_vault_is_not_called_fine() {
    let setup = Setup::new();
    setup.connected(Provider::Supabase);
    let service = setup.create(None, Some(&block_on(setup.connections.candidates(&setup.store, NOW)).unwrap().supabase[0].choice_id)).unwrap();
    setup.connections.lists.lock().unwrap().clear();
    let name = setup.store.connections().unwrap()[0].secret_ref.clone();
    block_on(setup.connections.vault().unwrap().remove(&name)).unwrap();
    let error = block_on(setup.connections.candidates(&setup.store, NOW)).unwrap_err();
    assert_eq!((key_of(&error).1, error.reason), ("connect.key_gone", Some(StatusReason::TokenInvalid)));
    assert_eq!(setup.status(Provider::Supabase), ConnectionStatus::Invalid);
    let error = block_on(setup.connections.recheck(&setup.store, &service.id, &[ItemId::Sb4], NOW)).unwrap_err();
    assert_eq!(key_of(&error).1, "connect.key_gone");
}

#[test]
fn an_item_without_its_connection_is_not_in_the_list() {
    let setup = Setup::new();
    let service = setup.service();
    let vercel = setup.store.connections().unwrap().into_iter().find(|one| one.provider == Provider::Vercel).unwrap();
    block_on(setup.connections.remove(&setup.store, &vercel.id)).unwrap();
    let rows = coverage_rows(&setup.store, &service.id, NOW).unwrap();
    assert!(rows.iter().all(|row| row.target.0.ends_with("@r2")) && !rows.is_empty());
}

#[test]
fn every_blind_spot_has_words() {
    let texts: serde_json::Value = serde_json::from_str(include_str!("../../../docs/stage1/locales/ko.json")).unwrap();
    let spots = blind_spots().unwrap();
    assert!(!spots.is_empty() && spots.iter().all(|spot| texts[&spot.text.key].is_string()));
}

// ── Keeping house ───────────────────────────────────────────

#[test]
fn a_start_removes_keys_without_a_row_but_only_if_the_file_can_be_trusted() {
    let setup = Setup::new();
    let left = "StackMooa/io.example.app/supabase/00112233445566778899aabbccddeeff";
    setup.shelf.put(left, "left over");
    block_on(setup.connections.clean(&setup.store));
    assert!(setup.shelf.entries().contains_key(left), "a new file beside a full vault: the old file may come back");
    block_on(setup.connections.clean(&setup.store));
    assert!(setup.shelf.entries().contains_key(left), "and not at the second start either");

    let other = Setup::new();
    block_on(other.connections.clean(&other.store));
    other.connected(Provider::Vercel);
    other.shelf.put(left, "left over");
    block_on(other.connections.clean(&other.store));
    assert_eq!(other.vault_values(), [vercel_key()], "the vault was empty when this file began");

    let late = Setup::new();
    late.connected(Provider::Vercel);
    late.shelf.put(left, "left over");
    block_on(late.connections.clean(&late.store));
    assert_eq!(late.vault_values(), [vercel_key()], "it was still empty when the first key was saved");
}

#[test]
fn the_request_limits_survive_a_restart() {
    let dir = TempDir::new();
    let store = Arc::new(Store::open(&dir.path().join("a.db")).unwrap());
    let place = crate::budget::Place { budget: "supabase.metrics".to_owned(), owner: crate::budget::Owner::Connection("c".to_owned()) };
    let way = WayOut::open(&store).unwrap();
    let share = crate::budget::Share::Demand;
    while way.gate.try_pass(&place, share).is_ok() {}
    drop(way);
    assert!(WayOut::open(&store).unwrap().gate.try_pass(&place, share).is_err());
}
