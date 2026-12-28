//! One GET to a page everybody can open, on a connection of its own. Nothing about the user goes with it: no key, no cookie.
//!
//! The way is short on purpose: look up the name, refuse it if a single address of it is not public, connect to one of just these
//! addresses, let the system judge the certificate, ask, read no more than was wanted, hang up. No redirect is followed here.

use std::future::{Future, poll_fn};
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use http_body_util::{BodyExt, Empty};
use hyper::body::{Bytes, Incoming};
use hyper::header::{
    ACCEPT, ACCEPT_ENCODING, CONNECTION, CONTENT_ENCODING, DATE, HOST, HeaderMap, HeaderName, LOCATION, RANGE, RETRY_AFTER, SERVER, USER_AGENT,
};
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use secrecy::zeroize::Zeroizing;
use tokio::net::TcpStream;
use tokio::time::{timeout, timeout_at};
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use super::NoProbe;
use super::certificate::{Judge, Shown};
use super::public::is_public;
use crate::budget::Heard;

const AGENT: &str = concat!("StackMooa/", env!("CARGO_PKG_VERSION"));
const PROXY_HEADERS: [&str; 8] = ["via", "cf-ray", "x-amz-cf-id", "x-served-by", "x-cache", "x-akamai-transformed", "x-sucuri-id", "x-iinfo"];
const PROXY_SERVERS: [&str; 6] = ["cloudflare", "cloudfront", "akamai", "bunnycdn", "sucuri", "imperva"];
const MITIGATED: &str = "x-vercel-mitigated";
/// Others who stand in front of a site and put a riddle before it. They say so whatever the status is.
const RIDDLES: [&str; 2] = ["cf-mitigated", "x-amzn-waf-action"];
const HTTPS: u16 = 443;
/// One address that doesn't answer must not use up the time of the others.
const ONE_ADDRESS: Duration = Duration::from_secs(3);
/// The head of an answer. A server that sends more has something else in mind.
const MOST_HEAD_BYTES: usize = 64 * 1024;
const MOST_HEADERS: usize = 1000;
/// The part of the time after which the reading of a body ends
const FOR_THE_BODY: f64 = 0.9;

/// How long each step took, in milliseconds. None for a step that was not reached.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Phases {
    pub dns: Option<f64>,
    pub connect: Option<f64>,
    pub tls: Option<f64>,
    pub first_byte: Option<f64>,
}

impl Phases {
    pub fn total(self) -> f64 {
        [self.dns, self.connect, self.tls, self.first_byte].into_iter().flatten().sum()
    }
}

/// Why no answer came
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// Something answered that is no answer of a web server, or a huge one.
    Garbled,
    /// The name leads nowhere.
    Dns,
    /// The name leads to an address that is not public. A filter on this PC or in its network does that, and nothing was sent.
    Fenced,
    Connect,
    Tls,
    Timeout,
}

/// What an answer said. Its body may hold secrets of the user, so it is wiped after use and never printed.
pub struct Reply {
    pub status: u16,
    /// Somebody in front of the site stopped the request.
    pub is_mitigated: bool,
    /// It was refused for good, not given a riddle that a browser would solve.
    pub is_denied: bool,
    pub is_from_vercel: bool,
    /// Somebody who stands in front of other servers answered. Such a one may keep back who made the answer.
    pub is_from_proxy: bool,
    pub location: Option<String>,
    /// Packed, although nobody asked for that. Then the body says nothing to us.
    pub is_packed: bool,
    pub body: Zeroizing<Vec<u8>>,
    /// The body came to its end within what was wanted.
    pub is_whole: bool,
    /// How long to leave the site alone, in seconds or as a date. The date of the server goes with it, for the clock of this PC may be wrong.
    pub retry_after: Option<String>,
    pub date: Option<String>,
}

impl Reply {
    /// What the limits have to know
    pub fn heard(&self) -> Heard {
        Heard { status: self.status, retry_after: self.retry_after.clone(), date: self.date.clone(), reset: None }
    }
}

/// One try, with everything that was seen on the way, also if it ended early
pub struct Look {
    pub phases: Phases,
    pub shown: Option<Shown>,
    pub end: Result<Reply, Stop>,
}

pub struct Target<'a> {
    pub host: &'a str,
    /// Begins with a slash.
    pub path: &'a str,
}

