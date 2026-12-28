//! Against servers on this PC with certificates made here. The names and the addresses are made up; a table says which server
//! stands for which address. The clock is a fake one, only the time limits of a request are real.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, SocketAddr, TcpListener};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair, date_time_ymd};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use tauri::async_runtime::block_on;

use super::certificate::{Flaw, Judge, crypto};
use super::domains::Domains;
use super::prober::{Hour, Prober, Tools};
use super::site::{Failure, Leads, Opening, Seen};
use super::wire::{Stop, Target, Wire};
use crate::budget::testing::{FakeClock, START_MS};
use crate::budget::{Clock, Gate, Limits, Share, Table};
use crate::contracts::common::StatusReason;

mod rounds;

const SHOP: &str = "shop.example";
const WWW: &str = "www.shop.example";
const PAGES: [&str; 2] = ["status.supabase.com", "www.vercel-status.com"];
const PUBLIC: &str = "93.184.215.14";
const LIMIT: Duration = Duration::from_secs(5);

type Issuer = CertifiedIssuer<'static, KeyPair>;

fn authority() -> Issuer {
    let mut params = CertificateParams::new(Vec::new()).unwrap();
    params.distinguished_name.push(DnType::CommonName, "A made-up authority");
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    (params.not_before, params.not_after) = (date_time_ymd(2020, 1, 1), date_time_ymd(2040, 1, 1));
    CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap()
}

/// What a server answers to a path. An empty answer hangs up.
type Answers = Arc<dyn Fn(&str) -> Vec<u8> + Send + Sync>;

/// `rest` are lines of the head and then the body, after an empty line.
fn says(status: u16, rest: &str) -> Vec<u8> {
    let (head, body) = rest.split_once("\r\n\r\n").unwrap_or(("server: Vercel", rest));
    format!("HTTP/1.1 {status} X\r\n{head}\r\ncontent-length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

fn always(status: u16, rest: &str) -> Answers {
    let answer = says(status, rest);
    Arc::new(move |_| answer.clone())
}

struct Server {
    at: SocketAddr,
    /// The head of each request, once a safe connection was there
    seen: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

fn serve(certificates: Vec<CertificateDer<'static>>, key: &KeyPair, answers: Answers, is_left_open: bool) -> Server {
    let key = PrivateKeyDer::Pkcs8(key.serialize_der().into());
    let builder = ServerConfig::builder_with_provider(Arc::new(crypto())).with_safe_default_protocol_versions().unwrap();
    let config = Arc::new(builder.with_no_client_auth().with_single_cert(certificates, key).unwrap());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let heads = Arc::clone(&seen);
    // Ends with the process.
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (config, heads, answers) = (Arc::clone(&config), Arc::clone(&heads), Arc::clone(&answers));
            std::thread::spawn(move || {
                let mut stream = BufReader::new(StreamOwned::new(ServerConnection::new(config).unwrap(), stream));
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    if stream.read_line(&mut head).unwrap_or(0) == 0 {
                        return;
                    }
                }
                let path = head.split(' ').nth(1).unwrap().to_owned();
                heads.lock().unwrap().push(head);
                let mut stream = stream.into_inner();
                let _ = stream.write_all(&answers(&path));
                let _ = stream.flush();
                if is_left_open {
                    std::thread::sleep(LIMIT);
                }
                stream.conn.send_close_notify();
                let _ = stream.flush();
            });
        }
    });
    Server { at, seen }
}

/// A small internet of its own
struct Net {
    issuer: Issuer,
    names: BTreeMap<String, Vec<(IpAddr, SocketAddr)>>,
}

impl Net {
    fn new() -> Self {
        Self { issuer: authority(), names: BTreeMap::new() }
    }

    fn leads(&mut self, name: &str, address: &str, server: SocketAddr) {
        self.names.entry(name.to_owned()).or_default().push((address.parse().unwrap(), server));
    }

    /// A server with a good certificate for its name
    fn site(&mut self, name: &str, answers: Answers) -> Server {
        self.shows(name, name, (2027, 3), answers)
    }

    /// It answers and then doesn't hang up.
    fn stays_open(&mut self, name: &str, answers: Answers) -> Server {
        self.stands(name, (name, (2027, 3)), answers, true)
    }

    /// `end`: the year and the month its certificate ends with
    fn shows(&mut self, name: &str, on_it: &str, end: (i32, u8), answers: Answers) -> Server {
        self.stands(name, (on_it, end), answers, false)
    }

