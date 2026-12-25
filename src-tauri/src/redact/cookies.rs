//! Cookies: all of a header or a list go, whatever stands between them.

use std::sync::LazyLock;

use regex::Regex;

use super::tokens::TOKEN;
use super::{Counts, pattern};
use crate::contracts::ipc::MaskKind;

/// Node shows the line break in front of a header as `\r\n`. Behind `'Cookie',` the value is the next text of a list.
static NAME: LazyLock<Regex> = LazyLock::new(|| {
    const FIELD: &str = r#"(?:\b|\\[nr])cookies?(?: header)?(?:\\*["'`]?\s*[:=]\s*|\\*["'`]\s*,\s*)"#;
    const OF_CURL: &str = r"\s(?:-b|--cookie)\s+";
    pattern(&format!(r#"(?i)(?:{FIELD}|{OF_CURL})(?:(\\*)(["'`]))?"#))
});
/// The next header, where the line breaks between them are gone
static NEXT_HEADER: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s[A-Za-z][A-Za-z-]*:\s"));
/// `expires=Wed, 21 Oct 2026 07:28:00 GMT`
static DATE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^, ?[0-9a-z: -]{10,24}?gmt"));
/// Another cookie, or more about this one. The word behind the sign can also be a name that shows what follows it.
static NEXT_COOKIE: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(?i)^(?:,[^\s"'`]|[;,]\s*(?:[^\s=;,"'`]+=|(?:httponly|secure|partitioned)\b))"#));
/// `theme=dark session=…`, where the `;` is missing
static NEXT_PAIR: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s[\w.$-]+=[^\s=]"));
/// So far away a `;` belongs to something else.
const LONGEST_VALUE: usize = 200;

pub fn cookies(text: &str, counts: &mut Counts) -> String {
    let mut masked = String::with_capacity(text.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(found) = NAME.captures_at(text, at) {
        let Some(start) = found.get(0).map(|whole| whole.end()) else { break };
        let length = match (found.get(1), found.get(2)) {
            (Some(slashes), Some(quote)) => up_to_quote(&text[start..], quote.as_str(), slashes.len()),
            _ => up_to_end(&text[start..]),
        };
        let value = &text[start..start + length];
        if value.starts_with(TOKEN) {
            at = start + TOKEN.len();
            continue;
        }
        at = start + length;
        // `Cookie: missing` is a message.
        if value.contains('=') {
            masked += &text[copied..start];
            masked += TOKEN;
            copied = at;
            counts.add(MaskKind::Token);
        }
    }
    masked + &text[copied..]
}

/// The end is the same quote with as many slashes in front of it.
fn up_to_quote(text: &str, quote: &str, slashes: usize) -> usize {
    let mut before = 0;
    for (at, letter) in text.char_indices() {
        if text[at..].starts_with(quote) && before == slashes {
            return at - slashes;
        }
        before = if letter == '\\' { before + 1 } else { 0 };
    }
    text.len()
}

/// Without quotes everything belongs to the cookies up to the last `;` or `,`, and then the cookie behind it.
fn up_to_end(text: &str) -> usize {
    let (mut depth, mut open_quote, mut previous) = (0_usize, None, ' ');
    let (mut end, mut is_behind_sign, mut date_end) = (None, true, 0);
    for (at, letter) in text.char_indices() {
        if at < date_end {
            continue;
        }
        if let Some(end) = end.filter(|end| at - end > LONGEST_VALUE) {
            return end;
        }
        match (letter, open_quote) {
            (_, Some(quote)) => open_quote = (letter != quote).then_some(quote),
            ('"' | '\'' | '`', None) if depth > 0 || previous == '=' => open_quote = Some(letter),
            // `O'Brien`
            ('"' | '\'' | '`', None) if text[at + 1..].starts_with(char::is_alphanumeric) && previous.is_alphanumeric() => {}
            ('"' | '\'' | '`', None) => return end.unwrap_or(at),
            ('{' | '[' | '(', None) => depth += 1,
            ('}' | ']' | ')', None) if depth > 0 => depth -= 1,
            (';' | ',', None) if depth == 0 => match DATE.find(&text[at..]) {
                Some(date) => (end, is_behind_sign, date_end) = (None, false, at + date.end()),
                None if NEXT_COOKIE.is_match(&text[at..]) => (end, is_behind_sign) = (None, true),
                None => end = Some(at),
            },
            (_, None) if letter.is_whitespace() && depth == 0 => {
                if !is_behind_sign && end.is_none() {
                    end = Some(at);
                }
                if end == Some(at) && NEXT_PAIR.is_match(&text[at..]) {
                    end = None;
                }
                if end.is_some() && NEXT_HEADER.is_match(&text[at..]) {
                    return end.unwrap_or(at);
                }
            }
            _ => is_behind_sign = false,
        }
        previous = letter;
    }
    end.unwrap_or(text.len())
}
