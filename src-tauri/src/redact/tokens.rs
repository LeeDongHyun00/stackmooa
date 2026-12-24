use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::{Counts, pattern};
use crate::contracts::ipc::MaskKind;

pub const TOKEN: &str = "[토큰]";
/// Mixed letters and digits: this long with separators, or this long without. The same limits as in `logs.rs`.
const LONG: usize = 32;
const LONG_RUN: usize = 20;

/// Whoever knows the address can write into the channel, and the secret is in its path.
/// The slashes can be escaped (`\/`) or encoded, also twice (`%252F`).
static WEBHOOK: LazyLock<Regex> = LazyLock::new(|| {
    const SLASH: &str = r"(?:\\*/|%(?:25)*2f)+";
    const START: &str = r"(?:https?(?::|%(?:25)*3a)(?:\\*/|%(?:25)*2f)+)?";
    const PORT: &str = r"\.?(?::[0-9]+)?";
    const REST: &str = r#"(?:\\+/|[!-~&&[^"'<>`\\]])*"#;
    let discord = format!(r"{START}(?:[a-z0-9-]+\.)*discord(?:app)?\.com{PORT}{SLASH}api{SLASH}(?:v[0-9]+{SLASH})?webhooks{SLASH}");
    let slack = format!(r"{START}hooks\.slack(?:-gov)?\.com{PORT}{SLASH}");
    let only_the_path = format!(r"{SLASH}api{SLASH}(?:v[0-9]+{SLASH})?webhooks{SLASH}[0-9]{{5,}}{SLASH}");
    pattern(&format!("(?i)(?:{discord}|{slack}|{only_the_path}){REST}"))
});

/// `Authorization: Bearer …` in all its spellings, and `Bearer …` alone.
static HEADER: LazyLock<Regex> = LazyLock::new(|| {
    const SCHEME: &str = r"(?:bearer|basic|token|digest)(?:\s+|%20|\+)";
    const VALUE: &str = "[A-Za-z0-9._~+/=%-]+";
    const FIELD: &str = r#"authorization\\*["'`]?\s*[:=]\s*\\*["'`]?"#;
    pattern(&format!(r"(?i)({FIELD}{SCHEME})({VALUE})|({FIELD}|\b(?:bearer|basic)(?:\s+|%20|\+))({VALUE})"))
});

const PASSWORD: &str = "(?:password|passwd|pwd|passphrase)";
const NAME: &str = "(?:password|passwd|pwd|passphrase|secret|token|api[_-]?key|(?:access|private|secret|service|role|anon|signing|encryption)[_-]?key)(?:_?(?:hash|base|confirmation|confirm|again|new|old|[0-9]))?";

/// `"password":"…"`, `password: '…'`, `password => "…"` and `PASSWORD '…'`. Escaped quotes don't end the value,
/// and a value without an end goes to the end of the line.
static QUOTED: LazyLock<Regex> = LazyLock::new(|| {
    let value =
        [r#""(?:\\.|[^"\\])*(?:"|\\?$)"#, r"'(?:\\.|[^'\\])*(?:'|\\?$)", r"`(?:\\.|[^`\\])*(?:`|\\?$)", r#"\\+"(?:\\{2,}"?|\\[^"\\]|[^"\\])*(?:\\"|"|\\?$)"#]
            .join("|");
    pattern(&format!(r#"(?i)({NAME}\\*["'`]?\s*(?:=>|={{1,3}}|:|%3D)\s*|{PASSWORD}\s+)({value})"#))
});

/// How Postgres names the values of a key: `Key (email, password)=(…)`.
static IN_KEY: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?i)({NAME}[^()=]{{0,80}}\)+=\()(.*?)(\)(?:[^\w)]|$)|$)")));

/// A list or an object behind the name of a secret. A pattern can't find its end, so [`nested`] looks for it.
static NESTED: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"(?i){NAME}(\\*)["'`]?\s*(?::|=>?)\s*[\[{{]"#)));

/// `password=…` up to the next space, `&` or quote.
static ASSIGNED: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"(?i)({NAME}(?:=>|={{1,3}}|%3D))((?:[^\s&"=>]|"\w)(?:[^\s&"]|"\w)*)"#)));