    fn stands(&mut self, name: &str, (on_it, (year, month)): (&str, (i32, u8)), answers: Answers, is_left_open: bool) -> Server {
        let mut params = CertificateParams::new(vec![on_it.to_owned()]).unwrap();
        params.distinguished_name.push(DnType::CommonName, on_it);
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        (params.not_before, params.not_after) = (date_time_ymd(2026, 1, 1), date_time_ymd(year, month, 1));
        let key = KeyPair::generate().unwrap();
        let certificate = params.signed_by(&key, &self.issuer).unwrap();
        let server = serve(vec![certificate.der().clone()], &key, answers, is_left_open);
        self.leads(name, PUBLIC, server.at);
        server
    }

    fn is_there(&mut self) -> Vec<Server> {
        PAGES.into_iter().map(|page| self.site(page, always(200, "{}"))).collect()
    }

    fn wire(&self) -> Wire {
        Wire::for_tests(Judge::for_tests(self.issuer.der().clone()), self.names.clone())
    }

    fn prober(&self) -> (Prober, Arc<FakeClock>) {
        let clock = Arc::new(FakeClock::new());
        let limits = Limits::new(Table::built_in().unwrap());
        let gate = Gate::new(limits, Arc::clone(&clock) as Arc<dyn Clock>, Box::new(|_| {}));
        (Prober::new(Arc::new(Tools::with(self.wire())), Arc::new(gate)), clock)
    }
}

fn domains(names: &[&str]) -> Domains {
    let names: serde_json::Map<_, _> = names.iter().map(|name| ((*name).to_owned(), true.into())).collect();
    let cursor = serde_json::json!({ "looks": { "successMs": START_MS }, "memory": { "domains": names, "isWhole": true } });
    Domains::from_cursor(&cursor, START_MS).unwrap()
}

fn look_at(net: &Net, keyword: Option<&str>) -> Seen {
    let (prober, clock) = net.prober();
    block_on(prober.look(&domains(&[SHOP, WWW]), SHOP, keyword, Share::Detail, Hour(clock.now()))).unwrap()
}

#[test]
fn a_site_that_answers_is_open_and_shows_its_certificate() {
    let mut net = Net::new();
    let server = net.site(SHOP, always(200, "hello"));
    let seen = look_at(&net, None);
    assert_eq!((seen.opening, seen.leads, seen.is_answered), (Opening::Up, Ok(Leads::Here), true));
    let shown = seen.shown.unwrap();
    // From 24 December to 1 March
    assert_eq!((shown.flaw, shown.days_left), (None, Some(67.0)));
    let phases = [seen.phases.dns, seen.phases.connect, seen.phases.tls, seen.phases.first_byte];
    assert!(phases.iter().all(Option::is_some) && seen.phases.total() > 0.0);
    assert_eq!(server.count(), 1);
}

#[test]
fn a_request_carries_nothing_about_the_user() {
    let mut net = Net::new();
    let server = net.site(SHOP, Arc::new(|path| if path == "/" { says(302, "location: /ko\r\nset-cookie: a=b\r\n\r\n") } else { says(200, "") }));
    look_at(&net, None);
    let version = env!("CARGO_PKG_VERSION");
    let expected = |path: &str| {
        format!(
            "GET {path} HTTP/1.1\r\nhost: {SHOP}\r\nuser-agent: StackMooa/{version}\r\naccept: text/html,*/*;q=0.8\r\naccept-encoding: identity\r\nconnection: close\r\n\r\n"
        )
    };
    assert_eq!(*server.seen.lock().unwrap(), [expected("/"), expected("/ko")]);
}

#[test]
fn a_bad_certificate_is_named_and_nothing_is_sent() {
    for (on_it, end, flaw) in [(SHOP, (2026, 12), Flaw::Expired), ("other.example", (2027, 3), Flaw::Hostname)] {
        let mut net = Net::new();
        let server = net.shows(SHOP, on_it, end, always(200, ""));
        let seen = look_at(&net, None);
        assert_eq!((seen.opening, seen.shown.unwrap().flaw, seen.is_answered), (Opening::Down(Failure::Tls), Some(flaw), false));
        assert_eq!(server.count(), 0, "{flaw:?}");
    }
    let mut net = Net::new();
    let key = KeyPair::generate().unwrap();
    let mut params = CertificateParams::new(vec![SHOP.to_owned()]).unwrap();
    (params.not_before, params.not_after) = (date_time_ymd(2026, 1, 1), date_time_ymd(2027, 3, 1));
    let server = serve(vec![params.self_signed(&key).unwrap().der().clone()], &key, always(200, ""), false);
    net.leads(SHOP, PUBLIC, server.at);
    assert_eq!((look_at(&net, None).shown.unwrap().flaw, server.count()), (Some(Flaw::Chain), 0));
}

