//! Ids of projects and ids in paths.

use std::cmp::Reverse;
use std::sync::LazyLock;

use regex::Regex;

use super::random::is_name;
use super::tokens::replace_kind;
use super::{Counts, KnownProject, Purpose, pattern, stands_alone};
use crate::contracts::ipc::MaskKind;

pub const PROJECT: &str = "[프로젝트]";
pub const ID: &str = "[id]";

/// Twenty small letters alone can be a word ("internationalization"), so the place has to say that it is a project.
static SUPABASE: LazyLock<Regex> = LazyLock::new(|| {
    const HOST: &str = r"([a-z0-9]{20})(\.(?:[a-z0-9-]+\.)*supabase\.(?:co|com|in|net|red)\b)";
    const NAME: &str = r"project(?:[_-]?(?:ref|id))?|(?:\b|_)ref|supabase[_-]?(?:ref|id)|tenant(?:[_-]?id)?|external[_-]?id|identifier";
    const FIELD: &str =
        r#"\\*["'`]?\s*(?:=>|[:=])\s*\\*["'`]?|["'`]id\\*["'`]\s*:\s*\\*["'`]|--project-ref\s+|\b(?:project|tenant|ref)(?: (?:ref|id))?\s+\\*["'`]?"#;
    pattern(&format!(r"(?i){HOST}|(\bprojects?/|\bpostgres\.|(?:{NAME}){FIELD}|\bsb-|\bdb-)([a-z]{{20}})\b"))
});
static VERCEL: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?:prj|dpl|team)_([A-Za-z0-9]{8,})"));
static UUID: LazyLock<Regex> = LazyLock::new(|| pattern(r"[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}"));
/// Four digits are often a year.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| pattern(r"/[0-9]{5,}"));

/// The longest id first, so that none is taken for a piece of another.
pub fn known_projects(text: &str, purpose: Purpose, projects: &[KnownProject<'_>], counts: &mut Counts) -> String {
    let mut known: Vec<_> = projects.iter().filter(|project| !project.provider_id.is_empty()).collect();
    known.sort_by_key(|project| Reverse(project.provider_id.len()));
    known.into_iter().fold(text.to_owned(), |text, project| {
        let shown = if purpose == Purpose::Send { project.alias } else { PROJECT };
        let mut rest = 0;
        let mut masked = String::with_capacity(text.len());
        for (at, id) in text.match_indices(project.provider_id) {
            if stands_alone(&text, at, at + id.len()) {
                masked += &text[rest..at];
                masked += shown;
                rest = at + id.len();
                counts.add(MaskKind::ProjectId);
            }
        }
        masked + &text[rest..]
    })
}

pub fn other_projects(text: &str, counts: &mut Counts) -> String {
    let text = replace_kind(&SUPABASE, text, MaskKind::ProjectId, counts, |found| {
        let part = |number| found.get(number).map_or("", |part: regex::Match<'_>| part.as_str());
        Some(format!("{}{PROJECT}{}", part(3), part(2)))
    });
    replace_kind(&VERCEL, &text, MaskKind::ProjectId, counts, |found| {
        let goes_on = found.get(0).is_some_and(|whole| text[whole.end()..].starts_with('_'));
        (!is_table_name(&found[1], goes_on)).then(|| PROJECT.to_owned())
    })
}

/// `team_permissions` is a table, and `dpl_base64encode` a function. An id has no words in it.
fn is_table_name(rest: &str, goes_on: bool) -> bool {
    const SHORTEST_ID: usize = 20;
    rest.len() < SHORTEST_ID && (goes_on || is_name(rest))
}

pub fn in_paths(text: &str, counts: &mut Counts) -> String {
    let text = replace_kind(&UUID, text, MaskKind::PathId, counts, |found| {
        let place = found.get(0)?;
        stands_alone(text, place.start(), place.end()).then(|| ID.to_owned())
    });
    replace_kind(&NUMBER, &text, MaskKind::PathId, counts, |found| {
        let place = found.get(0)?;
        let is_whole = !text[place.end()..].starts_with(|letter: char| letter.is_ascii_alphanumeric() || letter == '_' || letter == '-');
        (is_whole && !is_ratio(&text, place.start())).then(|| format!("/{ID}"))
    })
}

/// `10000/20000` says how many of how many. In an address the digits before the slash belong to a longer word.
fn is_ratio(text: &str, slash: usize) -> bool {
    const LONGEST: usize = 24;
    let is_part = |letter: &char| letter.is_ascii_digit() || ",/".contains(*letter);
    let number: Vec<char> = text[..slash].chars().rev().take(LONGEST).take_while(is_part).collect();
    let is_word = text[..slash].chars().rev().nth(number.len()).is_none_or(|letter| letter.is_whitespace() || "\"'(`".contains(letter));
    is_word && number.last().is_some_and(char::is_ascii_digit)
}