/// A number in JSON.
static BARE: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"(?i)({NAME}\\*["'`]\s*:\s*)([^\s,}}\]"'`\\\[{{][^\s,}}\]]*)"#)));

/// `password: hunter2` and `password = hunter2`. Here an ordinary sentence can follow too.
static LOOSE: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"(?i)({NAME}\s?([:=])\s*)([^\s&"'`=>][^\s&"'`]*)(\s*$)?"#)));

/// No word boundary in front: whatever sticks to a token, it stays one.
static SHAPE: LazyLock<Regex> = LazyLock::new(|| {
    let shapes = [
        r"-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|$)",
        r"eyJ[A-Za-z0-9_-]{6,}(?:(?:\.|%2[Ee])[A-Za-z0-9_-]*)*",
        r"(?:sbp|sb_secret|sb_publishable|vcp|vci|vca|vcr|vck)_[A-Za-z0-9_-]{6,}",
        // Other services whose keys turn up in the logs of the same app.
        r"(?:[srp]k_(?:live|test)|whsec|gh[pousr]|github_pat)_[A-Za-z0-9_]{6,}",
        r"\bsk-[A-Za-z0-9_-]{16,}",
        r"xox[a-z]-[A-Za-z0-9-]{6,}",
        r"AKIA[0-9A-Z]{16}",
    ];
    pattern(&shapes.join("|"))
});

/// A full stop at the end belongs to the sentence.
static WORD: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9_.-]{19,}[A-Za-z0-9_-]"));
/// Ordinary base64 also uses `+`, `/` and `=`.
static BASE64: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9+/]{20,}={0,2}"));

pub fn webhooks(text: &str, counts: &mut Counts) -> String {
    replace(&WEBHOOK, text, counts, |_| Some(TOKEN.to_owned()))
}

