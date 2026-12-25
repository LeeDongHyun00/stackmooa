//! Tokens that show by their shape, webhook addresses, and the replacing itself.

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::{Counts, pattern};
use crate::contracts::ipc::MaskKind;

pub const TOKEN: &str = "[토큰]";

/// Whoever knows the address can write into the channel or start a deployment, and the secret is in its path.
/// The slashes can be escaped (`\/`) or encoded, also twice (`%252F`).
static WEBHOOK: LazyLock<Regex> = LazyLock::new(|| {
    const SLASH: &str = r"(?:\\*/|%(?:25)*2f)+";
    const START: &str = r"(?:https?(?::|%(?:25)*3a)(?:\\*/|%(?:25)*2f)+)?";
    const PORT: &str = r"\.?(?::[0-9]+)?";
    const REST: &str = r#"(?:\\+/|[!-~&&[^"'<>`\\]])+"#;
    let discord = format!(r"{START}(?:[a-z0-9-]+\.)*discord(?:app)?\.com{PORT}{SLASH}api{SLASH}(?:v[0-9]+{SLASH})?webhooks{SLASH}");
    let slack = format!(r"{START}hooks\.slack(?:-gov)?\.com{PORT}{SLASH}");
    let discord_path = format!(r"{SLASH}api{SLASH}(?:v[0-9]+{SLASH})?webhooks{SLASH}[0-9]{{5,}}{SLASH}");
    let deploy = format!(r"(?:{START}api\.vercel\.com{PORT})?{SLASH}v[0-9]+{SLASH}integrations{SLASH}deploy{SLASH}");
    let others = format!(r"{START}(?:(?:[a-z0-9-]+\.)*webhook\.office\.com|hooks\.zapier\.com){PORT}{SLASH}|{START}api\.telegram\.org{PORT}{SLASH}bot");
    pattern(&format!("(?i)({discord}|{slack}|{discord_path}|{deploy}|{others})({REST})"))
});

/// Its lines come before everything else: `PRIVATE_KEY=-----BEGIN …` would lose its first word to the name in front.
static PRIVATE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    const KIND: &str = "[A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----";
    pattern(&format!("-----BEGIN {KIND}.*?(?:-----END {KIND}|$)"))
});

/// No word boundary in front: whatever sticks to a token, it stays one.
static SHAPE: LazyLock<Regex> = LazyLock::new(|| {
    let shapes = [
        r"eyJ[A-Za-z0-9_-]{6,}(?:(?:\.|%2[Ee])[A-Za-z0-9_-]*)*",
        r"(?:sbp|sb_secret|sb_publishable|vcp|vci|vca|vcr|vck)_[A-Za-z0-9_-]{6,}",
        // Other services whose keys turn up in the logs of the same app.
        r"whsec_[A-Za-z0-9_+/=-]{6,}",
        r"(?:[srp]k_(?:live|test)|gh[pousr]|github_pat)_[A-Za-z0-9_]{6,}",
        r"\b(?:pi|seti|cs)_[A-Za-z0-9]{10,}_secret_[A-Za-z0-9]{6,}",
        r"\bsk-[A-Za-z0-9_-]{16,}",
        r"xox[a-z]-[A-Za-z0-9-]{6,}",
        r"AKIA[0-9A-Z]{16}",
        // Hashes of passwords. People take short ones, so whoever has the hash can guess.
        r"\$2[abxy]\$[0-9]{2}\$[./A-Za-z0-9]{8,}",
        r"(?:\$argon2[a-z]{0,2}|SCRAM-SHA-256)\$[A-Za-z0-9+/=$:,.-]{8,}",
    ];
    pattern(&shapes.join("|"))
});

pub fn webhooks(text: &str, counts: &mut Counts) -> String {
    replace(&WEBHOOK, text, counts, |found| {
        let rest = found.get(2).map_or(text.len(), |rest| rest.start());
        (!text[rest..].starts_with(TOKEN)).then(|| format!("{}{TOKEN}", &found[1]))
    })
}

pub fn private_keys(text: &str, counts: &mut Counts) -> String {
    replace(&PRIVATE_KEY, text, counts, |_| Some(TOKEN.to_owned()))
}

pub fn shapes(text: &str, counts: &mut Counts) -> String {
    replace(&SHAPE, text, counts, |_| Some(TOKEN.to_owned()))
}

/// Replaces and counts every match for which `mask` returns something.
pub fn replace(pattern: &Regex, text: &str, counts: &mut Counts, mask: impl Fn(&Captures<'_>) -> Option<String>) -> String {
    replace_kind(pattern, text, MaskKind::Token, counts, mask)
}

/// After a refused match the search goes on behind its first group and not behind all of it: a refused
/// `token: password:` must not hide the password that follows.
pub fn replace_kind(pattern: &Regex, text: &str, kind: MaskKind, counts: &mut Counts, mask: impl Fn(&Captures<'_>) -> Option<String>) -> String {
    let mut masked = String::with_capacity(text.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(found) = pattern.captures_at(text, at) {
        let Some(whole) = found.get(0).filter(|whole| !whole.is_empty()) else { break };
        let Some(shown) = mask(&found) else {
            let beginning = (1..found.len()).find_map(|number| found.get(number)).map(|group| group.end());
            at = beginning.filter(|end| *end > whole.start()).unwrap_or(whole.end());
            continue;
        };
        masked += &text[copied..whole.start()];
        masked += &shown;
        (copied, at) = (whole.end(), whole.end());
        counts.add(kind);
    }
    masked + &text[copied..]
}
