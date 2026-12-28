//! Whether a site opens. What counts as open is written in chapter 9 of `docs/stage1/03-rules.md`; the model is
//! `scripts/stage1/lib/site.ts`.

use tauri::Url;

use super::domains::Domains;
use super::wire::{Phases, Reply, Stop};
use crate::contracts::common::StatusReason;

const LOGIN_OF_VERCEL: &str = "vercel.com";

/// In the words of the fact `probe.failure`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Dns,
    Connect,
    Tls,
    Timeout,
    Status,
    Keyword,
}

impl Failure {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dns => "dns",
            Self::Connect => "connect",
            Self::Tls => "tls",
            Self::Timeout => "timeout",
            Self::Status => "status",
            Self::Keyword => "keyword",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    Up,
    /// It is only the site's fault if the internet of this PC works.
    Down(Failure),
    /// Visitors may see it or not. Nobody can tell from here.
    Unknown(StatusReason),
}

/// Whether the name of a domain leads to Vercel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leads {
    Here,
    Nowhere,
    Elsewhere,
}

impl Leads {
    /// In the words of the fact `dns.status`
    pub fn name(self) -> &'static str {
        match self {
            Self::Here => "ok",
            Self::Nowhere => "failed",
            Self::Elsewhere => "wrong_target",
        }
    }
}

/// Everything one look at a domain showed
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub opening: Opening,
    pub leads: Result<Leads, StatusReason>,
    pub shown: Option<super::certificate::Shown>,
    pub phases: Phases,
    /// Somebody answered over a safe connection, so the internet works.
    pub is_answered: bool,
}

/// Where a redirect goes
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// To a page of one of the user's own domains
    Follow { host: String, path: String },
    /// To a page this app has no business with
    Elsewhere,
    /// Nobody can tell from the answer where to
    Lost,
    /// To the page where people sign in at Vercel
    Login,
}

/// A wall for people who are not signed in, or one against robots
pub fn is_blocked(reply: &Reply) -> bool {
    [401, 403, 407, 429].contains(&reply.status) || reply.is_mitigated
}

pub fn is_redirect(reply: &Reply) -> bool {
    [301, 302, 303, 307, 308].contains(&reply.status)
}

/// What the last page on the way says. `keyword`: the text that has to be on it, if somebody set one
pub fn opening_of(reply: &Reply, keyword: Option<&str>) -> Opening {
    // Who is only sent on has not seen the page yet.
    if is_blocked(reply) || is_redirect(reply) {
        return Opening::Unknown(StatusReason::SiteBlocksProbe);
    }
    if !(200..400).contains(&reply.status) {
        return Opening::Down(Failure::Status);
    }
    match keyword {
        None => Opening::Up,
        Some(keyword) => match has(reply, keyword) {
            Some(true) => Opening::Up,
            Some(false) => Opening::Down(Failure::Keyword),
            None => Opening::Unknown(StatusReason::SiteBlocksProbe),
        },
    }
}

/// None if the page could not be read to its end, and the text was not in the part before.
fn has(reply: &Reply, keyword: &str) -> Option<bool> {
    if reply.is_packed {
        return None;
    }
    let is_in = |page: &[u8]| page.windows(keyword.len().max(1)).any(|part| part == keyword.as_bytes());
    if is_in(&reply.body) || is_in(&as_read(&reply.body)) {
        return Some(true);
    }
    // In another alphabet than UTF-8 the same letters are other bytes.
    let is_readable = keyword.is_ascii() || std::str::from_utf8(&reply.body).is_ok();
    (reply.is_whole && is_readable).then_some(false)
}