/// The clock of this PC may be wrong by years. The certificate is judged by the time the providers told.
#[test]
fn a_certificate_is_judged_by_the_right_time() {
    let mut net = Net::new();
    net.shows(SHOP, SHOP, (2027, 3), always(200, ""));
    let at = |now_ms| block_on(net.wire().get(&Target { host: SHOP, path: "/" }, 0, LIMIT, now_ms));
    assert!(at(START_MS).end.is_ok());
    let later = at(START_MS + 100 * 86_400_000);
    assert_eq!((later.end.err(), later.shown.unwrap().flaw, later.shown.unwrap().days_left), (Some(Stop::Tls), Some(Flaw::Expired), Some(-33.0)));
}

#[test]
fn a_name_that_leads_into_a_private_network_is_never_connected_to() {
    for private in ["127.0.0.1", "10.0.0.1", "169.254.169.254", "0.0.0.0", "::1", "::ffff:10.0.0.1"] {
        let mut net = Net::new();
        let server = net.site(SHOP, always(200, ""));
        // Among good ones, too: whoever mixes them has something in mind.
        net.leads(SHOP, private, server.at);
        let seen = look_at(&net, None);
        assert_eq!(seen.opening, Opening::Unknown(StatusReason::BlockedOnTheWay), "{private}");
        assert_eq!((seen.leads, server.count()), (Err(StatusReason::BlockedOnTheWay), 0));
    }
}

#[test]
fn every_step_of_a_redirect_is_checked_anew() {
    let mut net = Net::new();
    net.site(SHOP, always(307, "location: https://www.shop.example/\r\nserver: Vercel\r\n\r\n"));
    let inside = net.site(WWW, always(200, "secret"));
    assert_eq!((look_at(&net, None).opening, inside.count()), (Opening::Up, 1));
    net.names.insert(WWW.to_owned(), vec![("192.168.0.1".parse().unwrap(), inside.at)]);
    assert_eq!((look_at(&net, None).opening, inside.count()), (Opening::Unknown(StatusReason::BlockedOnTheWay), 1));
}

#[test]
fn a_redirect_out_of_the_own_domains_is_not_followed() {
    let mut net = Net::new();
    let other = net.site("other.example", always(500, ""));
    net.site(SHOP, always(307, "location: https://other.example/\r\nserver: Vercel\r\n\r\n"));
    for keyword in [None, Some("Cart")] {
        let seen = look_at(&net, keyword);
        assert_eq!((seen.opening, seen.is_answered), (Opening::Unknown(StatusReason::SiteBlocksProbe), true), "nobody saw the page");
    }
    assert_eq!(other.count(), 0);
}

#[test]
fn a_site_that_sends_in_circles_is_asked_four_times_and_not_called_open() {
    let mut net = Net::new();
    let server = net.site(SHOP, always(307, "location: /\r\nserver: Vercel\r\n\r\n"));
    assert_eq!(look_at(&net, None).opening, Opening::Unknown(StatusReason::SiteBlocksProbe));
    assert_eq!(server.count(), 4);
}

#[test]
fn a_page_behind_a_redirect_counts_and_not_the_redirect() {
    let mut net = Net::new();
    net.site(SHOP, Arc::new(|path| if path == "/" { says(307, "location: /ko\r\nserver: Vercel\r\n\r\n") } else { says(500, "") }));
    assert_eq!(look_at(&net, None).opening, Opening::Down(Failure::Status));
}

#[test]
fn a_failure_is_tried_three_times_and_one_that_passes_is_none() {
    let mut net = Net::new();
    let server = net.site(SHOP, always(500, ""));
    assert_eq!((look_at(&net, None).opening, server.count()), (Opening::Down(Failure::Status), 3));
    let mut net = Net::new();
    let number = Arc::new(Mutex::new(0));
    let first_fails = move |_: &str| {
        let mut number = number.lock().unwrap();
        *number += 1;
        if *number == 1 { Vec::new() } else { says(200, "") }
    };
    let server = net.site(SHOP, Arc::new(first_fails));
    assert_eq!((look_at(&net, None).opening, server.count()), (Opening::Up, 2));
}

