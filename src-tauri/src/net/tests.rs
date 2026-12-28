//! Against servers on this PC, with made-up tokens. The clock is a fake one, so waiting costs nothing; only the time limit of a
//! request is real.

use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::write::GzEncoder;
use secrecy::SecretString;
use tauri::async_runtime::block_on;

use crate::budget::testing::{FakeClock, START_MS};
use crate::budget::{Clock, Gate, Limits, Owner, Pace, Place, Share, Table};
use crate::contracts::collectors::{Collector, CollectorAuth, CollectorFile, CollectorRequest, HostRef};
use crate::contracts::common::StatusReason;

use super::address::Address;
use super::fake::{Reply, Seen, Server, mute, nobody, reply};
use super::http::{MOST_BYTES, MOST_ERROR_BYTES};
use super::*;

mod app_log;
mod offline;

const TOKEN: &str = "sbp_made_up_for_tests_0123456789";
const REF: &str = "abcdefghijklmnopqrst";
const HOUR_MS: i64 = 3_600_000;

fn collectors() -> Vec<Collector> {
    let files = [
        include_str!("../../../docs/stage1/collectors/supabase.json"),
        include_str!("../../../docs/stage1/collectors/supabase-logs.json"),
        include_str!("../../../docs/stage1/collectors/vercel.json"),
        include_str!("../../../docs/stage1/collectors/external.json"),
    ];
    files.iter().flat_map(|text| serde_json::from_str::<CollectorFile>(text).unwrap().collectors).collect()
}

fn collector(id: &str) -> Collector {
    collectors().into_iter().find(|one| one.id == id).unwrap()
}

/// `supabase.projects` with a time limit of a second
fn hurried() -> Collector {
    Collector { timeout_sec: 1, ..collector("supabase.projects") }
}

fn values() -> Values {
    let pairs = [("ref", REF), ("projectId", "prj_made_up"), ("from", "ABC234"), ("deploymentId", "dpl_made_up"), ("organization", "my-org")];
    pairs.into_iter().map(|(name, value)| (name.to_owned(), value.to_owned())).collect()
}

/// The clients with their fake surroundings
struct Setup {
    net: Net,
    clock: Arc<FakeClock>,
    gate: Arc<Gate>,
    token: SecretString,
    values: Values,
    next_run_ms: Option<i64>,
}

impl Setup {
    /// Both providers and both status pages at the given addresses
    fn at(provider: &str, supabase_page: &str, vercel_page: &str) -> Self {
        Self::with([provider, provider, supabase_page, vercel_page])
    }

    /// Supabase, Vercel and their pages
    fn with(bases: [&str; 4]) -> Self {
        let clock = Arc::new(FakeClock::new());
        let limits = Limits::new(Table::built_in().unwrap());
        let gate = Arc::new(Gate::new(limits, Arc::clone(&clock) as Arc<dyn Clock>, Box::new(|_| {})));
        let bases = Bases::for_tests(bases);
        let net = Net::for_tests(Arc::clone(&gate), Arc::new(|| 0.5), bases);
        Self { net, clock, gate, token: TOKEN.to_owned().into(), values: values(), next_run_ms: None }
    }

    /// The status pages answer, so the internet works.
    fn online(provider: &Server) -> Self {
        let page = Server::answering(200, "{}");
        Self::at(&provider.url, &page.url, &page.url)
    }

    fn call<'a>(&'a self, collector: &'a Collector) -> Call<'a> {
        let is_logs = matches!(collector.request, CollectorRequest::Logs { .. });
        let span = is_logs.then_some(Span { start_ms: START_MS - HOUR_MS, end_ms: START_MS, step_sec: 60 });
        Call { collector, values: &self.values, share: Share::Detail, span, next_run_ms: self.next_run_ms }
    }

    fn token_for(&self, collector: &Collector) -> Token<'_> {
        if collector.auth == CollectorAuth::VercelToken { Token::Vercel(&self.token) } else { Token::Supabase(&self.token) }
    }

    fn ask(&self, collector: &Collector) -> Result<Answer, Failure> {
        self.send(&self.call(collector), self.token_for(collector))
    }

    fn send(&self, call: &Call<'_>, token: Token<'_>) -> Result<Answer, Failure> {
        block_on(self.net.provider.get(call, Caller { connection: "c1", project: Some("p1") }, token))
    }

    fn fail(&self, collector: &Collector) -> Failed {
        failed(self.ask(collector))
    }
}

fn failed(result: Result<Answer, Failure>) -> Failed {
    match result {
        Err(Failure::Failed(failed)) => failed,
        other => panic!("{other:?}"),
    }
}