/// The page as a person reads it, as far as single signs go. React puts empty comments between two pieces of one sentence.
fn as_read(page: &[u8]) -> Vec<u8> {
    const WRITTEN: [(&str, &str); 15] = [
        ("<!-- -->", ""),
        ("&amp;", "&"),
        ("&#38;", "&"),
        ("&lt;", "<"),
        ("&#60;", "<"),
        ("&gt;", ">"),
        ("&#62;", ">"),
        ("&quot;", "\""),
        ("&#34;", "\""),
        ("&#x22;", "\""),
        ("&apos;", "'"),
        ("&#39;", "'"),
        ("&#x27;", "'"),
        ("&nbsp;", " "),
        ("&#160;", " "),
    ];
    let mut read = Vec::with_capacity(page.len());
    let mut rest = page;
    while let Some((first, others)) = rest.split_first() {
        let written = WRITTEN.iter().find(|(written, _)| rest.starts_with(written.as_bytes()));
        read.extend_from_slice(written.map_or(std::slice::from_ref(first), |(_, sign)| sign.as_bytes()));
        rest = written.map_or(others, |(written, _)| &rest[written.len()..]);
    }
    read
}

pub fn opening_without_answer(stop: Stop) -> Opening {
    match stop {
        Stop::Dns => Opening::Down(Failure::Dns),
        Stop::Fenced => Opening::Unknown(StatusReason::BlockedOnTheWay),
        Stop::Garbled => Opening::Unknown(StatusReason::SiteBlocksProbe),
        Stop::Connect => Opening::Down(Failure::Connect),
        Stop::Tls => Opening::Down(Failure::Tls),
        Stop::Timeout => Opening::Down(Failure::Timeout),
    }
}

/// Seen by the first answer of the domain itself. Which addresses a name has says nothing: they differ from place to place.
pub fn leads(first: Result<&Reply, Stop>) -> Result<Leads, StatusReason> {
    match first {
        Ok(reply) if reply.is_from_vercel => Ok(Leads::Here),
        // Vercel may well be behind it.
        Ok(reply) if is_blocked(reply) || reply.is_from_proxy => Err(StatusReason::SiteBlocksProbe),
        Ok(_) => Ok(Leads::Elsewhere),
        Err(Stop::Garbled) => Err(StatusReason::SiteBlocksProbe),
        Err(Stop::Dns) => Ok(Leads::Nowhere),
        Err(Stop::Fenced) => Err(StatusReason::BlockedOnTheWay),
        Err(Stop::Connect | Stop::Tls | Stop::Timeout) => Err(StatusReason::Timeout),
    }
}