/// The clock goes on by `ms` with each question, and then the server hangs up.
fn look_at_a_slow_one(ms: i64) -> (Seen, usize) {
    let mut net = Net::new();
    let clock: Arc<OnceLock<Arc<FakeClock>>> = Arc::default();
    let hand = Arc::clone(&clock);
    let hangs_up = move |_: &str| {
        hand.get().unwrap().advance(ms);
        Vec::new()
    };
    let server = net.site(SHOP, Arc::new(hangs_up));
    let (prober, fake) = net.prober();
    let _ = clock.set(Arc::clone(&fake));
    let seen = block_on(prober.look(&domains(&[SHOP]), SHOP, None, Share::Detail, Hour(fake.now()))).unwrap();
    (seen, server.count())
}

#[test]
fn a_site_is_not_called_down_after_fewer_than_three_failures() {
    let (seen, asked) = look_at_a_slow_one(10_000);
    assert_eq!((seen.opening, asked), (Opening::Down(Failure::Connect), 3), "three that run into the time limit fit");
    // This PC slept.
    let (seen, asked) = look_at_a_slow_one(3_600_000);
    assert_eq!((seen.opening, asked), (Opening::Unknown(StatusReason::Timeout), 1));
}

#[test]
fn a_riddle_of_a_firewall_is_neither_open_nor_down_whatever_its_status() {
    for (status, head) in
        [(405, "x-amzn-waf-action: captcha"), (202, "x-amzn-waf-action: challenge"), (403, "cf-mitigated: challenge"), (503, "cf-mitigated: challenge")]
    {
        let mut net = Net::new();
        net.site(SHOP, always(status, &format!("{head}\r\n\r\n")));
        assert_eq!(look_at(&net, None).opening, Opening::Unknown(StatusReason::SiteBlocksProbe), "{status} {head}");
    }
    let riddle = |path: &str| if path == "/.env" { says(403, "cf-mitigated: challenge\r\n\r\n") } else { says(404, "") };
    let found = files_of(Arc::new(riddle)).0.unwrap();
    assert_eq!((found.open.len(), found.but), (0, Some(StatusReason::SiteBlocksProbe)), "a browser may get the file");
}

#[test]
fn the_certificate_that_keeps_visitors_out_is_shown_also_behind_a_redirect() {
    let mut net = Net::new();
    net.site(SHOP, always(307, "location: https://www.shop.example/\r\nserver: Vercel\r\n\r\n"));
    net.shows(WWW, WWW, (2026, 12), always(200, ""));
    let seen = look_at(&net, None);
    assert_eq!((seen.opening, seen.shown.unwrap().flaw), (Opening::Down(Failure::Tls), Some(Flaw::Expired)));
}

/// Each says it for itself, and what is said about a file counts for files only.
#[test]
fn one_refusal_blinds_no_other_look() {
    let mut net = Net::new();
    let refuses = "server: Vercel\r\nretry-after: 540\r\n\r\n";
    let shop = net.site(
        SHOP,
        Arc::new(move |path| {
            if path == "/.env" {
                says(429, refuses)
            } else if path == "/" {
                says(200, "")
            } else {
                says(404, "")
            }
        }),
    );
    let www = net.site(WWW, always(429, refuses));
    let (prober, clock) = net.prober();
    let (all, hour) = (domains(&[SHOP, WWW]), Hour(clock.now()));
    let look = |host| block_on(prober.look(&all, host, None, Share::Detail, hour)).map(|seen| seen.opening);
    assert_eq!(block_on(prober.files(SHOP, "/nowhere", hour)).unwrap().but, Some(StatusReason::NotCheckedYet));
    assert_eq!((look(SHOP), shop.count()), (Some(Opening::Up), 3), "its files are left alone and not its first page");
    assert_eq!((look(WWW), look(WWW), www.count()), (Some(Opening::Unknown(StatusReason::SiteBlocksProbe)), None, 1));
    assert_eq!(look(SHOP), Some(Opening::Up), "another domain");
    clock.advance(541_000);
    assert_eq!((look(WWW).is_some(), www.count()), (true, 2), "after its time it is asked again");
}

