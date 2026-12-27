//! Masks what must not be stored or sent (docs/stage1/05-security.md, chapter 4).
//!
//! It works with patterns, so it can't find every secret. That is why raw log lines leave this computer only
//! when the person has picked them and seen the preview.
//! The app log has its own, coarser masking in `logs.rs`.

mod address;
mod clean;
mod cookies;
mod ids;
mod named;
mod phones;
mod random;
#[cfg(test)]
mod tests;
mod tokens;

pub use clean::clean;

use std::fmt;

use regex::Regex;

use crate::contracts::ipc::{MaskCount, MaskKind};

/// The database refuses longer lines (`log_sample.line`).
pub const MAX_CHARS: usize = 2_000;
/// What is read of a line at most, so that no line keeps the app busy.
const MAX_INPUT: usize = 10 * MAX_CHARS;
/// Masking or cutting can make a new shape, for example the first half of a long number. Two rounds are usual.
const MAX_ROUNDS: usize = 20;
const MASKS: [&str; 5] = [tokens::TOKEN, address::EMAIL, ids::PROJECT, ids::ID, phones::PHONE];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Store,
    /// To an AI, the clipboard or a file for an issue. Known projects appear under their alias.
    Send,
}

/// A project of the person. `alias` is the app's own name for it (`r1`, `r2`).
#[derive(Debug, Clone, Copy)]
pub struct KnownProject<'a> {
    pub provider_id: &'a str,
    pub alias: &'a str,
}

/// Text that went through [`redact`]. There is no other way to make one, so whoever asks for this type can't be
/// handed raw text by mistake.
///
/// ```compile_fail,E0423
/// let raw = stackmooa_lib::redact::Redacted("raw text".to_owned());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redacted(String);

impl Redacted {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Redacted {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// `masked` says how many of each kind were hidden, for the preview. It also counts what was cut off afterwards.
/// Kinds that didn't occur are left out. `is_cut`: the end is missing, and nothing was counted there that was never read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Masked {
    pub text: Redacted,
    pub masked: Vec<MaskCount>,
    pub is_cut: bool,
}

/// One line at a time: line breaks become spaces, and what is longer than [`MAX_CHARS`] is cut after masking.
pub fn redact(text: &str, purpose: Purpose, projects: &[KnownProject<'_>]) -> Masked {
    let whole = clean::clean(text);
    let length = whole.len();
    let Some(text) = clean::shorten(whole) else { return Masked { is_cut: true, ..hidden(Counts::default()) } };
    let is_shortened = text.len() < length;
    let masked = settle(text, |text, counts| mask(text, purpose, projects, counts));
    Masked { is_cut: is_shortened || masked.is_cut, ..masked }
}

/// Masks until nothing changes any more.
fn settle(mut text: String, mask: impl Fn(&str, &mut Counts) -> String) -> Masked {
    let (mut counts, mut is_cut) = (Counts::default(), false);
    for _ in 0..MAX_ROUNDS {
        let mut found = counts.clone();
        let masked = mask(&text, &mut found);
        let next = clean::cut(&masked);
        is_cut |= next.len() < masked.len();
        if next == text {
            return Masked { text: Redacted(text), masked: counts.0, is_cut };
        }
        (text, counts) = (next.to_owned(), found);
    }
    hidden(counts)
}

/// Nobody knows what is in this line.
fn hidden(mut counts: Counts) -> Masked {
    counts.add(MaskKind::Token);
    Masked { text: Redacted(tokens::TOKEN.to_owned()), masked: counts.0, is_cut: false }
}

/// The order matters. Private keys and webhooks go first as a whole. A query could take the `@host` of a password or the name of a
/// secret or a project with it, so it comes after them. Shapes with a name go before "long and random". Phone numbers
/// go last, because base64 can contain `+` and digits.
fn mask(text: &str, purpose: Purpose, projects: &[KnownProject<'_>], counts: &mut Counts) -> String {
    let text = tokens::private_keys(text, counts);
    let text = tokens::webhooks(&text, counts);
    let text = address::passwords(&text, counts);
    let text = named::named(&text, counts);
    let text = tokens::shapes(&text, counts);
    let text = ids::known_projects(&text, purpose, projects, counts);
    let text = ids::other_projects(&text, counts);
    let text = address::queries(&text, counts);
    let text = address::emails(&text, counts);
    let text = address::ips(&text, counts);
    let text = ids::in_paths(&text, counts);
    let text = random::long_and_random(&text, counts);
    phones::phones(&text, counts)
}

#[derive(Debug, Clone, Default)]
struct Counts(Vec<MaskCount>);

impl Counts {
    fn add(&mut self, kind: MaskKind) {
        match self.0.iter_mut().find(|count| count.kind == kind) {
            Some(count) => count.count = count.count.saturating_add(1),
            None => self.0.push(MaskCount { kind, count: 1 }),
        }
    }
}

/// All patterns are constants, and a test builds each of them. Going on without one would let secrets through.
/// `\b` looks at ASCII only: `키token` has an edge in the middle, and with Unicode a Korean line takes ten times as long.
fn pattern(text: &str) -> Regex {
    Regex::new(&text.replace(r"\b", r"(?-u:\b)")).unwrap_or_else(|error| panic!("a pattern is broken: {error}"))
}

/// A letter or digit on either side means that the match is only a piece of something else.
fn stands_alone(text: &str, start: usize, end: usize) -> bool {
    let is_part = |letter: Option<char>| letter.is_some_and(|letter| letter.is_ascii_alphanumeric());
    !is_part(text[..start].chars().next_back()) && !is_part(text[end..].chars().next())
}