fn refused(result: Result<Answer, Failure>) -> Refusal {
    match result {
        Err(Failure::Refused(refusal)) => refusal,
        other => panic!("{other:?}"),
    }
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

fn authorization(seen: &Seen) -> Option<&str> {
    seen.headers.get("authorization").map(String::as_str)
}

// ── What goes out ────────────────────────────────────────

#[test]
fn sends_get_with_the_token_and_gives_back_the_body() {
    let server = Server::answering(200, "[1]");
    let answer = Setup::online(&server).ask(&collector("supabase.projects")).unwrap();
    assert_eq!(answer, Answer { status: 200, body: b"[1]".to_vec(), date_ms: None, earlier: 0 });
    let seen = &server.seen()[0];
    assert_eq!((seen.method.as_str(), seen.target.as_str()), ("GET", "/v1/projects"));
    assert_eq!(authorization(seen), Some(format!("Bearer {TOKEN}").as_str()));
    assert_eq!(seen.headers["user-agent"], concat!("StackMooa/", env!("CARGO_PKG_VERSION")));
    assert!(!seen.headers.contains_key("content-length") && !seen.headers.contains_key("transfer-encoding"), "{}", seen.raw);
}

/// Whether a `{name}` was left that nobody filled in. A pattern in a log question has braces of its own, as in `{6}` or `{-~`.
fn has_placeholder(target: &str) -> bool {
    let plain = target.replace("%7B", "{").replace("%7D", "}");
    plain.split('{').skip(1).filter_map(|rest| rest.split_once('}')).any(|(name, _)| !name.is_empty() && name.chars().all(char::is_alphabetic))
}

#[test]
fn a_placeholder_is_told_from_a_pattern() {
    assert!(["/v1/{ref}/x", "/logs?sql=a%7Bstep%7Db", "/x?a=%7B6%7D&b={projectId}"].iter().all(|target| has_placeholder(target)));
    assert!(["/v1/projects", "/logs?sql=%5B0-9%5D%7B6%7D", "/logs?sql=%7B-~%5D", "/x?sql={}"].iter().all(|target| !has_placeholder(target)));
}

#[test]
fn every_collector_of_the_files_gets_an_address() {
    let server = Server::answering(200, "{}");
    let setup = Setup::at(&server.url, &server.url, &server.url);
    let mut asked = 0;
    for collector in collectors() {
        let can = matches!(collector.request, CollectorRequest::Http { .. } | CollectorRequest::Logs { .. });
        let result = match collector.auth {
            CollectorAuth::None => block_on(setup.net.status_pages.get(&setup.call(&collector))),
            _ => setup.ask(&collector),
        };
        assert_eq!(result.is_ok(), can, "{}: {result:?}", collector.id);
        asked += usize::from(can);
        assert_eq!(server.count(), asked, "{}", collector.id);
    }
    for seen in server.seen() {
        assert_eq!(seen.method, "GET");
        assert!(!has_placeholder(&seen.target), "{}", seen.target);
        assert_eq!(authorization(&seen).is_none(), seen.target.starts_with("/api/v2/"), "{}", seen.target);
    }
}

#[test]
fn a_log_question_carries_its_sql_its_step_and_its_span() {
    let server = Server::answering(200, "{}");
    let setup = Setup::online(&server);
    let edge = collector("supabase.logs.edge");
    let asked = |share, step_sec| {
        let span = Some(Span { start_ms: START_MS - HOUR_MS, end_ms: START_MS, step_sec });
        setup.send(&Call { share, span, ..setup.call(&edge) }, Token::Supabase(&setup.token)).unwrap();
        let target = server.seen().pop().unwrap().target;
        let url = reqwest::Url::parse(&format!("http://x{target}")).unwrap();
        assert_eq!(url.path(), format!("/v1/projects/{REF}/analytics/endpoints/logs"));
        url.query_pairs().into_owned().collect::<Values>()
    };
    let query = asked(Share::Pulse, 60);
    let CollectorRequest::Logs { sql, .. } = &edge.request else { panic!() };
    assert_eq!(query["sql"], sql.replace("{step}", "60"));
    assert_eq!((query["iso_timestamp_start"].as_str(), query["iso_timestamp_end"].as_str()), ("2026-12-23T23:00:00Z", "2026-12-24T00:00:00Z"));
    assert_eq!(query.len(), 3);
    for step in [60, 300] {
        assert_eq!(asked(Share::Backfill, step)["sql"], sql.replace("{step}", &step.to_string()), "the past is read in the cells that were asked for");
    }
}

#[test]
fn an_answer_that_says_no_tells_the_time_as_well() {
    let server = Server::start(|_, _| reply(403, &[("date", "Thu, 24 Dec 2026 01:00:00 GMT")], b"{}"));
    let setup = Setup::online(&server);
    let date_ms = crate::budget::Heard { date: Some("Thu, 24 Dec 2026 01:00:00 GMT".to_owned()), ..Default::default() }.date_ms().unwrap();
    let failed = setup.fail(&collector("supabase.projects"));
    let ahead_ms = setup.gate.clock().now().wall_ms - date_ms;
    assert!(failed.ahead_ms.is_some_and(|ahead| (ahead - ahead_ms).abs() < 60_000), "{:?}", failed.ahead_ms);
    let silent = Setup::online(&Server::start(|_, _| reply(403, &[], b"{}")));
    assert_eq!(silent.fail(&collector("supabase.projects")).ahead_ms, None);
}

#[test]
fn a_backfill_uses_the_query_the_file_has_for_the_past() {
    let server = Server::answering(200, "{}");
    let setup = Setup::online(&server);
    let mut daily = collector("supabase.usage_daily");
    daily.backfill.as_mut().unwrap().query = Some([("interval".to_owned(), "1day".to_owned())].into());
    setup.send(&Call { share: Share::Backfill, ..setup.call(&daily) }, Token::Supabase(&setup.token)).unwrap();
    assert!(server.seen()[0].target.contains("interval=1day"), "{}", server.seen()[0].target);
    let without = collector("supabase.projects");
    let call = Call { share: Share::Backfill, ..setup.call(&without) };
    assert_eq!(refused(setup.send(&call, Token::Supabase(&setup.token))), Refusal::NoBackfill);
}

// ── What never goes out ──────────────────────────────────

#[test]
fn a_redirect_never_takes_the_token_along() {
    for status in [301, 302, 303, 307, 308] {
        let second = Server::answering(200, "{}");
        let target = format!("{}/v1/projects", second.url);
        let first = Server::start(move |_, _| reply(status, &[("location", &target)], b""));
        let failed = Setup::online(&first).fail(&collector("supabase.projects"));
        assert_eq!((failed.reason, failed.status, failed.tries), (StatusReason::ProviderError, Some(status), 1));
        assert_eq!((first.count(), second.count()), (1, 0), "{status}");
    }
}

#[test]
fn a_token_only_goes_to_its_own_host() {
    let server = Server::answering(200, "{}");
    let setup = Setup::at(&server.url, &server.url, &server.url);
    let (supabase, vercel) = (Token::Supabase(&setup.token), Token::Vercel(&setup.token));
    let ask = |collector: &Collector, token| refused(setup.send(&setup.call(collector), token));
    assert_eq!(ask(&collector("supabase.projects"), vercel), Refusal::WrongHost);
    assert_eq!(ask(&collector("status.supabase"), supabase), Refusal::WrongHost);
    // Files somebody has changed
    for host in [HostRef::VercelApi, HostRef::SupabaseStatus, HostRef::VercelStatus, HostRef::OwnSite] {
        let mut changed = collector("supabase.projects");
        let CollectorRequest::Http { host: written, .. } = &mut changed.request else { panic!() };
        *written = host;
        assert_eq!(ask(&changed, supabase), Refusal::WrongHost, "{host:?}");
        assert_eq!(refused(block_on(setup.net.status_pages.get(&setup.call(&changed)))), Refusal::WrongHost);
    }
    let changed = Collector { auth: CollectorAuth::None, ..collector("supabase.projects") };
    assert_eq!(ask(&changed, supabase), Refusal::WrongHost);
    assert_eq!(refused(block_on(setup.net.status_pages.get(&setup.call(&changed)))), Refusal::WrongHost);
    assert_eq!(server.count(), 0);
}

#[test]
fn the_last_look_keeps_the_token_away_from_another_host() {
    let server = Server::answering(200, "{}");
    let bases = Bases::for_tests([&server.url; 4]);
    let bearer = http::Bearer::new(address::Host::SupabaseApi, &TOKEN.to_owned().into()).unwrap();
    let page = Address::status_page(&bases, address::Host::VercelStatus).unwrap();
    block_on(Http::for_tests().get(&page, Some(&bearer), Duration::from_secs(5), |_| true)).unwrap();
    assert_eq!(authorization(&server.seen()[0]), None);
}

#[test]
fn neither_a_path_nor_a_value_can_change_the_address() {
    let server = Server::answering(200, "{}");
    let mut setup = Setup::online(&server);
    let with_path = |path: &str| {
        let mut changed = collector("supabase.projects");
        let CollectorRequest::Http { path: written, .. } = &mut changed.request else { panic!() };
        *written = path.to_owned();
        refused(setup.ask(&changed))
    };
    for path in [
        "",
        "v1/projects",
        "//evil.example/x",
        "/v1//projects",
        "/v1/../x",
        "/v1/./x",
        "/v1/%2e%2e/x",
        "/@evil.example",
        "/v1\\x",
        "/v1/projects?x=1",
        "/v1/x#y",
        "/v1/a{ref}",
        "/v1/{ref}b",
        "/v1/projects/",
        "/v1/{ref",
        "/v1/projects/x/api-keys",
        "/v1/projects/x/SECRETS",
        "/v9/projects/x/env",
        "/v1/projects/x/postgrest",
        "/v1/projects/x/config/auth",
        "/v1/projects/x/pgsodium",
        "/v9/x/env.json",
        // These name no secret and answer with one.
        "/v1/branches/{ref}",
        "/v1/projects/{ref}/database/password",
        "/v1/projects/{ref}/analytics/log-drains",
        "/v1/projects/{ref}/{organization}",
        "/v1/edge-config/x/tokens",
        "/v1/{somethingElse}",
        // Allowed, but on another host
        "/v10/projects",
        "/api/v2/incidents.json",
    ] {
        assert_eq!(with_path(path), Refusal::WrongPath, "{path}");
    }
    let wrong = [
        ("ref", "../../v1/projects"),
        ("ref", "ABCDEFGHIJKLMNOPQRST"),
        ("ref", "abc"),
        ("ref", ""),
        ("projectId", ""),
        ("projectId", ".."),
        ("projectId", "a/b"),
        ("projectId", "a?b"),
        ("projectId", "a%2fb"),
        ("deploymentId", "ä"),
        ("organization", "a b"),
        ("organization", &"a".repeat(129)),
    ];
    for (name, value) in wrong {
        let place = format!("{{{name}}}");
        let using = collectors().into_iter().find(|one| matches!(&one.request, CollectorRequest::Http { path, query, .. } if path.contains(&place) || query.iter().flatten().any(|(_, text)| *text == place))).unwrap();
        setup.values = values();
        setup.values.insert(name.to_owned(), value.to_owned());
        assert_eq!(refused(setup.ask(&using)), Refusal::BadValue(name.to_owned()), "{name} {value}");
        setup.values.remove(name);
        assert_eq!(refused(setup.ask(&using)), Refusal::MissingValue(name.to_owned()));
    }
    assert_eq!(server.count(), 0);
    setup.values.insert("organization".to_owned(), "a".repeat(128));
    setup.ask(&collector("supabase.organization")).unwrap();
}

/// Whoever adds a path to a collector file has to add it to the list too, and to think about what it answers.
#[test]
fn the_allowed_paths_are_exactly_those_of_the_collector_files() {
    let asked = collectors().into_iter().filter_map(|collector| match &collector.request {
        CollectorRequest::Http { path, .. } => Some((address::Host::of(&collector.request).unwrap(), path.clone())),
        _ => None,
    });
    let sorted = |paths: Vec<(address::Host, String)>| {
        let mut paths: Vec<_> = paths.into_iter().map(|(host, path)| format!("{host:?} {path}")).collect();
        paths.sort();
        paths
    };
    let mut asked = sorted(asked.collect());
    asked.dedup();
    assert_eq!(sorted(address::PATHS.iter().map(|(host, path)| (*host, (*path).to_owned())).collect()), asked);
}

#[test]
fn a_question_about_a_project_names_the_project() {
    let server = Server::answering(200, "{}");
    let setup = Setup::online(&server);
    let ask = |id: &str| {
        let collector = collector(id);
        block_on(setup.net.provider.get(&setup.call(&collector), Caller { connection: "c1", project: None }, setup.token_for(&collector)))
    };
    for id in ["supabase.project", "supabase.health", "supabase.logs.edge"] {
        assert_eq!(refused(ask(id)), Refusal::NoProject, "{id}");
    }
    assert_eq!(server.count(), 0);
    for id in ["supabase.projects", "supabase.organization", "vercel.project"] {
        ask(id).unwrap();
    }
}

#[test]
fn a_log_question_without_a_fitting_span_is_not_sent() {
    let server = Server::answering(200, "{}");
    let setup = Setup::online(&server);
    let edge = collector("supabase.logs.edge");
    let CollectorRequest::Logs { max_span_sec, .. } = edge.request else { panic!() };
    let longest = i64::from(max_span_sec) * 1000;
    let ask = |span| setup.send(&Call { span, ..setup.call(&edge) }, Token::Supabase(&setup.token));
    let of = |length_ms| Some(Span { start_ms: START_MS, end_ms: START_MS + length_ms, step_sec: 60 });
    for span in [
        None,
        of(0),
        of(-1),
        of(longest + 1),
        Some(Span { start_ms: i64::MIN, end_ms: i64::MAX, step_sec: 60 }),
        Some(Span { start_ms: i64::MAX - 1, end_ms: i64::MAX, step_sec: 60 }),
    ] {
        assert_eq!(refused(ask(span)), Refusal::BadSpan, "{span:?}");
    }
    assert_eq!(server.count(), 0);
    ask(of(longest)).unwrap();
}

#[test]
fn a_token_no_header_can_hold_is_not_sent() {
    let server = Server::answering(200, "{}");
    let mut setup = Setup::online(&server);
    setup.token = "two\r\nlines: x".to_owned().into();
    assert_eq!(refused(setup.ask(&collector("supabase.projects"))), Refusal::BadToken);
    assert_eq!(server.count(), 0);
}

#[test]
fn the_real_clients_know_only_the_four_hosts_and_only_https() {
    let bases = Bases::real().unwrap();
    let at = |host| Address::status_page(&bases, host).unwrap().url().to_string();
    use address::Host::*;
    let hosts = [SupabaseApi, VercelApi, SupabaseStatus, VercelStatus].map(at);
    let expected = ["api.supabase.com", "api.vercel.com", "status.supabase.com", "www.vercel-status.com"];
    assert_eq!(hosts, expected.map(|host| format!("https://{host}/api/v2/status.json")));

    let server = Server::answering(200, "{}");
    let page = Address::status_page(&Bases::for_tests([&server.url; 4]), SupabaseStatus).unwrap();
    assert!(block_on(Http::new().unwrap().get(&page, None, Duration::from_secs(5), |_| true)).is_err());
    assert_eq!(server.count(), 0);
}

#[test]
fn a_certificate_nobody_vouches_for_ends_the_connection() {
    let http = Http::new().unwrap();
    let made = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()]).unwrap();
    let key = rustls::pki_types::PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
    let config = rustls::ServerConfig::builder_with_provider(Arc::clone(rustls::crypto::CryptoProvider::get_default().unwrap()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![made.cert.der().clone()], key.into())
        .unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut tls = rustls::ServerConnection::new(Arc::new(config)).unwrap();
        while tls.is_handshaking() {
            tls.complete_io(&mut stream).map_err(|error| error.to_string())?;
        }
        // With TLS 1.3 the refusal comes after the server is done.
        tls.complete_io(&mut stream).map(|_| ()).map_err(|error| error.to_string())
    });
    let page = Address::status_page(&Bases::for_tests([&url; 4]), address::Host::SupabaseStatus).unwrap();
    let broken = block_on(http.get(&page, None, Duration::from_secs(10), |_| true)).err().unwrap();
    assert_eq!(broken.trouble, http::Trouble::Cut(http::Cause::Tls));
    let error = server.join().unwrap().unwrap_err();
    assert!(error.contains("alert"), "{error}");
}