#[test]
fn a_page_without_its_text_is_told_from_one_that_is_too_long_to_say() {
    let mut net = Net::new();
    net.site(SHOP, always(200, "<p>Cart</p>"));
    assert_eq!(look_at(&net, Some("Cart")).opening, Opening::Up);
    assert_eq!(look_at(&net, Some("Checkout")).opening, Opening::Down(Failure::Keyword));
    let mut net = Net::new();
    net.site(SHOP, always(200, &"x".repeat(1024 * 1024 + 1)));
    assert_eq!(look_at(&net, Some("Checkout")).opening, Opening::Unknown(StatusReason::SiteBlocksProbe));
}

#[test]
fn a_domain_that_vercel_does_not_answer_for_leads_elsewhere() {
    let mut net = Net::new();
    net.site(SHOP, always(200, "server: parking\r\n\r\nthis name is for sale"));
    let seen = look_at(&net, None);
    assert_eq!((seen.opening, seen.leads), (Opening::Up, Ok(Leads::Elsewhere)));
    let mut net = Net::new();
    net.site(SHOP, always(200, "server: cloudflare\r\nx-vercel-id: icn1::made-up\r\n\r\n"));
    assert_eq!(look_at(&net, None).leads, Ok(Leads::Here), "somebody in front of Vercel passes its signature on");
    let mut net = Net::new();
    net.site(SHOP, always(200, "server: cloudflare\r\ncf-ray: made-up\r\n\r\n"));
    assert_eq!(look_at(&net, None).leads, Err(StatusReason::SiteBlocksProbe), "and some don't");
    let seen = look_at(&Net::new(), None);
    assert_eq!((seen.opening, seen.leads), (Opening::Down(Failure::Dns), Ok(Leads::Nowhere)));
}

#[test]
fn a_silent_server_ends_with_the_time_limit() {
    let mut net = Net::new();
    let silent = Arc::new(|_: &str| {
        std::thread::sleep(Duration::from_secs(3));
        Vec::new()
    });
    net.site(SHOP, silent);
    let look = block_on(net.wire().get(&Target { host: SHOP, path: "/" }, 0, Duration::from_secs(1), START_MS));
    assert_eq!(look.end.err(), Some(Stop::Timeout));
    assert!(look.shown.is_some() && look.phases.tls.is_some() && look.phases.first_byte.is_none(), "what was seen before stays");
}

#[test]
fn a_page_that_never_ends_is_an_answer_and_says_nothing_about_its_text() {
    let mut net = Net::new();
    let endless = |_: &str| b"HTTP/1.1 200 OK\r\ncontent-length: 1000\r\n\r\nCart".to_vec();
    net.stays_open(SHOP, Arc::new(endless));
    let look = block_on(net.wire().get(&Target { host: SHOP, path: "/" }, 1000, Duration::from_secs(2), START_MS));
    let reply = look.end.ok().unwrap();
    assert_eq!((reply.status, reply.body.as_slice(), reply.is_whole), (200, &b"Cart"[..], false));
}

#[test]
fn a_redirect_is_not_called_open_if_nobody_can_tell_where_it_goes() {
    let mut net = Net::new();
    net.site(SHOP, always(307, ""));
    assert_eq!(look_at(&net, None).opening, Opening::Unknown(StatusReason::SiteBlocksProbe));
    let mut net = Net::new();
    let broken = |path: &str| if path == "/" { says(307, "server: Vercel\r\nlocation: /한글\r\n\r\n") } else { says(500, "") };
    net.site(SHOP, Arc::new(broken));
    assert_eq!(look_at(&net, None).opening, Opening::Down(Failure::Status));
}

#[test]
fn an_answer_nobody_understands_is_not_called_down() {
    let mut net = Net::new();
    net.site(SHOP, Arc::new(|_| b"220 mail.example ready\r\n\r\n".to_vec()));
    let seen = look_at(&net, None);
    assert_eq!((seen.opening, seen.is_answered), (Opening::Unknown(StatusReason::SiteBlocksProbe), true));
}

#[test]
fn of_a_file_only_the_beginning_is_read() {
    let mut net = Net::new();
    net.site(SHOP, always(200, &format!("A=1\n{}", "x".repeat(100_000))));
    let reply = block_on(net.wire().get(&Target { host: SHOP, path: "/.env" }, 4096, LIMIT, START_MS)).end.ok().unwrap();
    assert!(reply.body.len() == 4096 && reply.body.capacity() == 4096 && !reply.is_whole);
}

fn files_of(answers: Answers) -> (Result<super::prober::Found, StatusReason>, usize) {
    let mut net = Net::new();
    let server = net.site(SHOP, answers);
    let (prober, clock) = net.prober();
    let found = block_on(prober.files(SHOP, "/nowhere", Hour(clock.now())));
    (found, server.count())
}

