//! The only file that sends anything. It knows GET and nothing else.

use std::io::{self, Write};
use std::sync::OnceLock;
use std::time::Duration;

use flate2::write::MultiGzDecoder;
use reqwest::header::{ACCEPT_ENCODING, AUTHORIZATION, CONTENT_ENCODING, HeaderMap, HeaderName, HeaderValue, RETRY_AFTER, TRANSFER_ENCODING};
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Timeout,
    /// No connection, or it broke
    Cut,
    /// Too large, or can't be unpacked
    Unreadable,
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
            return Ok(Reply { heard, body: None });
        }
        if !response.status().is_success() {
            return Ok(Reply { heard, body: read(response, MOST_ERROR_BYTES).await.ok() });
        }
        match read(response, MOST_BYTES).await {
            Ok(body) => Ok(Reply { heard, body: Some(body) }),
            Err(trouble) => Err(Broken { trouble, heard: Some(heard) }),
        }
    }
}

/// Unpacking is done here, where it can be counted. Repeats are ours too, because each one takes from the budget.
/// The proxy settings of the system are followed. A proxy only passes the encrypted bytes on.
fn builder() -> ClientBuilder {
    let builder = Client::builder().user_agent(USER_AGENT).redirect(redirect::Policy::none()).retry(retry::never()).referer(false);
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
    if error.is_timeout() { Trouble::Timeout } else { Trouble::Cut }
}

fn heard(response: &Response) -> Heard {
    let text = |name: &HeaderName| response.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
    Heard { status: response.status().as_u16(), retry_after: text(&RETRY_AFTER), reset: text(&RESET) }
}

async fn read(mut response: Response, most: usize) -> Result<Vec<u8>, Trouble> {
    let mut body = Unpacker::new(response.headers(), most).ok_or(Trouble::Unreadable)?;
    let length = response.content_length();
    if length.is_some_and(|length| length > most as u64) {
        return Err(Trouble::Unreadable);
    }
    // Without a length or chunks, a broken connection looks like the end.
    let end_is_known = length.is_some() || response.headers().contains_key(TRANSFER_ENCODING);
    let mut received = 0;
    while let Some(chunk) = response.chunk().await.map_err(|error| trouble(&error))? {
        received += chunk.len();
        if received > most || body.take(&chunk).is_err() {
            return Err(Trouble::Unreadable);
        }
    }
    if received == 0 {
        return Ok(Vec::new());
    }
    body.finish().map_err(|_| if end_is_known { Trouble::Unreadable } else { Trouble::Cut })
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
}
