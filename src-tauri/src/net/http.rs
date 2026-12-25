//! The only file that sends anything. It knows GET and nothing else.

use std::error::Error;
use std::io::{self, Write};
use std::sync::OnceLock;
use std::time::Duration;

use flate2::write::MultiGzDecoder;
use reqwest::header::{ACCEPT_ENCODING, AUTHORIZATION, CONTENT_ENCODING, DATE, HeaderMap, HeaderName, HeaderValue, RETRY_AFTER, TRANSFER_ENCODING};
use reqwest::{Client, ClientBuilder, Response, redirect, retry};
use secrecy::zeroize::Zeroizing;
use secrecy::{ExposeSecret, SecretString};

use crate::budget::Heard;

use super::NoClient;
use super::address::{Address, Host};

/// Counted after unpacking
pub const MOST_BYTES: usize = 8 * 1024 * 1024;
/// Enough for an error with its names. JSON takes many times its size once it is read.
pub const MOST_ERROR_BYTES: usize = 64 * 1024;
const USER_AGENT: &str = concat!("StackMooa/", env!("CARGO_PKG_VERSION"));
const RESET: HeaderName = HeaderName::from_static("x-ratelimit-reset");

pub struct Http(Client);

pub struct Reply {
    pub heard: Heard,
    /// `None` when nobody wanted it, or when the body of an error could not be read. Its status says enough.
    pub body: Option<Vec<u8>>,
    /// The connection broke in the body of an error, or it took too long. What it would have said is unknown.
    pub is_cut: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Timeout,
    /// No connection, or it broke
    Cut(Cause),
    /// Too large, or can't be unpacked
    Unreadable,
}

/// Why there was no whole answer. For the app log: an address or a text of the error would say too much there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// The name of the host can't be looked up.
    Dns,
    /// Nobody takes the connection, or the proxy doesn't.
    Connect,
    /// No safe connection. A wrong clock and a company that reads along look like this.
    Tls,
    /// The connection was there and broke.
    Broken,
}

impl Cause {
    pub fn code(self) -> &'static str {
        match self {
            Self::Dns => "dns",
            Self::Connect => "connect",
            Self::Tls => "tls",
            Self::Broken => "broken",
        }
    }
}

/// `heard` is there when an answer had begun.
#[derive(Debug)]
pub struct Broken {
    pub trouble: Trouble,
    pub heard: Option<Heard>,
}

/// The header with a token and the only host that may see it
pub struct Bearer {
    host: Host,
    value: HeaderValue,
}

impl Bearer {
    /// `None`: a header can't hold this text, so it is no token.
    pub fn new(host: Host, token: &SecretString) -> Option<Self> {
        let text = Zeroizing::new(format!("Bearer {}", token.expose_secret()));
        let mut value = HeaderValue::from_str(&text).ok()?;
        value.set_sensitive(true);
        Some(Self { host, value })
    }
}

impl Http {
    pub fn new() -> Result<Self, NoClient> {
        Self::build(builder().https_only(true))
    }

    /// Reaches servers on this PC without TLS and without a proxy.
    #[cfg(test)]
    pub fn for_tests() -> Self {
        Self::build(builder().no_proxy()).unwrap()
    }

    fn build(builder: ClientBuilder) -> Result<Self, NoClient> {
        prepare_tls();
        builder.build().map(Self).map_err(|_| NoClient)
    }

    /// `wants` says for which status the body is read. The time counts for everything, up to the last byte.
    pub async fn get(&self, address: &Address, bearer: Option<&Bearer>, time: Duration, wants: impl Fn(u16) -> bool) -> Result<Reply, Broken> {
        let mut question = self.0.get(address.url().clone()).timeout(time).header(ACCEPT_ENCODING, "gzip");
        // The last look before a token leaves the PC. The callers make sure of it already.
        if let Some(bearer) = bearer.filter(|bearer| bearer.host == address.host()) {
            question = question.header(AUTHORIZATION, bearer.value.clone());
        }
        let response = question.send().await.map_err(|error| Broken { trouble: trouble(&error), heard: None })?;
        let heard = heard(&response);
        if !wants(heard.status) {
            return Ok(Reply { heard, body: None, is_cut: false });
        }
        if !response.status().is_success() {
            let read = read(response, MOST_ERROR_BYTES).await;
            let is_cut = matches!(read, Err(Trouble::Timeout | Trouble::Cut(_)));
            return Ok(Reply { heard, body: read.ok(), is_cut });
        }
        match read(response, MOST_BYTES).await {
            Ok(body) => Ok(Reply { heard, body: Some(body), is_cut: false }),
            Err(trouble) => Err(Broken { trouble, heard: Some(heard) }),
        }
    }
}

/// Unpacking is done here, where it can be counted. Repeats are ours too, because each one takes from the budget.
/// The proxy settings of the system are followed. A proxy only passes the encrypted bytes on.
fn builder() -> ClientBuilder {
    let builder = Client::builder().user_agent(USER_AGENT).redirect(redirect::Policy::none()).retry(retry::never()).referer(false);
    // An answer without a length ends differently in HTTP/2, and `read` only knows the end of HTTP/1.1.
    let builder = builder.http1_only();
    builder.no_gzip().no_brotli().no_zstd().no_deflate()
}