pub fn next(domains: &Domains, host: &str, path: &str, location: Option<&str>) -> Next {
    let target = Url::parse(&format!("https://{host}{path}")).ok().zip(location).and_then(|(here, location)| here.join(location).ok());
    let Some(target) = target else { return Next::Lost };
    // Vercel answers without encryption only to send people to the same page with it.
    let is_web = ["https", "http"].contains(&target.scheme()) && target.port().is_none();
    let Some(name) = target.domain().filter(|_| is_web) else { return Next::Elsewhere };
    if name == LOGIN_OF_VERCEL {
        return Next::Login;
    }
    if !domains.has(name) {
        return Next::Elsewhere;
    }
    let query = target.query().map(|query| format!("?{query}")).unwrap_or_default();
    Next::Follow { host: name.to_owned(), path: format!("{}{query}", target.path()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::zeroize::Zeroizing;
    use serde_json::json;

    fn reply(status: u16, body: &str) -> Reply {
        let body = Zeroizing::new(body.as_bytes().to_vec());
        Reply {
            status,
            is_mitigated: false,
            is_denied: false,
            is_from_vercel: true,
            is_from_proxy: false,
            location: None,
            is_packed: false,
            body,
            is_whole: true,
            retry_after: None,
            date: None,
        }
    }

    const BLOCKED: Opening = Opening::Unknown(StatusReason::SiteBlocksProbe);

    #[test]
    fn a_wall_is_neither_open_nor_broken() {
        for status in [401, 403, 407, 429] {
            assert_eq!(opening_of(&reply(status, ""), None), BLOCKED, "{status}");
        }
        assert_eq!(opening_of(&Reply { is_mitigated: true, ..reply(200, "") }, None), BLOCKED);
        for status in [301, 302, 303, 307, 308] {
            assert_eq!(opening_of(&reply(status, ""), None), BLOCKED, "nobody saw the page it leads to: {status}");
        }
        for status in [200, 204, 304] {
            assert_eq!(opening_of(&reply(status, ""), None), Opening::Up, "{status}");
        }
        for status in [400, 404, 500, 503] {
            assert_eq!(opening_of(&reply(status, ""), None), Opening::Down(Failure::Status), "{status}");
        }
    }

    #[test]
    fn a_text_is_only_missing_if_the_whole_page_was_read() {
        let page = "<p>장바구니 &amp; 주문</p>";
        assert_eq!(opening_of(&reply(200, page), Some("장바구니 & 주문")), Opening::Up);
        assert_eq!(opening_of(&reply(200, page), Some("결제")), Opening::Down(Failure::Keyword));
        assert_eq!(opening_of(&Reply { is_whole: false, ..reply(200, page) }, Some("결제")), BLOCKED);
        assert_eq!(opening_of(&Reply { is_whole: false, ..reply(200, page) }, Some("주문")), Opening::Up);
        assert_eq!(opening_of(&Reply { is_packed: true, ..reply(200, page) }, Some("결제")), BLOCKED);
        for page in ["Today&#x27;s", "Today&#39;s", "To<!-- -->day's"] {
            assert_eq!(opening_of(&reply(200, page), Some("Today's")), Opening::Up, "{page}");
        }
        let other_alphabet = Reply { body: Zeroizing::new(vec![0xb0, 0xe1, 0xc1, 0xa6]), ..reply(200, "") };
        assert_eq!(opening_of(&other_alphabet, Some("결제")), BLOCKED);
        assert_eq!(opening_of(&other_alphabet, Some("Cart")), Opening::Down(Failure::Keyword));
        assert_eq!(opening_of(&reply(500, "Cart"), Some("Cart")), Opening::Down(Failure::Status));
    }

    #[test]
    fn a_name_leads_to_vercel_if_vercel_answers() {
        let elsewhere = Reply { is_from_vercel: false, ..reply(200, "parked") };
        assert_eq!(leads(Ok(&reply(500, ""))), Ok(Leads::Here));
        assert_eq!(leads(Ok(&elsewhere)), Ok(Leads::Elsewhere));
        assert_eq!(leads(Ok(&Reply { status: 403, ..elsewhere })), Err(StatusReason::SiteBlocksProbe), "somebody in front doesn't let us through");
        assert_eq!(leads(Err(Stop::Dns)), Ok(Leads::Nowhere));
        assert_eq!(leads(Err(Stop::Timeout)), Err(StatusReason::Timeout));
        assert_eq!(leads(Err(Stop::Fenced)), Err(StatusReason::BlockedOnTheWay));
    }

    #[test]
    fn a_redirect_is_followed_only_to_the_own_domains() {
        let cursor =
            json!({ "looks": { "successMs": 0 }, "memory": { "domains": { "shop.example": true, "www.shop.example": true, "new.shop.example": false } } });
        let domains = Domains::from_cursor(&cursor, 0).unwrap();
        let to = |location: &str| next(&domains, "shop.example", "/", Some(location));
        let follow = |host: &str, path: &str| Next::Follow { host: host.to_owned(), path: path.to_owned() };
        assert_eq!(to("/ko?a=1#top"), follow("shop.example", "/ko?a=1"));
        assert_eq!(to("https://www.shop.example"), follow("www.shop.example", "/"));
        assert_eq!(to("//www.shop.example/a"), follow("www.shop.example", "/a"));
        assert_eq!(to("https://vercel.com/sso-api?url=x"), Next::Login);
        for location in [
            "http://evil.example/",
            "https://shop.example:8443/",
            "https://new.shop.example/",
            "https://evil.example/",
            "https://shop.example.evil.example/",
            "https://shop.example@evil.example/",
            "https://10.0.0.1/",
            "https://[::1]/",
            "file:///c:/",
            "javascript:0",
        ] {
            assert_eq!(to(location), Next::Elsewhere, "{location}");
        }
        let safe = Next::Follow { host: "shop.example".to_owned(), path: "/ko".to_owned() };
        assert_eq!(to("http://shop.example/ko"), safe, "asked with encryption all the same");
        assert_eq!(next(&domains, "shop.example", "/", None), Next::Lost);
    }
}
