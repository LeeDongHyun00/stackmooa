//! What people did with the service: which kind of act, on what, how often and when last.
//!
//! The question gives one row per kind and name, with its steps in a map. What came so far is remembered with the collector,
//! so names of tables stay in the records of this PC. They never get into a log line.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::answer::{column, moment, number};
use super::items::{Cells, MINUTE_MS};
use super::{Asked, Found, Unread};
use crate::contracts::ipc::LifeKind;
use crate::redact;

/// The limit in the SQL. So many rows mean that some may be missing.
const MOST_ROWS: usize = 200;
/// No answer of the server is longer.
const MOST_LINES: usize = 1000;
/// So many are remembered. A service has far fewer tables and functions.
const MOST_ACTS: usize = 500;
/// Stands for every name that could be an id or an address
const OTHER: &str = "(other)";
/// This name is written at every sign-in with a code by SMS, not only at the first one. So it is no new account.
const BY_PHONE: &str = "phone";
/// The longest name Postgres gives anything
const LONGEST_NAME: usize = 63;
const SIGNS_OF_NAMES: [char; 7] = ['-', '_', '[', ']', '\\', '^', '`'];
/// The names that don't come from the service itself
const OUR_NAMES: [&str; 7] = ["password", "anonymous", "passkey", "link_or_code", "provider", "by_admin", BY_PHONE];

const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
/// Longer than the longest day, the one on which the clocks go back
const CELLS_KEPT_MS: i64 = 30 * HOUR_MS;
/// Five older minutes become one cell. That keeps the records small.
const IN_MINUTES_MS: i64 = HOUR_MS;
/// So long it is remembered when something happened last.
const ACTS_KEPT_MS: i64 = 30 * DAY_MS;

/// So long the choice of the table to show stands.
const PICK_STANDS_MS: i64 = 3 * DAY_MS;
pub const STEP_MS: i64 = 5 * MINUTE_MS;
/// A table that is written in so many steps of a day is written by a clock and not by people: four of five.
const NEARLY_ALWAYS: usize = 230;
/// Fewer steps can fall together by chance.
const ENOUGH_STEPS: usize = 3;
/// A table that is written along with so many others keeps a log of them.
const SEVERAL: usize = 2;
const SIDE_WORDS: [&str; 14] =
    ["log", "logs", "event", "events", "audit", "audits", "session", "sessions", "counter", "counters", "cache", "job", "jobs", "queue"];

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Life {
    pub acts: Vec<Act>,
    /// Up to when some may be missing, because the list was as long as it can be or there was no room for all
    pub cut_to_ms: Option<i64>,
    /// The table the app shows, unless the person chose one
    pub pick: Option<Pick>,
}

/// What the question calls the kinds
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Saved,
    Changed,
    Removed,
    Called,
    SignIn,
    NewAccount,
    Upload,
}