/// A client can't be built before a crypto module is chosen. The updater chooses the same one, and a second one would only make
/// the app bigger. It is called deprecated because it has no algorithms against quantum computers yet.
#[allow(deprecated)]
fn prepare_tls() {
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        // An error only says that somebody else was first.
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

fn trouble(error: &reqwest::Error) -> Trouble {
    if error.is_timeout() { Trouble::Timeout } else { Trouble::Cut(cause(error)) }
}

fn cause(error: &reqwest::Error) -> Cause {
    if error.is_dns() {
        Cause::Dns
    } else if is_tls(error) {
        Cause::Tls
    } else if error.is_connect() {
        Cause::Connect
    } else {
        Cause::Broken
    }
}

fn is_tls(error: &reqwest::Error) -> bool {
    std::iter::successors(error.source(), |error| inside(*error)).any(|error| error.is::<rustls::Error>())
}

/// An error of `io` is only a cover here, and `source` skips what is directly under it.
fn inside<'a>(error: &'a (dyn Error + 'static)) -> Option<&'a (dyn Error + 'static)> {
    match error.downcast_ref::<io::Error>().and_then(io::Error::get_ref) {
        Some(inner) => Some(inner),
        None => error.source(),
    }
}

fn heard(response: &Response) -> Heard {
    let text = |name: &HeaderName| response.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
    Heard { status: response.status().as_u16(), retry_after: text(&RETRY_AFTER), reset: text(&RESET), date: text(&DATE) }
}

async fn read(mut response: Response, most: usize) -> Result<Vec<u8>, Trouble> {
    let mut body = Unpacker::new(response.headers(), most).ok_or(Trouble::Unreadable)?;
    let length = response.content_length();
    if length.is_some_and(|length| length > most as u64) {
        return Err(Trouble::Unreadable);
    }
    // Without a length or chunks, a broken connection looks like the end. Only gzip has an end of its own.
    let end_is_known = length.is_some() || response.headers().contains_key(TRANSFER_ENCODING);
    let mut received = 0;
    while let Some(chunk) = response.chunk().await.map_err(|error| trouble(&error))? {
        received += chunk.len();
        if received > most || body.take(&chunk).is_err() {
            return Err(Trouble::Unreadable);
        }
    }
    if received == 0 && end_is_known {
        return Ok(Vec::new());
    }
    if !end_is_known && (received == 0 || matches!(body, Unpacker::Plain(_))) {
        return Err(Trouble::Cut(Cause::Broken));
    }
    body.finish().map_err(|_| if end_is_known { Trouble::Unreadable } else { Trouble::Cut(Cause::Broken) })
}

/// Takes no more than `most`.
struct Limited {
    bytes: Vec<u8>,
    most: usize,
}

impl Write for Limited {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.bytes.len() + bytes.len() > self.most {
            return Err(io::Error::other("too large"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

enum Unpacker {
    Plain(Limited),
    Gzip(Box<MultiGzDecoder<Limited>>),
}

impl Unpacker {
    /// `None`: packed in a way we didn't ask for
    fn new(headers: &HeaderMap, most: usize) -> Option<Self> {
        let empty = Limited { bytes: Vec::new(), most };
        let Some(encoding) = headers.get(CONTENT_ENCODING) else { return Some(Self::Plain(empty)) };
        match encoding.to_str().ok()?.trim().to_ascii_lowercase().as_str() {
            "" | "identity" => Some(Self::Plain(empty)),
            "gzip" | "x-gzip" => Some(Self::Gzip(Box::new(MultiGzDecoder::new(empty)))),
            _ => None,
        }
    }

    fn take(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Self::Plain(body) => body.write_all(bytes),
            Self::Gzip(decoder) => decoder.write_all(bytes),
        }
    }

    fn finish(self) -> io::Result<Vec<u8>> {
        match self {
            Self::Plain(body) => Ok(body.bytes),
            Self::Gzip(decoder) => decoder.finish().map(|body| body.bytes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_with_the_token_does_not_print_it() {
        let bearer = Bearer::new(Host::SupabaseApi, &"made_up".to_owned().into()).unwrap();
        assert_eq!(format!("{:?}", bearer.value), "Sensitive");
    }

    #[test]
    fn what_an_answer_said_does_not_print_its_headers() {
        let text = || Some("made_up_secret".to_owned());
        let broken = Broken { trouble: Trouble::Timeout, heard: Some(Heard { status: 503, retry_after: text(), reset: text(), date: text() }) };
        assert_eq!(format!("{broken:?}"), "Broken { trouble: Timeout, heard: Some(Heard { status: 503, .. }) }");
    }

    #[test]
    fn unpacking_stops_at_the_limit_and_not_after_it() {
        const MOST: usize = 1000;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(&vec![0; 16 * 1024 * 1024]).unwrap();
        let bomb = encoder.finish().unwrap();
        let headers = HeaderMap::from_iter([(CONTENT_ENCODING, HeaderValue::from_static("gzip"))]);
        let mut body = Unpacker::new(&headers, MOST).unwrap();
        assert!(body.take(&bomb).is_err());
        let Unpacker::Gzip(decoder) = body else { panic!() };
        assert!(decoder.get_ref().bytes.capacity() <= 2 * MOST);
    }
}