// ── What an answer means ─────────────────────────────────

#[test]
fn every_status_has_its_reason() {
    let reason = |id: &str, status: u16, body: &str| {
        let server = Server::answering(status, body);
        let failed = Setup::online(&server).fail(&collector(id));
        assert_eq!(failed.status, Some(status));
        failed.reason
    };
    let (supabase, vercel) = ("supabase.projects", "vercel.projects");
    assert_eq!(reason(supabase, 401, ""), StatusReason::TokenInvalid);
    assert_eq!(reason(supabase, 402, ""), StatusReason::QuotaExceeded);
    for body in [r#"{"message":"Forbidden"}"#, r#"{"error":{"message":"no"}}"#, r#"{"missing_permissions":["a"]}"#] {
        assert_eq!(reason(supabase, 403, body), StatusReason::MissingPermission, "{body}");
    }
    assert_eq!(reason(supabase, 429, ""), StatusReason::RateLimited);
    assert_eq!(reason(supabase, 404, ""), StatusReason::MissingPermission);
    // Not in the file
    let mut unlisted = collector(supabase);
    unlisted.on_status.as_mut().unwrap().remove("404").unwrap();
    let server = Server::answering(404, "");
    assert_eq!(Setup::online(&server).fail(&unlisted).reason, StatusReason::MissingPermission);
    assert_eq!(reason(supabase, 400, ""), StatusReason::ProviderError);
    assert_eq!(reason(supabase, 418, ""), StatusReason::ProviderError);
    assert_eq!(reason(supabase, 304, ""), StatusReason::ProviderError);
    // onBody comes before onStatus, and only when the field is really true.
    assert_eq!(reason(vercel, 403, r#"{"error":{"invalidToken":true}}"#), StatusReason::TokenInvalid);
    for body in [r#"{"error":{"invalidToken":false}}"#, r#"{"error":{"invalidToken":"true"}}"#, r#"{"invalidToken":true,"message":"no"}"#] {
        assert_eq!(reason(vercel, 403, body), StatusReason::MissingPermission, "{body}");
    }
}

/// Something on the way refused the request. Neither a new token nor the provider would change that.
#[test]
fn a_403_that_is_not_from_the_api_blames_neither_the_token_nor_the_provider() {
    for id in ["supabase.projects", "supabase.organization", "vercel.projects"] {
        let pages = ["<!DOCTYPE html><title>Attention Required!</title>", "Forbidden", ""];
        let foreign = ["\"Forbidden\"", "[]", "{}", "{\"cut", r#"{"blocked":true}"#, r#"{"error":true,"message":null}"#, r#"{"invalidToken":true}"#];
        for body in pages.into_iter().chain(foreign) {
            let failed = Setup::online(&Server::answering(403, body)).fail(&collector(id));
            assert_eq!((failed.reason, failed.status, failed.tries), (StatusReason::BlockedOnTheWay, Some(403), 1), "{id}: {body}");
            assert!(failed.missing_permissions.is_empty());
        }
    }
}

#[test]
fn a_401_is_about_the_token_whatever_the_file_says() {
    let mut changed = collector("supabase.projects");
    changed.on_status.as_mut().unwrap().insert("401".to_owned(), StatusReason::ProviderError);
    assert_eq!(Setup::online(&Server::answering(401, "")).fail(&changed).reason, StatusReason::TokenInvalid);
    changed.on_status = None;
    assert_eq!(Setup::online(&Server::answering(401, "")).fail(&changed).reason, StatusReason::TokenInvalid);
}

#[test]
fn a_success_can_hold_a_refusal() {
    let mut changed = collector("vercel.projects");
    changed.on_body.as_mut().unwrap()[0].status = "200".to_owned();
    let ask = |body: &str| Setup::online(&Server::answering(200, body)).ask(&changed);
    let failed = failed(ask(r#"{"error":{"invalidToken":true}}"#));
    assert_eq!((failed.reason, failed.status, failed.tries), (StatusReason::TokenInvalid, Some(200), 1));
    assert_eq!(ask(r#"{"error":{"invalidToken":false}}"#).unwrap().status, 200);
}

#[test]
fn a_status_page_has_no_token_to_blame() {
    for status in [401, 404, 429] {
        let server = Server::answering(status, "");
        let setup = Setup::at(&mute().url, &server.url, &server.url);
        let failed = failed(block_on(setup.net.status_pages.get(&setup.call(&collector("status.supabase")))));
        assert_eq!((failed.reason, failed.status), (StatusReason::ProviderError, Some(status)));
    }
}

#[test]
fn a_403_names_the_missing_permissions() {
    let names = |body: &str| Setup::online(&Server::answering(403, body)).fail(&collector("supabase.organization")).missing_permissions;
    assert_eq!(names(r#"{"error":{"missing_permissions":["organizations_read","projects:read"]}}"#), ["organizations_read", "projects:read"]);
    assert_eq!(names(r#"{"missing_permissions":["organizations_read"]}"#), ["organizations_read"]);
    // Only what looks like a name comes through.
    assert_eq!(names(r#"{"missing_permissions":["<b>x</b>", 1, "", "a b", "ok"]}"#), ["ok"]);
    let many = serde_json::json!({ "missing_permissions": vec!["x"; 1000] }).to_string();
    assert_eq!(names(&many).len(), 20);
    assert!(names("not json").is_empty());
}

// ── Bodies ───────────────────────────────────────────────

#[test]
fn unpacks_what_is_packed() {
    let server = Server::start(|_, seen| {
        assert_eq!(seen.headers["accept-encoding"], "gzip");
        reply(200, &[("content-encoding", "gzip")], &gzip(b"hello"))
    });
    assert_eq!(Setup::online(&server).ask(&collector("supabase.projects")).unwrap().body, b"hello");
}

#[test]
fn eight_megabytes_pass_and_one_byte_more_does_not() {
    let ask = |length: usize, packed: bool| {
        let server = Server::start(move |_, _| {
            let body = vec![b'x'; length];
            if packed { reply(200, &[("content-encoding", "gzip")], &gzip(&body)) } else { reply(200, &[], &body) }
        });
        Setup::online(&server).ask(&collector("supabase.projects"))
    };
    for packed in [false, true] {
        assert_eq!(ask(MOST_BYTES, packed).unwrap().body.len(), MOST_BYTES);
        let failed = failed(ask(MOST_BYTES + 1, packed));
        assert_eq!((failed.reason, failed.tries), (StatusReason::FormatChanged, 1));
    }
}

#[test]
fn a_gzip_bomb_is_dropped_before_it_unfolds() {
    // 1 GB of zeros in about 1 MB, made of members of 16 MB
    let member = gzip(&vec![0; 16 * 1024 * 1024]);
    let bomb = member.repeat(64);
    let server = Server::start(move |_, _| reply(200, &[("content-encoding", "gzip")], &bomb));
    let failed = Setup::online(&server).fail(&collector("supabase.projects"));
    assert_eq!((failed.reason, failed.tries), (StatusReason::FormatChanged, 1));
}

#[test]
fn unpacks_an_answer_made_of_several_packed_parts() {
    let server = Server::start(|_, _| reply(200, &[("content-encoding", "gzip")], &[gzip(b"one "), gzip(b"two")].concat()));
    assert_eq!(Setup::online(&server).ask(&collector("supabase.projects")).unwrap().body, b"one two");
}

#[test]
fn an_error_keeps_its_status_when_its_body_cannot_be_read() {
    let huge = format!(r#"{{"error":{{"invalidToken":true}},"rest":"{}"}}"#, "x".repeat(MOST_ERROR_BYTES));
    let packed = gzip(huge.as_bytes());
    let answers: [Box<dyn Fn() -> Reply + Send + Sync>; 3] = [
        Box::new(|| reply(403, &[("content-encoding", "br")], b"xyz")),
        Box::new(move || reply(403, &[], huge.as_bytes())),
        Box::new(move || reply(403, &[("content-encoding", "gzip")], &packed)),
    ];
    for (number, answer) in answers.into_iter().enumerate() {
        let server = Server::start(move |_, _| answer());
        let failed = Setup::online(&server).fail(&Collector { timeout_sec: 1, ..collector("vercel.projects") });
        // Who wrote it can't be known, so it blames nobody.
        assert_eq!((failed.reason, failed.status, failed.tries), (StatusReason::FormatChanged, Some(403), 1), "{number}");
        assert_eq!(server.count(), 1);
    }
}

#[test]
fn an_endless_answer_ends_at_the_limit() {
    let endless = |head: &'static str, piece: Vec<u8>| {
        let server = Server::start(move |_, _| Reply::Endless(format!("HTTP/1.1 200 OK\r\n{head}\r\n").into_bytes(), piece.clone()));
        let failed = Setup::online(&server).fail(&collector("supabase.projects"));
        assert_eq!((failed.reason, failed.tries), (StatusReason::FormatChanged, 1), "{head}");
    };
    endless("", vec![b'x'; 64 * 1024]);
    let chunk = [b"10000\r\n".as_slice(), &[b'x'; 0x10000], b"\r\n"].concat();
    endless("transfer-encoding: chunked\r\n", chunk);
    // Unpacks to nothing at all, for ever.
    let empty = flate2::GzBuilder::new().filename(vec![b'x'; 60_000]).write(Vec::new(), Compression::fast()).finish().unwrap();
    endless("content-encoding: gzip\r\n", empty);
    // Says at once that it is too long.
    endless("content-length: 99999999999\r\n", vec![b'x'; 1024]);
}

#[test]
fn what_cannot_be_unpacked_is_a_changed_format() {
    let cases: [(&'static str, Vec<u8>); 3] = [("br", b"xyz".to_vec()), ("gzip", b"not packed at all".to_vec()), ("gzip", gzip(&[7; 5000])[..20].to_vec())];
    for (encoding, body) in cases {
        let server = Server::start(move |_, _| reply(200, &[("content-encoding", encoding)], &body));
        let failed = Setup::online(&server).fail(&collector("supabase.projects"));
        assert_eq!((failed.reason, failed.status, failed.tries), (StatusReason::FormatChanged, Some(200), 1), "{encoding}");
    }
}

#[test]
fn a_cut_answer_is_repeated_and_then_the_providers_fault() {
    let packed = gzip(&[7; 5000]);
    let cuts = [
        b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\nhalf".to_vec(),
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n4\r\nhalf\r\n".to_vec(),
        // Nobody knows whether this is all of it.
        b"HTTP/1.1 200 OK\r\n\r\nhalf".to_vec(),
        b"HTTP/1.1 200 OK\r\n\r\n".to_vec(),
        b"HTTP/1.1 200 OK\r\ncontent-encoding: gzip\r\n\r\n".to_vec(),
        [b"HTTP/1.1 200 OK\r\ncontent-encoding: gzip\r\n\r\n".as_slice(), &packed[..20]].concat(),
        b"HTTP/1.1 200".to_vec(),
    ];
    for cut in cuts {
        let text = String::from_utf8_lossy(&cut).into_owned();
        let server = Server::start(move |_, _| Reply::Raw(cut.clone()));
        let failed = Setup::online(&server).fail(&collector("supabase.projects"));
        assert_eq!((failed.reason, failed.tries), (StatusReason::ProviderError, 3), "{text}");
        assert_eq!(server.count(), 3);
    }
}

#[test]
fn an_answer_without_a_length_is_whole_when_its_end_can_be_seen() {
    let whole = [b"HTTP/1.1 200 OK\r\ncontent-encoding: gzip\r\n\r\n".as_slice(), &gzip(b"hello")].concat();
    let ask = |bytes: Vec<u8>| Setup::online(&Server::start(move |_, _| Reply::Raw(bytes.clone()))).ask(&collector("supabase.projects")).unwrap();
    assert_eq!(ask(whole).body, b"hello");
    for empty in [
        "HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n",
        "HTTP/1.1 200 OK\r\ncontent-encoding: gzip\r\ncontent-length: 0\r\n\r\n",
        "HTTP/1.1 204 No Content\r\n\r\n",
    ] {
        assert_eq!(ask(empty.as_bytes().to_vec()).body, b"", "{empty}");
    }
}

#[test]
fn a_slow_answer_ends_with_its_time() {
    // One never begins, the other never ends.
    for start in ["", "HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\nhalf"] {
        let server = Server::start(move |_, _| Reply::Stalls(start.as_bytes().to_vec()));
        let mut setup = Setup::online(&server);
        setup.next_run_ms = Some(0);
        let began = Instant::now();
        let failed = setup.fail(&hurried());
        assert_eq!((failed.reason, failed.tries), (StatusReason::Timeout, 1));
        assert!(began.elapsed() < Duration::from_secs(4), "{:?}", began.elapsed());
    }
}

#[test]
fn the_body_of_other_statuses_is_never_read() {
    let server = Server::start(|_, _| Reply::Stalls(b"HTTP/1.1 404 X\r\ncontent-length: 100\r\n\r\nhalf".to_vec()));
    let failed = Setup::online(&server).fail(&hurried());
    assert_eq!((failed.reason, failed.tries), (StatusReason::MissingPermission, 1));
}

#[test]
fn a_refusal_that_breaks_off_is_asked_again_and_then_claims_no_more_than_it_knows() {
    const HALF: &[u8] = b"HTTP/1.1 403 X\r\ncontent-length: 100\r\n\r\nhalf";
    let breaks: [fn() -> Reply; 2] = [|| Reply::Raw(HALF.to_vec()), || Reply::Stalls(HALF.to_vec())];
    for answer in breaks {
        // It may have been about the token, about a permission, or from something in front of the API.
        for id in ["vercel.projects", "supabase.projects"] {
            let failed = Setup::online(&Server::start(move |_, _| answer())).fail(&Collector { timeout_sec: 1, ..collector(id) });
            assert_eq!((failed.reason, failed.status, failed.tries), (StatusReason::ProviderError, Some(403), 3), "{id}");
        }
    }
    let server = Server::start(|number, _| if number == 0 { Reply::Raw(HALF.to_vec()) } else { reply(403, &[], br#"{"error":{"invalidToken":true}}"#) });
    let failed = Setup::online(&server).fail(&collector("vercel.projects"));
    assert_eq!((failed.reason, failed.tries), (StatusReason::TokenInvalid, 2));
}

/// The status of such an answer still counts for the limits.
#[test]
fn a_success_that_breaks_off_ends_the_hourly_pace() {
    let server =
        Server::start(|number, _| if number == 0 { reply(402, &[], b"") } else { Reply::Raw(b"HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\nhalf".to_vec()) });
    let mut setup = Setup::online(&server);
    setup.next_run_ms = Some(0);
    let edge = collector("supabase.logs.edge");
    let place = Place { budget: edge.budget.clone(), owner: Owner::Project { connection: "c1".to_owned(), project: "p1".to_owned() } };
    setup.fail(&edge);
    assert_eq!(setup.gate.pace(&place), Pace::Hourly);
    setup.clock.advance(60_000);
    setup.fail(&edge);
    assert_eq!(setup.gate.pace(&place), Pace::Times(1));
}

// ── Repeats ──────────────────────────────────────────────

#[test]
fn repeats_twice_after_two_and_eight_seconds() {
    let server = Server::answering(503, "");
    let setup = Setup::online(&server);
    let failed = setup.fail(&collector("supabase.projects"));
    assert_eq!((failed.reason, failed.status, failed.tries), (StatusReason::ProviderError, Some(503), 3));
    assert_eq!((server.count(), setup.clock.slept()), (3, vec![2000, 8000]));
}

#[test]
fn an_answer_says_how_many_tries_before_it_may_have_got_through() {
    let cut = |status: u16| Reply::Raw(format!("HTTP/1.1 {status} X\r\ncontent-length: 100\r\n\r\nhalf").into_bytes());
    for (status, earlier) in [(503, 2), (200, 2), (403, 0)] {
        let server = Server::start(move |number, _| if number < 2 { cut(status) } else { reply(200, &[], b"[1]") });
        let answer = Setup::online(&server).ask(&collector("supabase.projects")).unwrap();
        assert_eq!((answer.earlier, server.count()), (earlier, 3), "{status}");
    }
}

/// The limits of a route are checked against `tries`, so nobody may ask more often than that.
#[test]
fn asks_as_often_as_the_file_of_the_collector_says() {
    let mut seen = std::collections::BTreeSet::new();
    for collector in collectors().iter().filter(|one| matches!(one.request, CollectorRequest::Http { .. } | CollectorRequest::Logs { .. })) {
        let server = Server::answering(503, "");
        let setup = Setup::at(&server.url, &server.url, &server.url);
        let result = match collector.auth {
            CollectorAuth::None => block_on(setup.net.status_pages.get(&setup.call(collector))),
            _ => setup.ask(collector),
        };
        let tries = usize::try_from(collector.tries).unwrap();
        assert_eq!((failed(result).tries, server.count()), (tries, tries), "{}", collector.id);
        seen.insert(tries);
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [1, 2, 3]);
}

/// A number the waits don't reach would be a promise nobody keeps.
#[test]
fn no_collector_wants_more_tries_than_there_are_waits() {
    assert!(collectors().iter().all(|one| (1..=super::run::REPEATS.len() + 1).contains(&usize::try_from(one.tries).unwrap())));
}

#[test]
fn stops_repeating_as_soon_as_it_works() {
    let server = Server::start(|number, _| if number == 0 { reply(500, &[], b"") } else { reply(200, &[], b"ok") });
    let setup = Setup::online(&server);
    assert_eq!(setup.ask(&collector("supabase.projects")).unwrap().body, b"ok");
    assert_eq!((server.count(), setup.clock.slept()), (2, vec![2000]));
}

#[test]
fn repeats_nothing_else() {
    for status in [302, 400, 401, 402, 403, 404, 408, 429] {
        let server = Server::answering(status, "");
        let setup = Setup::online(&server);
        assert_eq!(setup.fail(&collector("supabase.projects")).tries, 1, "{status}");
        assert_eq!((server.count(), setup.clock.slept()), (1, vec![]), "{status}");
    }
}

#[test]
fn drops_a_repeat_that_would_run_into_the_next_regular_run() {
    // 10,000 is the moment of the third try: 2 s and 8 s after the first.
    for (next_run_ms, tries) in [(0, 1), (2000, 1), (2001, 2), (10_000, 2), (10_001, 3)] {
        let server = Server::start(|number, _| reply(500 + u16::try_from(number).unwrap(), &[], b""));
        let mut setup = Setup::online(&server);
        setup.next_run_ms = Some(next_run_ms);
        let failed = setup.fail(&collector("supabase.projects"));
        // Nobody waits for a try that can't come.
        assert_eq!(setup.clock.slept(), [2000, 8000][..tries - 1]);
        // The reason and the status are those of the last try.
        assert_eq!((failed.tries, failed.status), (tries, Some(499 + u16::try_from(tries).unwrap())), "{next_run_ms}");
        assert_eq!(server.count(), tries);
    }
}

#[test]
fn every_try_takes_from_the_budget_and_waits_for_it() {
    let server = Server::answering(503, "");
    let status = Collector { tries: 2, ..collector("status.supabase") };
    // One place a minute is for the collectors of the pages, so the second try waits for the first to be a minute old.
    let page = Setup::at(&mute().url, &server.url, &server.url);
    let result = failed(block_on(page.net.status_pages.get(&page.call(&status))));
    assert_eq!((result.tries, server.count()), (2, 2));
    assert_eq!(page.clock.now().mono_ms, 60_000);
    // With the next regular run before that, the second try is dropped.
    let call = Call { next_run_ms: Some(30_000), ..page.call(&status) };
    let page = Setup::at(&mute().url, &server.url, &server.url);
    assert_eq!(failed(block_on(page.net.status_pages.get(&call))).tries, 1);
    assert_eq!(page.clock.slept(), Vec::<i64>::new());
}

#[test]
fn a_repeat_that_finds_no_place_in_time_is_dropped_without_waiting() {
    // Two places a minute: the third try could go after 60 seconds, which is when the next run is due.
    let metrics = Collector { tries: 3, ..collector("supabase.metrics") };
    for (answers, slept) in [(["", ""], vec![2000]), (["", "50"], vec![2000]), (["50", ""], vec![50_000])] {
        let server = Server::start(move |number, _| {
            let after = answers.get(number).copied().filter(|after| !after.is_empty());
            reply(503, &after.map(|after| ("retry-after", after)).into_iter().collect::<Vec<_>>(), b"")
        });
        let mut setup = Setup::online(&server);
        setup.next_run_ms = Some(60_000);
        assert_eq!(setup.fail(&metrics).tries, 2, "{answers:?}");
        assert_eq!(setup.clock.slept(), slept, "{answers:?}");
        // A millisecond more, and it can go.
        let mut setup = Setup::online(&server);
        setup.next_run_ms = Some(60_001);
        assert_eq!(setup.fail(&metrics).tries, 3);
    }
    // Somebody else made the provider refuse everything meanwhile.
    let server = Server::answering(503, "");
    let mut setup = Setup::online(&server);
    setup.next_run_ms = Some(60_000);
    let place = Place { budget: metrics.budget.clone(), owner: Owner::Project { connection: "c1".to_owned(), project: "p1".to_owned() } };
    let pass = setup.gate.try_pass(&place, Share::Detail).unwrap();
    setup.gate.heard(&place, pass, &crate::budget::Heard { status: 429, retry_after: Some("60".to_owned()), ..Default::default() });
    let call = Call { next_run_ms: Some(120_000), ..setup.call(&metrics) };
    let result = failed(setup.send(&call, Token::Supabase(&setup.token)));
    assert_eq!((result.tries, setup.clock.slept()), (2, vec![60_000, 2000]));
}

#[test]
fn a_repeat_waits_as_long_as_the_provider_says_and_not_shorter_than_usual() {
    for (after, slept) in [("1", vec![2000, 8000]), ("30", vec![30_000, 30_000]), ("60", vec![60_000, 60_000]), ("61", vec![]), ("soon", vec![2000, 8000])] {
        let server = Server::start(move |_, _| reply(503, &[("retry-after", after)], b""));
        let setup = Setup::online(&server);
        assert_eq!(setup.fail(&collector("supabase.projects")).tries, slept.len() + 1, "{after}");
        assert_eq!(setup.clock.slept(), slept, "{after}");
    }
}

#[test]
fn a_reset_time_is_compared_with_the_clock_of_the_provider() {
    // The clock of the PC is an hour slow. Without the date this would be a rest of an hour.
    let reset = ((START_MS + HOUR_MS) / 1000 + 20).to_string();
    let server = Server::start(move |_, _| reply(429, &[("date", "Thu, 24 Dec 2026 01:00:00 GMT"), ("x-ratelimit-reset", &reset)], b""));
    let setup = Setup::online(&server);
    setup.fail(&collector("vercel.projects"));
    let place = Place { budget: "vercel.default".to_owned(), owner: Owner::Connection("c1".to_owned()) };
    assert_eq!(setup.gate.rest_left_ms(&place), 20_000);
}

#[test]
fn a_refusal_rests_the_budget_the_way_the_provider_says() {
    let server = Server::start(|_, _| reply(429, &[("retry-after", "120"), ("x-ratelimit-reset", "7")], b""));
    let setup = Setup::online(&server);
    let projects = collector("supabase.projects");
    setup.fail(&projects);
    let place = Place { budget: projects.budget, owner: Owner::Project { connection: "c1".to_owned(), project: "p1".to_owned() } };
    assert_eq!(setup.gate.rest_left_ms(&place), 120_000);
    let server = Server::start(|_, _| reply(429, &[("x-ratelimit-reset", "7")], b""));
    let setup = Setup::online(&server);
    setup.fail(&collector("supabase.projects"));
    assert_eq!(setup.gate.rest_left_ms(&place), 7000);
}

#[test]
fn the_limits_count_by_project_for_supabase_and_by_connection_for_vercel() {
    let server = Server::answering(429, "");
    let setup = Setup::online(&server);
    let connection = || "c1".to_owned();
    for (id, owner, other) in [
        ("supabase.projects", Owner::Project { connection: connection(), project: "p1".to_owned() }, Owner::Connection(connection())),
        ("vercel.projects", Owner::Connection(connection()), Owner::App),
    ] {
        let collector = collector(id);
        setup.fail(&collector);
        let left = |owner| setup.gate.rest_left_ms(&Place { budget: collector.budget.clone(), owner });
        assert!(left(owner) > 0 && left(other) == 0, "{id}");
    }
}

#[test]
fn an_unknown_budget_is_refused() {
    let server = Server::answering(200, "");
    let changed = Collector { budget: "nobody.knows".to_owned(), ..collector("supabase.projects") };
    assert!(matches!(refused(Setup::online(&server).ask(&changed)), Refusal::NoPass(_)));
    assert_eq!(server.count(), 0);
}

// ── What nobody gets to see ──────────────────────────────

#[test]
fn neither_token_nor_body_shows_in_what_is_printed() {
    let secret = "body_that_nobody_may_see";
    let server = Server::answering(200, secret);
    let setup = Setup::online(&server);
    let answer = setup.ask(&collector("supabase.projects")).unwrap();
    assert_eq!(format!("{answer:?}"), format!("Answer {{ status: 200, body: {} bytes }}", secret.len()));
    let mut texts = Vec::new();
    for provider in [Server::answering(403, &format!("{{\"message\":\"{TOKEN} {secret}\"}}")).url, mute().url] {
        let failure = Setup::at(&provider, &mute().url, &mute().url).ask(&collector("supabase.projects")).unwrap_err();
        texts.push(format!("{failure:?} {failure}"));
    }
    for text in texts {
        assert!(!text.contains(TOKEN) && !text.contains(secret) && !text.contains("127.0.0.1"), "{text}");
    }
}