impl Kind {
    /// None for calls of functions: one visit makes about a hundred of them, so nobody may see them as something people did.
    pub fn shown(self) -> Option<LifeKind> {
        match self {
            Self::Saved => Some(LifeKind::Saved),
            Self::Changed => Some(LifeKind::Changed),
            Self::Removed => Some(LifeKind::Removed),
            Self::Called => None,
            Self::SignIn => Some(LifeKind::SignIn),
            Self::NewAccount => Some(LifeKind::NewAccount),
            Self::Upload => Some(LifeKind::Upload),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Act {
    pub kind: Kind,
    pub name: String,
    /// How many since when. The cells are a minute or five long, and only those with something in them are here.
    pub cells: BTreeMap<i64, u32>,
    pub last_ms: i64,
    /// The most different signed-in persons one answer of the last day knew of, and when that was
    people: (u32, i64),
    /// When a person or a visitor was last among those who did it. A server with its own key is neither.
    by_people_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pick {
    pub name: String,
    at_ms: i64,
}

/// None if it was written in another shape. Then nothing is known of the time it was about either.
pub fn remembered(memory: &Value) -> Option<Life> {
    if memory.is_null() { Some(Life::default()) } else { serde_json::from_value(memory.clone()).ok() }
}

pub fn acts(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let cells = asked.cells.ok_or(Unread::Shape("cells"))?;
    let rows = answer.get("result").and_then(Value::as_array).ok_or(Unread::Shape("result"))?;
    if rows.len() > MOST_LINES {
        return Err(Unread::Shape("rows"));
    }
    let heard = rows.iter().map(|row| act_of(row, cells, asked.as_of_ms)).collect::<Result<Vec<_>, _>>()?;
    if !heard.is_empty() && heard.iter().all(|act| act.cells.is_empty()) {
        return Err(Unread::Elsewhere);
    }
    let heard = heard.into_iter().filter(|act| !act.cells.is_empty() && (act.kind, act.name.as_str()) != (Kind::NewAccount, BY_PHONE)).collect();
    let before = remembered(asked.memory).unwrap_or_default();
    let life = before.with(heard, cells, rows.len() >= MOST_ROWS).tidied(asked.as_of_ms, asked.open).picked(asked.is_whole, asked.as_of_ms);
    let memory = serde_json::to_value(life).map_err(|_| Unread::Shape("life"))?;
    Ok(Found { memory, ..Found::default() })
}

fn act_of(row: &Value, cells: Cells, as_of_ms: i64) -> Result<Act, Unread> {
    let kind = row.get("kind").and_then(|kind| Kind::deserialize(kind).ok()).ok_or(Unread::Shape("kind"))?;
    let raw = row.get("name").and_then(Value::as_str).ok_or(Unread::Shape("name"))?;
    let steps = row.get("cells").and_then(Value::as_object).ok_or(Unread::Shape("cells"))?;
    let steps = steps.iter().map(|(at, count)| Some((moment(Some(&Value::from(at.parse::<i64>().ok()?)))?, whole(number(Some(count))?))));
    let steps = steps.collect::<Option<Vec<_>>>().ok_or(Unread::Shape("cells"))?;
    let last_ms = moment(row.get("last")).ok_or(Unread::Shape("last"))?.min(as_of_ms);
    // The last one of all may be a server's. 0 stands for never.
    let by_people_ms = moment(row.get("people_last")).ok_or(Unread::Shape("people_last"))?;
    Ok(Act {
        kind,
        name: name_for(kind, raw).to_owned(),
        cells: steps.into_iter().filter(|(at, count)| *count > 0 && cells.index_of(*at).is_some()).collect(),
        last_ms,
        people: (whole(column(row, "people")?), last_ms),
        by_people_ms: (by_people_ms > 0).then_some(by_people_ms.min(last_ms)),
    })
}

/// A second lock behind the one in the question
fn name_for(kind: Kind, raw: &str) -> &str {
    let is_known = match kind {
        Kind::Upload => raw.is_empty(),
        Kind::SignIn | Kind::NewAccount => raw.is_empty() || OUR_NAMES.contains(&raw),
        Kind::Saved | Kind::Changed | Kind::Removed | Kind::Called => is_name(raw),
    };
    if is_known { raw } else { OTHER }
}

/// Whether this is the name of a table or a function and neither an id nor an address nor the number of a phone
pub fn is_name(text: &str) -> bool {
    let is_sign = |letter: char| letter == '\u{ff20}' || letter == '\u{fe6b}' || letter.is_ascii_punctuation() && !SIGNS_OF_NAMES.contains(&letter);
    let begins_well = text.chars().next().is_some_and(|first| !first.is_numeric() && !first.is_whitespace() && first != '-');
    let letters: Vec<char> = text.chars().collect();
    let has_long_number = letters.windows(6).any(|six| six.iter().all(|letter| letter.is_numeric()));
    let has_id = letters.windows(9).any(|nine| nine[8] == '-' && nine[..8].iter().all(char::is_ascii_hexdigit));
    // Signs that nobody sees could turn the text around on the screen.
    let is_visible = redact::clean(text) == text;
    is_visible && begins_well && letters.len() <= LONGEST_NAME && !text.contains(is_sign) && !has_long_number && !has_id && !has_number_in_parts(text)
}

/// `010-1234-5678`, or an id without its hyphens. A month like `2026_12` is neither.
fn has_number_in_parts(text: &str) -> bool {
    let is_phone = text
        .split(|letter: char| !letter.is_numeric() && !matches!(letter, '-' | '_' | ' '))
        .any(|part| part.chars().filter(|one| one.is_numeric()).count() > 6);
    let is_id = |part: &str| part.len() >= 16 && part.contains(|letter: char| letter.is_ascii_digit());
    is_phone || text.split(|letter: char| !letter.is_ascii_hexdigit()).any(is_id)
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "`number` lets no negative one through, and too large ones stop at the end")]
fn whole(number: f64) -> u32 {
    number.round() as u32
}

impl Life {
    /// What was asked about again counts anew. If the list was cut off, what isn't in it stays as it was.
    fn with(self, heard: Vec<Act>, cells: Cells, is_cut: bool) -> Self {
        let range = cells.from_ms..cells.to_ms();
        let is_heard = |act: &Act| heard.iter().any(|one| one.is_like(act));
        let old = self.acts.into_iter().map(|act| if is_cut && !is_heard(&act) { act } else { act.without(&range) }).collect::<Vec<_>>();
        let acts = heard.iter().fold(old, |all, act| match all.iter().position(|one| one.is_like(act)) {
            Some(at) => all.into_iter().enumerate().map(|(index, one)| if index == at { one.and(act) } else { one }).collect(),
            None => all.into_iter().chain([act.clone()]).collect(),
        });
        let cut_to_ms = if is_cut { self.cut_to_ms.max(Some(cells.to_ms())) } else { self.cut_to_ms };
        Self { acts, cut_to_ms, ..self }
    }

    fn tidied(self, now_ms: i64, open: &[(i64, i64)]) -> Self {
        let mut kept: Vec<Act> = self.acts.into_iter().filter(|act| now_ms - act.last_ms < ACTS_KEPT_MS).collect();
        // Calls are never shown, so they make room first.
        kept.sort_by_key(|act| (act.kind == Kind::Called, std::cmp::Reverse(act.last_ms)));
        // What there is no room for is missing from now on, and that has to be said.
        let dropped_to_ms = kept.iter().skip(MOST_ACTS).map(|act| act.last_ms + 1).max();
        let acts = kept.into_iter().take(MOST_ACTS).map(|act| act.folded(now_ms, open)).collect();
        Self { acts, cut_to_ms: self.cut_to_ms.max(dropped_to_ms), ..self }
    }

    /// Chooses the table to show, once a whole day is known. The choice stands for days, so the screen doesn't change its mind.
    fn picked(self, is_whole: bool, now_ms: i64) -> Self {
        let stands = self.pick.as_ref().is_some_and(|pick| (0..PICK_STANDS_MS).contains(&(now_ms - pick.at_ms)));
        if stands || !is_whole {
            return self;
        }
        let pick = best_table(&self.acts).map(|name| Pick { name: name.to_owned(), at_ms: now_ms }).or(self.pick);
        Self { pick, ..self }
    }
}

impl Act {
    fn is_like(&self, other: &Self) -> bool {
        self.kind == other.kind && self.name == other.name
    }

    fn without(self, range: &std::ops::Range<i64>) -> Self {
        Self { cells: self.cells.into_iter().filter(|(at, _)| !range.contains(at)).collect(), ..self }
    }

    /// Two rows of one answer can have the same name too, once both are called "other".
    fn and(self, more: &Self) -> Self {
        let cells = more.cells.iter().fold(self.cells, |mut all, (at, count)| {
            let sum: &mut u32 = all.entry(*at).or_default();
            *sum = sum.saturating_add(*count);
            all
        });
        let is_old = more.last_ms - self.people.1 >= DAY_MS;
        let people = if is_old || more.people.0 >= self.people.0 { more.people } else { self.people };
        Self { cells, last_ms: self.last_ms.max(more.last_ms), people, by_people_ms: self.by_people_ms.max(more.by_people_ms), ..self }
    }

    /// Five old minutes become one cell, unless one of them will be asked about again: a cell can't be replaced in part.
    fn folded(self, now_ms: i64, open: &[(i64, i64)]) -> Self {
        let step_of = |at: i64| {
            let step = at.div_euclid(STEP_MS) * STEP_MS;
            let is_done = step + STEP_MS <= now_ms - IN_MINUTES_MS && open.iter().all(|(from, to)| step + STEP_MS <= *from || *to <= step);
            if is_done { step } else { at }
        };
        let cells = self.cells.into_iter().filter(|(at, _)| now_ms - at < CELLS_KEPT_MS).fold(BTreeMap::new(), |mut all, (at, count)| {
            let sum: &mut u32 = all.entry(step_of(at)).or_default();
            *sum = sum.saturating_add(count);
            all
        });
        Self { cells, ..self }
    }

    /// Only a server with its own key did it today, and no person or visitor. If none was today, the day before the last one counts.
    pub fn is_by_server(&self, day_start: i64) -> bool {
        let since = if self.last_ms >= day_start { day_start } else { self.last_ms - DAY_MS };
        matches!(self.kind, Kind::Saved | Kind::Changed | Kind::Removed) && self.by_people_ms.is_none_or(|at| at < since)
    }

    fn steps(&self) -> BTreeSet<i64> {
        self.cells.keys().map(|at| at.div_euclid(STEP_MS)).collect()
    }
}

/// The table most different people save into, and of two the one that was used last. Counting would only find counters.
fn best_table(acts: &[Act]) -> Option<&str> {
    let tables: Vec<(&Act, BTreeSet<i64>)> = acts.iter().filter(|act| act.kind == Kind::Saved).map(|act| (act, act.steps())).collect();
    let is_for_people = |(act, steps): &&(&Act, BTreeSet<i64>)| {
        let is_with =
            |other: &BTreeSet<i64>| other.len() >= ENOUGH_STEPS && other.len() < steps.len() && other.intersection(steps).count() * 5 >= other.len() * 4;
        let is_log = tables.iter().filter(|(_, other)| is_with(other)).count() >= SEVERAL;
        !steps.is_empty() && act.by_people_ms.is_some() && act.name != OTHER && steps.len() < NEARLY_ALWAYS && !is_log && !is_side_table(&act.name)
    };
    let best = tables.iter().filter(is_for_people).max_by_key(|(act, _)| (act.people.0, act.last_ms, std::cmp::Reverse(&act.name)));
    best.map(|(act, _)| act.name.as_str())
}

/// Whether the name says that something else is noted here than what a person made: `order_events`, `auditLog`
fn is_side_table(name: &str) -> bool {
    let spaced: String = name.chars().flat_map(|letter| [letter.is_uppercase().then_some(' '), Some(letter)]).flatten().collect();
    spaced.to_lowercase().split(|letter: char| !letter.is_alphanumeric()).any(|word| SIDE_WORDS.contains(&word))
}
