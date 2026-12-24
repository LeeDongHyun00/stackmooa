//! Passwords in addresses, queries, emails and IPs.

use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::tokens::{TOKEN, replace, replace_kind};
use super::{Counts, pattern};
use crate::contracts::ipc::MaskKind;

pub const EMAIL: &str = "[이메일]";
const V4_PREFIX: u8 = 24;
const V6_PREFIX: u8 = 48;

/// `postgres://user:password@host`. People don't encode their passwords, so it can hold `#`, `?`, `/`, `@` and even
/// spaces. The last `@` of the word ends it. A quote inside goes on with a letter.
static PASSWORD: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(:(?:\\*/){2})([^\s"'<>`/:?#]*):((?:[^\s"'<>`]|["'`]\w)*|(?:[^\s"'<>`]+ ){1,3}[^\s"'<>`]*)@"#));
/// `https://token@host`
static USER: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(:(?:\\*/){2})([^\s"'<>`/:@?#]+)@"#));
/// `http://localhost:3000/@kim` has a port there, not a password.
static PORT: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[0-9]{1,5}[/?#\s\\]"));

const ADDRESS: &str = r#"[a-zA-Z][a-zA-Z0-9+.-]*:(?:\\*/){2}[^\s"'<>`?#]*"#;
const PATH: &str = r#"[^\s"'<>`?#]*/[^\s"'<>`?#]*"#;
const PARAMETER: &str = r"[\w.%\[\]-]+=";

/// What follows `?` or `#`. Sign-in links carry the token after `#`. Between quotes it ends at the quote, even with
/// spaces in it, otherwise at the next space.
/// Without a scheme, `#` counts only with a value behind it: `owner/repo#12` is no address.
static QUERIES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let between = |quote: char| {
        let start = format!(r"{ADDRESS}[?#]|{PATH}(?:\?[^\s{quote}]|#[^\s{quote}]*=)|[^\s{quote}?#]*\?{PARAMETER}");
        pattern(&format!(r"({quote}(?:{start}))(?:[^{quote}]|{quote}[()\[\]]*[\w&%=])*?(\\*{quote}[()\[\]]*(?:$|[^\w&%=()\[\]]))"))
    };
    let open = pattern(&format!(r"({ADDRESS}[?#]|{PATH}(?:\?[A-Za-z0-9_%.~&=\[$-]|#[^\s=]*=)|\?{PARAMETER})\S*"));
    vec![between('"'), between('\''), between('`'), open]
});
/// `code=…&state=…` without its address.
static PARAMETERS: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"{PARAMETER}[^\s&"'<>`]*(?:&(?:amp;)?{PARAMETER}[^\s&"'<>`]*)+"#)));

/// First the ASCII form, so that a Korean ending (`a@b.com으로`) stays; then addresses in other scripts.
static EMAILS: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    const AT: &str = r"(?:@|%(?:25)*40|\\u0040)";
    const DOMAIN: &str = r"((?:[A-Za-z0-9-]+\.)+[A-Za-z][A-Za-z0-9-]*[A-Za-z0-9])";
    [
        pattern(&format!(r"[A-Za-z0-9._%+'’-]*[A-Za-z0-9_%+-]{AT}{DOMAIN}")),
        pattern(&format!(r"[\p{{L}}\p{{N}}._%+-]+{AT}{DOMAIN}")),
        pattern(&format!(r"[\p{{L}}\p{{N}}._%+-]+{AT}((?:[\p{{L}}\p{{N}}-]+\.)+\p{{L}}[\p{{L}}\p{{N}}-]+)")),
    ]
});
/// `logo@2x.png` and `react@18.2.0-canary.1`
static NO_DOMAIN: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[0-9]+(?:x\.|\.[0-9]+\.)"));

static V4: LazyLock<Regex> = LazyLock::new(|| {
    const DOT: &str = r"(?:\.|%(?:25)*2[Ee])";
    const OCTET: &str = "([0-9]{1,3})";
    pattern(&format!(r"{OCTET}{DOT}{OCTET}{DOT}{OCTET}{DOT}{OCTET}(?:/([0-9]{{1,3}}))?"))
});
/// The names of machines at Amazon.
static V4_IN_NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b(ip-)([0-9]{1,3})-([0-9]{1,3})-([0-9]{1,3})-[0-9]{1,3}\b"));
/// Only public addresses and those of a local network are in use. Both start with four digits, so times and
/// `std::a1::b2` don't get in the way.
static V6: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)(?:[23][0-9a-f]|f[c-e])[0-9a-f]{2}(?::[0-9a-f]{0,4}){2,8}(?:(?:\.[0-9]{1,3}){3})?"));
static V6_ENCODED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)(?:[23][0-9a-f]|f[c-e])[0-9a-f]{2}(?:%(?:25)*3a[0-9a-f]{0,4}){2,8}"));
static ENCODED_COLON: LazyLock<Regex> = LazyLock::new(|| pattern(r"%(?:25)*3[Aa]"));
static PREFIX: LazyLock<Regex> = LazyLock::new(|| pattern(r"^/[0-9]{1,3}"));

pub fn passwords(text: &str, counts: &mut Counts) -> String {
    let text = replace(&PASSWORD, text, counts, |found| {
        let is_host = found[2].contains('.') || &found[2] == "localhost";
        (!(is_host && PORT.is_match(&found[3]))).then(|| format!("{}{TOKEN}@", &found[1]))
    });
    replace(&USER, &text, counts, |found| (&found[2] != TOKEN).then(|| format!("{}{TOKEN}@", &found[1])))
}

pub fn queries(text: &str, counts: &mut Counts) -> String {
    let text = QUERIES.iter().fold(text.to_owned(), |text, query| {
        replace_kind(query, &text, MaskKind::UrlQuery, counts, |found| {
            let end = found.get(2).map_or("", |end| end.as_str());
            found[1].find(['?', '#']).map(|at| format!("{}{end}", &found[1][..at]))
        })
    });
    replace_kind(&PARAMETERS, &text, MaskKind::UrlQuery, counts, |_| Some(String::new()))
}

pub fn emails(text: &str, counts: &mut Counts) -> String {
    let mask = |found: &Captures<'_>| (!NO_DOMAIN.is_match(&found[1])).then(|| EMAIL.to_owned());
    EMAILS.iter().fold(text.to_owned(), |text, email| replace_kind(email, &text, MaskKind::Email, counts, mask))
}

pub fn ips(text: &str, counts: &mut Counts) -> String {
    let text = v6(text, counts);
    let text = replace_kind(&V6_ENCODED, &text, MaskKind::Ip, counts, |found| {
        let plain = ENCODED_COLON.replace_all(&found[0], ":");
        let (ip, end) = longest_v6(&plain)?;
        Some(format!("{}{}", shorten(ip), &plain[end..]))
    });
    let text = replace_kind(&V4, &text, MaskKind::Ip, counts, |found| mask_v4(&text, found));
    replace_kind(&V4_IN_NAME, &text, MaskKind::Ip, counts, |found| Some(format!("{}{}.{}.{}.0/{V4_PREFIX}", &found[1], &found[2], &found[3], &found[4])))
}

fn mask_v4(text: &str, found: &Captures<'_>) -> Option<String> {
    let place = found.get(0)?;
    if !is_whole_v4(text, place.start(), place.end()) {
        return None;
    }
    // Rust refuses leading zeros in an address, log files don't.
    let octet = |number: usize| found[number].parse::<u8>().ok();
    let [a, b, c, d] = Ipv4Addr::new(octet(1)?, octet(2)?, octet(3)?, octet(4)?).octets();
    // `Chrome/120.0.0.0` and `0.0.0.0` say nothing about a person.
    let is_version = [b, c, d] == [0; 3];
    let is_done = d == 0 && found.get(5).is_some_and(|prefix| prefix.as_str().parse::<u8>().is_ok_and(|prefix| prefix <= V4_PREFIX));
    (!is_version && !is_done).then(|| format!("{a}.{b}.{c}.0/{V4_PREFIX}"))
}

/// `1.2.3.4.5` is a version or an object id. A dot at the end of a sentence is fine.
fn is_whole_v4(text: &str, start: usize, end: usize) -> bool {
    let is_digit = |letter: Option<char>| letter.is_some_and(|letter| letter.is_ascii_digit());
    let before = text[..start].strip_suffix('.').unwrap_or(&text[..start]);
    let after = text[end..].strip_prefix('.').unwrap_or(&text[end..]);
    !is_digit(before.chars().next_back()) && !is_digit(after.chars().next())
}

/// Addresses can follow each other without a gap, so the search goes on right behind each one.
fn v6(text: &str, counts: &mut Counts) -> String {
    let mut masked = String::with_capacity(text.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(found) = V6.find_at(text, at) {
        let Some((ip, length)) = longest_v6(found.as_str()) else {
            at = found.start() + 1;
            continue;
        };
        let address_end = found.start() + length;
        at = address_end + PREFIX.find(&text[address_end..]).map_or(0, |prefix| prefix.end());
        let shown = shorten(ip);
        if text[found.start()..at] != shown {
            masked += &text[copied..found.start()];
            masked += &shown;
            copied = at;
            counts.add(MaskKind::Ip);
        }
    }
    masked + &text[copied..]
}

/// The pattern also takes a colon behind the address. It matches ASCII only and at most 56 letters. `feed::add` is a
/// path in code: without a digit it is no address.
fn longest_v6(found: &str) -> Option<(Ipv6Addr, usize)> {
    let has_digit = |text: &str| text.contains(|letter: char| letter.is_ascii_digit());
    (2..=found.len()).rev().find_map(|end| found[..end].parse().ok().map(|ip| (ip, end))).filter(|(_, end)| has_digit(&found[..*end]))
}

fn shorten(ip: Ipv6Addr) -> String {
    let [a, b, c, ..] = ip.segments();
    format!("{}/{V6_PREFIX}", Ipv6Addr::new(a, b, c, 0, 0, 0, 0, 0))
}
