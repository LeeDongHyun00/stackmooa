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

/// The start of an address, up to the slashes
static SCHEME: LazyLock<Regex> = LazyLock::new(|| pattern(r"([A-Za-z][A-Za-z0-9+.-]*)?:(?:\\*/){2}"));
/// `user:password@`. People don't encode their passwords, so it can hold `#`, `?`, `/`, `@` and even up to six spaces. The last `@`
/// of the word ends it. A quote inside goes on with something that can't stand behind the end of a text.
static PASSWORD: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"^([^\s"'<>`/:?#]*):({WITH_SIGNS}*|(?:[^\s"'<>`]+ ){{1,6}}[^\s"'<>`]*)@"#)));
const WITH_SIGNS: &str = r#"(?:[^\s"'`]|["'`]+[^\s"'`,:;)}\]>])"#;
/// `user:password` where the line was cut off before the host
static HALF: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"^([^\s"'<>`/:?#@]*:)([^\s"'<>`/@]{WITH_SIGNS}*)"#)));
/// The same with `:`, `/` and `@` encoded, also twice
static ENCODED: LazyLock<Regex> = LazyLock::new(|| {
    const COLON: &str = "%(?:25)*3a";
    const NAME: &str = r#"(?:[^\s"'<>`&%/?]|%(?:25)*(?:[014-9a-f][0-9a-f]|2[01246-9a-e]|3[0-9b-e]))*"#;
    pattern(&format!(r#"(?i)([a-z][a-z0-9+.-]*)({COLON}(?:%(?:25)*2f){{2}})({NAME}{COLON}[^\s"'<>`&]*?)(%(?:25)*40)"#))
});
static ENCODED_PORT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)3a[0-9]{1,5}%"));
/// How Go writes it: `app:password@tcp(db:3306)/main`
static OF_GO: LazyLock<Regex> = LazyLock::new(|| pattern(r#"([^\s"'`:/=,\[\]]+:[^\s:]\S*)(@(?:(?:tcp[46]?|udp|unix)?\(|/\w))"#));
/// `token@`
static USER: LazyLock<Regex> = LazyLock::new(|| pattern(r#"^([^\s"'<>`/:@?#]+)@"#));
/// `http://localhost:3000/@kim` has a port there, not a password.
static PORT: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[0-9]{1,5}(?:[^0-9A-Za-z!$%^&*_~+=@-]|$)"));
/// Addresses that people write with a name and a password
static WITH_LOGIN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)^(?:postgres(?:ql)?|mysql|mariadb|mongodb|rediss?|valkeys?|amqps?|smtps?|s?ftps?|mqtts?|nats|clickhouse|mssql|sqlserver)(?:\+\w+)?$")
});

const ADDRESS: &str = r#"[a-zA-Z][a-zA-Z0-9+.-]*:(?:\\*/){2}[^\s"'<>`?#]*"#;
/// `#jwt_session_error` is a place in a document.
const FRAGMENT: &str = "#[A-Za-z_-]*[0-9=&%/?+~!$@*]";
const PATH: &str = r#"[^\s"'<>`?#]*/[^\s"'<>`?#]*"#;
const PARAMETER: &str = r"[\w.%\[\]-]+=";

/// What follows `?` or `#`. Sign-in links carry the token after `#`. Between quotes it ends at the quote, even with
/// spaces in it, otherwise at the next space.
/// Without a scheme, `#` counts only with a value behind it: `owner/repo#12` is no address.
static QUERIES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let between = |quote: char| {
        let start = format!(r"{ADDRESS}(?:\?|{FRAGMENT})|{PATH}(?:\?[^\s{quote}]|#[^\s{quote}]*=)|[^\s{quote}?#]*\?{PARAMETER}");
        pattern(&format!(r"({quote}(?:{start}))(?:[^{quote}]|{quote}[()\[\]]*[\w&%=])*?(\\*{quote}[()\[\]]*(?:$|[^\w&%=()\[\]]))"))
    };
    let open = pattern(&format!(r#"({ADDRESS}(?:\?|{FRAGMENT})|{PATH}(?:\?[\p{{L}}0-9_%.~&=\[{{$-]|#[^\s=]*=)|\?{PARAMETER})\S*"#));
    vec![between('"'), between('\''), between('`'), open]
});
/// An encoded question mark, as in `/login%3Fcode%3Dab12`
static ENCODED_QUERY: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"((?:{ADDRESS}|{PATH}?))%(?:25)*3[Ff][^\s"'<>`]+"#)));
/// `code=…&state=…` without its address, or only the end of it.
static PARAMETERS: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"(?:{PARAMETER}[^\s&"'<>`]*)?(?:&(?:amp;)?{PARAMETER}[^\s&"'<>`]*)+"#)));

/// `status=500&retry=1` is no secret.
static HARMLESS: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:&?(?:amp;)?[a-z_]+=(?:[0-9]{0,5}|true|false|null))+$"));

/// The name can mix scripts (`홍길동kim@…`). First comes the ASCII host, so that a Korean ending (`a@b.com으로`) stays.
static EMAILS: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    const USER: &str = r"[\p{L}\p{M}\p{N}_%+][\p{L}\p{M}\p{N}._%+'’-]*";
    const AT: &str = r"(?:@|＠|%(?:25)*40|\\u0040|&#0*64;|&#x40;)";
    const DOMAIN: &str = r"((?:[A-Za-z0-9-]+\.)+[A-Za-z][A-Za-z0-9-]*[A-Za-z0-9])";
    [pattern(&format!(r"{USER}{AT}{DOMAIN}")), pattern(&format!(r"{USER}{AT}((?:[\p{{L}}\p{{N}}-]+\.)+\p{{L}}[\p{{L}}\p{{N}}-]+)"))]
});
/// `logo@2x.png` and `react@18.2.0-canary.1`
static NO_DOMAIN: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[0-9]+(?:x\.|\.[0-9]+\.)"));

static V4: LazyLock<Regex> = LazyLock::new(|| {
    const DOT: &str = r"(?:\.|%(?:25)*2[Ee])";
    const OCTET: &str = "([0-9]{1,3})";
    pattern(&format!(r"{OCTET}{DOT}{OCTET}{DOT}{OCTET}{DOT}{OCTET}"))
});
/// The names of machines at Amazon and of lines at a provider
static V4_IN_NAME: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\b(ip-)([0-9]{1,3})-([0-9]{1,3})-([0-9]{1,3})-[0-9]{1,3}\b|\b()([0-9]{1,3})-([0-9]{1,3})-([0-9]{1,3})-[0-9]{1,3}\b(\.[a-z])"));
/// Only public addresses and those of a local network are in use. Both start with four digits, so times and
/// `std::a1::b2` don't get in the way.
static V6: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)(?:[23][0-9a-f]|f[c-e])[0-9a-f]{2}(?::[0-9a-f]{0,4}){2,8}(?:(?:\.[0-9]{1,3}){3})?"));
static V6_ENCODED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)(?:[23][0-9a-f]|f[c-e])[0-9a-f]{2}(?:%(?:25)*3a[0-9a-f]{0,4}){2,8}"));
static ENCODED_COLON: LazyLock<Regex> = LazyLock::new(|| pattern(r"%(?:25)*3[Aa]"));
static PREFIX: LazyLock<Regex> = LazyLock::new(|| pattern(r"^/([0-9]{1,3})"));
/// `PostgreSQL 15.1.0.147`. `postgres 203.0.113.77` is a machine.
static VERSION: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?:\b[vV]|\b[vV]ersion:?[ =]|\bPostgreSQL[ /])$"));

/// An address never reaches over the start of the next one, so the port of one and the password of another are not
/// taken together.
pub fn passwords(text: &str, counts: &mut Counts) -> String {
    let mut masked = String::with_capacity(text.len());
    let mut copied = 0;
    let mut schemes = SCHEME.captures_iter(text).peekable();
    while let Some(scheme) = schemes.next() {
        let Some(start) = scheme.get(0).map(|whole| whole.end()) else { break };
        let end = schemes.peek().and_then(|next| next.get(0)).map_or(text.len(), |next| next.start().max(start));
        if let Some((hidden, shown)) = login(scheme.get(1).map_or("", |name| name.as_str()), &text[start..end]) {
            masked += &text[copied..start];
            masked += &shown;
            copied = start + hidden;
            counts.add(MaskKind::Token);
        }
    }
    let text = masked + &text[copied..];
    let text = replace(&ENCODED, &text, counts, |found| {
        let is_port = !WITH_LOGIN.is_match(&found[1]) && ENCODED_PORT.is_match(&found[3]);
        (!is_port).then(|| format!("{}{}{TOKEN}{}", &found[1], &found[2], &found[4]))
    });
    replace(&OF_GO, &text, counts, |found| Some(format!("{TOKEN}{}", &found[2])))
}

/// The length of the name and password at the start, and what to show for them
fn login(scheme: &str, address: &str) -> Option<(usize, String)> {
    if let Some(found) = PASSWORD.captures(address)
        && !is_port(scheme, &found[1], &found[2])
    {
        return Some((found[0].len(), format!("{TOKEN}@")));
    }
    if let Some(found) = USER.captures(address) {
        return (&found[1] != TOKEN).then(|| (found[0].len(), format!("{TOKEN}@")));
    }
    let found = HALF.captures(address).filter(|found| WITH_LOGIN.is_match(scheme) && !PORT.is_match(&found[2]) && !found[2].starts_with(TOKEN))?;
    Some((found[0].len(), format!("{}{TOKEN}", &found[1])))
}

/// `host:3000/@kim` or `name:12345#x@host`? Before a space a number is a port. Otherwise it depends on what people
/// write into such an address.
fn is_port(scheme: &str, name: &str, rest: &str) -> bool {
    if !PORT.is_match(rest) {
        return false;
    }
    let is_host = name.contains('.') || name == "localhost";
    rest.contains(' ') || is_host && !WITH_LOGIN.is_match(scheme)
}

pub fn queries(text: &str, counts: &mut Counts) -> String {
    let text = QUERIES.iter().fold(text.to_owned(), |text, query| {
        replace_kind(query, &text, MaskKind::UrlQuery, counts, |found| {
            let end = found.get(2).map_or("", |end| end.as_str());
            found[1].find(['?', '#']).map(|at| format!("{}{end}", &found[1][..at]))
        })
    });
    let text = replace_kind(&ENCODED_QUERY, &text, MaskKind::UrlQuery, counts, |found| Some(found[1].to_owned()));
    replace_kind(&PARAMETERS, &text, MaskKind::UrlQuery, counts, |found| (!HARMLESS.is_match(&found[0])).then(String::new))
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
    let text = without_old_prefix(text);
    replace_kind(&V4_IN_NAME, &text, MaskKind::Ip, counts, |found| {
        let part = |number| found.get(number).map_or("", |part| part.as_str());
        let [front, a, b, c] = if found.get(1).is_some() { [1, 2, 3, 4].map(part) } else { [5, 6, 7, 8].map(part) };
        Some(format!("{front}{a}.{b}.{c}.0/{V4_PREFIX}{}", part(9)))
    })
}

fn mask_v4(text: &str, found: &Captures<'_>) -> Option<String> {
    let place = found.get(0)?;
    if !is_whole_v4(text, place.start(), place.end()) {
        return None;
    }
    // Rust refuses leading zeros in an address, log files don't.
    let octet = |number: usize| found[number].parse::<u8>().ok();
    let [a, b, c, d] = Ipv4Addr::new(octet(1)?, octet(2)?, octet(3)?, octet(4)?).octets();
    // `Chrome/120.0.0.0`, `0.0.0.0` and the PC itself say nothing about a person.
    let is_nobody = [b, c, d] == [0; 3] || a == 127;
    let is_done = d == 0 && prefix_behind(&text[place.end()..]).is_some_and(|prefix| prefix <= V4_PREFIX);
    let is_version = a < HIGHEST_VERSION && VERSION.is_match(&text[..place.start()]);
    (!is_nobody && !is_done && !is_version).then(|| format!("{a}.{b}.{c}.0/{V4_PREFIX}{OLD_PREFIX}"))
}

const HIGHEST_VERSION: u8 = 40;

/// Marks the place where the address had a prefix of its own. It can't be in the text: `clean` takes it out.
const OLD_PREFIX: char = '\0';

/// `203.0.113.77/32` becomes `203.0.113.0/24`, but `203.0.113.77/12/orders` keeps its path.
fn without_old_prefix(text: String) -> String {
    let mut parts = text.split(OLD_PREFIX);
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |text, part| {
        let end = PREFIX.find(part).map_or(0, |prefix| prefix.end());
        let mut next = part[end..].chars();
        let is_path = match next.next() {
            Some('.') => next.next().is_some_and(char::is_alphanumeric),
            Some(letter) => letter.is_alphanumeric() || "/_-".contains(letter),
            None => false,
        };
        text + if is_path { part } else { &part[end..] }
    })
}

/// The prefix right behind an address. In `/2024` there is none.
fn prefix_behind(text: &str) -> Option<u8> {
    let prefix = PREFIX.captures(text)?;
    let is_whole = !text[prefix[0].len()..].starts_with(|letter: char| letter.is_ascii_alphanumeric());
    is_whole.then(|| prefix[1].parse().ok()).flatten()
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
            at = found.end();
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