/// Where names lead
enum Names {
    System,
    /// What a name leads to, and the server on this PC that stands for it
    #[cfg(test)]
    MadeUp(std::collections::BTreeMap<String, Vec<(IpAddr, SocketAddr)>>),
}

pub struct Wire {
    judge: Judge,
    names: Names,
}

impl Wire {
    pub fn new() -> Result<Self, NoProbe> {
        Ok(Self { judge: Judge::new()?, names: Names::System })
    }

    #[cfg(test)]
    pub fn for_tests(judge: Judge, names: std::collections::BTreeMap<String, Vec<(IpAddr, SocketAddr)>>) -> Self {
        Self { judge, names: Names::MadeUp(names) }
    }

    /// Reads at most `most` bytes of the body, and none with zero. `limit` counts for everything. `now_ms` is the right time.
    pub async fn get(&self, target: &Target<'_>, most: usize, limit: Duration, now_ms: i64) -> Look {
        let mut look = Look { phases: Phases::default(), shown: None, end: Err(Stop::Timeout) };
        // An answer that began counts, also if its body never ends.
        let read_until = tokio::time::Instant::now() + limit.mul_f64(FOR_THE_BODY);
        if let Ok(end) = timeout(limit, self.ask(target, (most, read_until), now_ms, &mut look)).await {
            look.end = end;
        }
        look
    }

    async fn ask(&self, target: &Target<'_>, (most, read_until): (usize, tokio::time::Instant), now_ms: i64, look: &mut Look) -> Result<Reply, Stop> {
        let start = Instant::now();
        let addresses = self.look_up(target.host).await?;
        look.phases.dns = Some(ms_since(start));

        let start = Instant::now();
        let stream = connect(&addresses).await?;
        look.phases.connect = Some(ms_since(start));

        let start = Instant::now();
        let stream = self.shake_hands(target.host, stream, now_ms, &mut look.shown).await?;
        look.phases.tls = Some(ms_since(start));

        let start = Instant::now();
        // Dropped with everything else when the time is up.
        let (mut sender, connection) = hyper::client::conn::http1::Builder::new()
            .max_buf_size(MOST_HEAD_BYTES)
            .max_headers(MOST_HEADERS)
            .handshake(TokioIo::new(stream))
            .await
            .map_err(|_| Stop::Connect)?;
        let answering = async {
            let response = sender.send_request(question(target, most)?).await.map_err(why_no_answer)?;
            look.phases.first_byte = Some(ms_since(start));
            Ok(read(response, most, read_until).await)
        };
        both(answering, connection).await
    }

    /// All addresses of the name, or none: if one of them is not public, somebody plays a trick, and the others count for nothing.
    async fn look_up(&self, host: &str) -> Result<Vec<SocketAddr>, Stop> {
        let mut found: Vec<(IpAddr, SocketAddr)> = match &self.names {
            Names::System => tokio::net::lookup_host((host, HTTPS)).await.map_err(|_| Stop::Dns)?.map(|at| (at.ip(), at)).collect(),
            #[cfg(test)]
            Names::MadeUp(names) => names.get(host).cloned().unwrap_or_default(),
        };
        if found.is_empty() {
            return Err(Stop::Dns);
        }
        if found.iter().any(|(address, _)| !is_public(*address)) {
            return Err(Stop::Fenced);
        }
        // Many homes have only the old kind of addresses, and some only seem to have the new one.
        found.sort_by_key(|(address, _)| address.is_ipv6());
        Ok(found.into_iter().map(|(_, at)| at).collect())
    }

    async fn shake_hands(&self, host: &str, stream: TcpStream, now_ms: i64, shown: &mut Option<Shown>) -> Result<TlsStream<TcpStream>, Stop> {
        let name = ServerName::try_from(host.to_owned()).map_err(|_| Stop::Dns)?;
        let (witness, config) = self.judge.witness(now_ms).map_err(|_| Stop::Tls)?;
        let stream = TlsConnector::from(Arc::new(config)).connect(name, stream).await;
        *shown = witness.shown();
        stream.map_err(|_| Stop::Tls)
    }
}

/// Gives the answer. The connection has to be moved along meanwhile, or no byte goes anywhere. That it ends early is no news: what
/// came until then is still read.
async fn both<T>(answering: impl Future<Output = T>, connection: impl Future) -> T {
    let (mut answering, mut connection) = (pin!(answering), pin!(connection));
    let mut is_over = false;
    poll_fn(|context| {
        let answer = answering.as_mut().poll(context);
        if answer.is_ready() || is_over {
            return answer;
        }
        is_over = connection.as_mut().poll(context).is_ready();
        // What it brought just now can be read at once, also after its end.
        answering.as_mut().poll(context)
    })
    .await
}