/// Masks a whole list or object, however deep it goes.
fn nested(text: &str, counts: &mut Counts) -> String {
    let mut masked = String::with_capacity(text.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(found) = NESTED.captures_at(text, at) {
        let (Some(whole), Some(slashes)) = (found.get(0), found.get(1)) else { break };
        let start = whole.end() - 1;
        at = start + end_of_value(&text[start..], slashes.len());
        if &text[start..at] != TOKEN {
            masked += &text[copied..start];
            masked += TOKEN;
            copied = at;
            counts.add(MaskKind::Token);
        }
    }
    masked + &text[copied..]
}

/// Where the bracket at the start is closed again, or the end of the text. In JSON inside JSON a quote has `slashes`
/// in front of it (1, 3, 7 …); with more of them it belongs to the text between the quotes.
fn end_of_value(text: &str, slashes: usize) -> usize {
    let (mut depth, mut open_quote, mut slashes_before) = (0_usize, None, 0);
    for (at, letter) in text.char_indices() {
        let is_edge = slashes_before % (2 * (slashes + 1)) == slashes;
        slashes_before = if letter == '\\' { slashes_before + 1 } else { 0 };
        match (letter, open_quote) {
            ('"' | '\'' | '`', None) => open_quote = Some(letter),
            (_, Some(quote)) if letter == quote && is_edge => open_quote = None,
            ('[' | '{', None) => depth += 1,
            (']' | '}', None) => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return at + letter.len_utf8();
        }
    }
    text.len()
}

pub fn named(text: &str, counts: &mut Counts) -> String {
    let text = nested(text, counts);
    let text = replace(&HEADER, &text, counts, |found| {
        if let (Some(before), Some(_)) = (found.get(1), found.get(2)) {
            return Some(format!("{}{TOKEN}", before.as_str()));
        }
        looks_made_up(&found[4]).then(|| format!("{}{TOKEN}", &found[3]))
    });
    let text = replace(&QUOTED, &text, counts, |found| {
        let quoted = &found[2];
        let start = quoted.find(['"', '\'', '`'])? + 1;
        let quote = &quoted[..start];
        let (value, end) = quoted[start..].strip_suffix(quote).map_or((&quoted[start..], ""), |value| (value, quote));
        (!value.is_empty() && value != TOKEN).then(|| format!("{}{quote}{TOKEN}{end}", &found[1]))
    });
    let text = replace(&IN_KEY, &text, counts, mask_second);
    let text = replace(&ASSIGNED, &text, counts, mask_second);
    let text = replace(&BARE, &text, counts, |found| if matches!(&found[2], "null" | "true" | "false") { None } else { mask_second(found) });
    replace(&LOOSE, &text, counts, |found| {
        let value = found[3].trim_end_matches([',', ';', '.', ')', '}', ']']);
        let is_whole_rest = &found[2] == "=" && (found.get(4).is_some() || found[3].ends_with([',', ';']));
        let is_secret = !value.is_empty() && !found[3].starts_with(TOKEN) && (is_whole_rest || looks_made_up(value));
        is_secret.then(|| format!("{}{TOKEN}{}{}", &found[1], &found[3][value.len()..], found.get(4).map_or("", |end| end.as_str())))
    })
}

fn mask_second(found: &Captures<'_>) -> Option<String> {
    let value = &found[2];
    let rest = found.get(3).map_or("", |rest| rest.as_str());
    (!value.is_empty() && value != TOKEN).then(|| format!("{}{TOKEN}{rest}", &found[1]))
}

pub fn shapes(text: &str, counts: &mut Counts) -> String {
    replace(&SHAPE, text, counts, |_| Some(TOKEN.to_owned()))
}

pub fn long_and_random(text: &str, counts: &mut Counts) -> String {
    let text = replace(&BASE64, text, counts, |found| is_base64(&found[0]).then(|| TOKEN.to_owned()));
    replace(&WORD, &text, counts, |found| {
        let word = &found[0];
        let has_run = word.split(['_', '-', '.']).any(|run| run.len() >= LONG_RUN && is_mixed(run));
        (has_run || word.len() >= LONG && is_mixed(word) && !is_name(word)).then(|| TOKEN.to_owned())
    })
}

/// "Bearer of bad news", "basic JavaScript" and "Token: expired" are ordinary words. A key has digits, signs,
/// capitals all over or no end.
fn looks_made_up(value: &str) -> bool {
    const SHORTEST: usize = 6;
    const CAPITALS: usize = 2;
    let has_sign = value.contains(['~', '+', '=', '%', '!', '@', '#', '$', '^', '*']);
    let has_digit = value.contains(|letter: char| letter.is_ascii_digit());
    let capitals = value.as_bytes().windows(2).filter(|pair| pair[0].is_ascii_lowercase() && pair[1].is_ascii_uppercase()).count();
    let is_call = value.contains(['(', '[']);
    value.len() >= SHORTEST && (has_digit || has_sign || capitals >= CAPITALS && !is_call)
        || value.len() >= LONG_RUN && !value.contains(['_', '-', '.', '(', '['])
}

fn is_mixed(text: &str) -> bool {
    text.contains(|letter: char| letter.is_ascii_digit()) && text.contains(|letter: char| letter.is_ascii_alphabetic())
}

/// `user_profiles_2024_backup_archive_v2` is long and mixed too. In a name every part is a word, a number or a word with a number.
fn is_name(word: &str) -> bool {
    word.split(['_', '-', '.']).all(|part| {
        let letters = part.trim_end_matches(|letter: char| letter.is_ascii_digit());
        let rest = letters.get(1..).unwrap_or_default();
        letters.chars().all(|letter| letter.is_ascii_alphabetic())
            && (rest.chars().all(|letter| letter.is_ascii_lowercase()) || letters.chars().all(|letter| letter.is_ascii_uppercase()))
    })
}

/// A path has the same letters. Only what no path has counts here: `+` or `=` at the end.
fn is_base64(text: &str) -> bool {
    let has_sign = text.contains('+') || text.ends_with('=');
    let has_capital = text.contains(|letter: char| letter.is_ascii_uppercase());
    let has_small = text.contains(|letter: char| letter.is_ascii_lowercase());
    has_sign && has_capital && has_small && is_mixed(text)
}

/// Replaces and counts every match for which `mask` returns something.
pub fn replace(pattern: &Regex, text: &str, counts: &mut Counts, mask: impl Fn(&Captures<'_>) -> Option<String>) -> String {
    replace_kind(pattern, text, MaskKind::Token, counts, mask)
}

pub fn replace_kind(pattern: &Regex, text: &str, kind: MaskKind, counts: &mut Counts, mask: impl Fn(&Captures<'_>) -> Option<String>) -> String {
    let masked = pattern.replace_all(text, |found: &Captures<'_>| {
        let Some(shown) = mask(found) else { return found[0].to_owned() };
        counts.add(kind);
        shown
    });
    masked.into_owned()
}