#[test]
fn an_open_file_is_found_and_a_page_for_everything_is_not() {
    let open = |path: &str| if path == "/.env" { says(200, "MADE_UP=1") } else { says(404, "") };
    let (found, asked) = files_of(Arc::new(open));
    let found = found.unwrap();
    assert_eq!((found.open.iter().map(|file| file.path).collect::<Vec<_>>(), found.but, asked), (vec!["/.env"], None, 8));
    let (found, _) = files_of(always(200, "A=1"));
    assert!(found.unwrap().open.is_empty());
    let half = |path: &str| {
        if path == "/.env" {
            says(200, "MADE_UP=1")
        } else if path == "/.git/HEAD" {
            says(429, "")
        } else {
            says(404, "")
        }
    };
    let (found, _) = files_of(Arc::new(half));
    let found = found.unwrap();
    assert!(found.open.len() == 1 && found.but.is_some(), "one that nobody could see is not called closed");
    let (found, asked) = files_of(always(403, ""));
    assert_eq!((found, asked), (Err(StatusReason::SiteBlocksProbe), 1));
}

/// Nine minutes are more than the files wait for a place, so the rest of them is left for another time.
#[test]
fn a_site_that_says_how_long_to_wait_is_left_alone_for_so_long() {
    let refuses = |head: &'static str| move |path: &str| if path == "/.env" { says(429, &format!("{head}\r\n\r\n")) } else { says(404, "") };
    let (found, asked) = files_of(Arc::new(refuses("server: Vercel")));
    assert_eq!((found.unwrap().but, asked), (Some(StatusReason::SiteBlocksProbe), 8), "it did not say how long");
    // The second one is a date nine minutes ahead of the clock of the server, which is years behind this one.
    for head in ["retry-after: 540", "date: Sat, 24 Dec 2022 01:00:00 GMT\r\nretry-after: Sat, 24 Dec 2022 01:09:00 GMT"] {
        let (found, asked) = files_of(Arc::new(refuses(head)));
        assert_eq!((found.unwrap().but, asked), (Some(StatusReason::NotCheckedYet), 2), "{head}");
    }
}

#[test]
fn two_pages_decide_whether_there_is_internet() {
    let works = |net: &Net| {
        let (prober, clock) = net.prober();
        block_on(prober.is_online(clock.now(), Hour(clock.now())))
    };
    assert_eq!(works(&Net::new()), Some(false));
    for page in PAGES {
        let mut net = Net::new();
        net.site(page, always(503, ""));
        assert_eq!(works(&net), Some(true), "{page}");
    }
    let mut net = Net::new();
    let pages = net.is_there();
    let (prober, clock) = net.prober();
    let start = clock.now();
    assert_eq!(block_on(prober.is_online(start, Hour(start))), Some(true));
    assert_eq!(block_on(prober.is_online(start, Hour(start))), Some(true));
    assert_eq!(pages.iter().map(Server::count).sum::<usize>(), 1, "one answer is enough for everybody who asks at that time");
    for page in PAGES {
        let mut net = Net::new();
        net.leads(page, "0.0.0.0", pages[0].at);
        assert_eq!(works(&net), None, "one silent page is not enough: {page}");
        let mut net = Net::new();
        net.shows(page, "wifi.example", (2027, 3), always(200, ""));
        assert_eq!(works(&net), None, "somebody else answered for {page}");
        let mut net = Net::new();
        net.site(page, Arc::new(|_| b"220 mail.example ready\r\n\r\n".to_vec()));
        assert_eq!(works(&net), None, "{page}");
    }
    let mut net = Net::new();
    for page in PAGES {
        net.leads(page, "0.0.0.0", pages[0].at);
    }
    assert_eq!(works(&net), None, "a filter says nothing about the internet");
}

/// Reads the source: nothing here can send anything but GET, and no answer about a certificate is changed.
#[test]
fn the_source_only_asks() {
    let wire = include_str!("wire.rs");
    assert_eq!((wire.matches("Request::").count(), wire.matches("Request::get(").count()), (1, 1));
    assert!(!wire.contains("Method") && wire.contains(".body(Empty::new())"));
    let certificate = include_str!("certificate.rs");
    let said = "let said = self.judge.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now);";
    assert_eq!((certificate.matches(said).count(), certificate.matches("        said\n    }").count()), (1, 1));
    assert_eq!(certificate.matches("assertion()").count(), 0, "nothing is called good here");
}