async fn connect(addresses: &[SocketAddr]) -> Result<TcpStream, Stop> {
    let mut stop = Stop::Connect;
    for address in addresses {
        match timeout(ONE_ADDRESS, TcpStream::connect(address)).await {
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(error)) if error.kind() != io::ErrorKind::TimedOut => stop = Stop::Connect,
            _ => stop = Stop::Timeout,
        }
    }
    Err(stop)
}

/// What came and can't be understood is an answer. Everything else is none.
fn why_no_answer(error: hyper::Error) -> Stop {
    if error.is_parse() { Stop::Garbled } else { Stop::Connect }
}

fn question(target: &Target<'_>, most: usize) -> Result<Request<Empty<Bytes>>, Stop> {
    let request = Request::get(target.path).header(HOST, target.host).header(USER_AGENT, AGENT).header(ACCEPT, "text/html,*/*;q=0.8");
    let request = request.header(ACCEPT_ENCODING, "identity").header(CONNECTION, "close");
    // The rest of a file that may be secret should not even set out.
    let request = if most == super::files::MOST_BYTES { request.header(RANGE, format!("bytes=0-{}", most - 1)) } else { request };
    request.body(Empty::new()).map_err(|_| Stop::Connect)
}

/// The beginning of a body, and whether that is all of it
async fn begin(mut incoming: Incoming, most: usize, until: tokio::time::Instant) -> (Zeroizing<Vec<u8>>, bool) {
    let mut body = Zeroizing::new(Vec::with_capacity(most));
    loop {
        // If it takes too long or breaks in the middle, what came so far can still show that something is there, but not that it isn't.
        let frame = match timeout_at(until, incoming.frame()).await {
            Ok(None) => return (body, true),
            Ok(Some(Ok(frame))) => frame,
            Ok(Some(Err(_))) | Err(_) => return (body, false),
        };
        let Some(bytes) = frame.data_ref() else { continue };
        let room = most - body.len();
        body.extend_from_slice(&bytes[..bytes.len().min(room)]);
        if bytes.len() > room {
            return (body, false);
        }
    }
}

async fn read(response: Response<Incoming>, most: usize, until: tokio::time::Instant) -> Reply {
    let (head, incoming) = response.into_parts();
    let text = |name| head.headers.get(name).and_then(|value| value.to_str().ok());
    let (body, is_whole) = if most == 0 { (Zeroizing::default(), false) } else { begin(incoming, most, until).await };
    Reply {
        status: head.status.as_u16(),
        is_mitigated: head.headers.contains_key(MITIGATED) || RIDDLES.iter().any(|name| head.headers.contains_key(*name)),
        is_denied: text(HeaderName::from_static(MITIGATED)).is_some_and(|how| how.eq_ignore_ascii_case("deny")),
        is_from_vercel: is_from_vercel(&head.headers),
        is_from_proxy: is_from_proxy(&head.headers),
        // Some write their paths in plain letters, which browsers understand.
        location: head.headers.get(LOCATION).and_then(|value| std::str::from_utf8(value.as_bytes()).ok()).map(str::to_owned),
        is_packed: text(CONTENT_ENCODING).is_some_and(|how| !how.trim().is_empty() && !how.trim().eq_ignore_ascii_case("identity")),
        body,
        is_whole,
        retry_after: text(RETRY_AFTER).map(str::to_owned),
        date: text(DATE).map(str::to_owned),
    }
}

/// Vercel signs every answer, errors and redirects too, and whoever stands in front of it passes the first one on.
fn is_from_vercel(headers: &HeaderMap) -> bool {
    headers.contains_key("x-vercel-id") || headers.get(SERVER).is_some_and(|server| server.as_bytes().eq_ignore_ascii_case(b"vercel"))
}

/// Not every proxy says that it is one, but the large ones do.
fn is_from_proxy(headers: &HeaderMap) -> bool {
    let server = headers.get(SERVER).map(|server| server.as_bytes().to_ascii_lowercase()).unwrap_or_default();
    PROXY_HEADERS.iter().any(|name| headers.contains_key(*name)) || PROXY_SERVERS.iter().any(|name| server.starts_with(name.as_bytes()))
}

fn ms_since(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}
