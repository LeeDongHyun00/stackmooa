//! What people did with the service today. `life_today` answers with it, and a demo carries it in `expected.life`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::common::{IsoTime, StatusReason};

/// - saved: a request that put new rows into a table. One request can save many rows, so these are saves and not rows.
/// - changed, removed: a request to change or remove rows. The log doesn't tell whether it met any, so nobody may say that something
///   is gone.
/// - sign_in: name is password, anonymous, passkey, link_or_code or provider. A token that is renewed is no sign-in.
/// - new_account: name is empty, or by_admin. Accounts that begin with a code by SMS can't be told from sign-ins and are missing.
/// - upload: a file. name is empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LifeKind {
    Saved,
    Changed,
    Removed,
    SignIn,
    NewAccount,
    Upload,
}

/// So many in the five minutes from `at` on. A step without any is not in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LifeStep {
    pub at: IsoTime,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LifeAct {
    pub kind: LifeKind,
    /// The name of the table. "(other)" stands for names that looked like an id or an address.
    pub name: String,
    /// How many today, as far as it was read (`readTo`). null if none was seen but not all of today is known.
    pub count: Option<u32>,
    /// The last one that was seen in the last thirty days, also if it was before today
    pub last_at: IsoTime,
    /// Everything after `lastAt` was read, as far as `readTo`, so there was no later one. If false, there may be: the PC was off
    /// for longer than a day, the log could not be read, or the list was too long. Then nobody may say that this was the last one.
    pub is_last_known: bool,
    /// Today, or on the day before `lastAt` if none was today, only a server with its own key wrote here, and no person or visitor.
    /// Nobody may call that something people did.
    pub is_by_server: bool,
    pub steps: Vec<LifeStep>,
}

/// What can be said about saving today. Never "0 saved" by itself.
///
/// - seen: `acts` says into which tables.
/// - only_changes: no save through the data API, but rows were changed or removed. `callsFunctions`: functions in the database were
///   called too, and those may have saved something. Then nobody may say that nothing new was saved.
/// - only_functions: which table they write to is not known, nor whether they save anything.
/// - written_elsewhere: rows were written, but not through the data API. By whom is not known: it can be a job.
/// - none_seen: none was seen through the data API. `counterFrom`: since when the counter of the database stood still too.
/// - unknown: the question failed, was not asked yet, or not all of today was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum SavesToday {
    /// `acts` says into which tables.
    Seen,
    /// No save was seen, but rows were changed or removed.
    OnlyChanges { calls_functions: bool },
    /// The code calls functions in the database. Which table they write to is not known, nor whether they save anything. How many calls
    /// there were is not told: one visit makes about a hundred.
    OnlyFunctions,
    /// The counter of the database rose while the log showed nothing that can move it: no act, no call and no refreshed token.
    /// So something was written, but not through the data API. Nobody knows whether it was a person: it can be
    /// a job, or a code for a sign-in that was sent and not used.
    WrittenElsewhere { last_at: IsoTime },
    /// None was seen through the data API. `counterFrom`: since when the counter of the database stood still too. Before that
    /// it may have risen, for example because somebody signed in. null if that isn't known.
    NoneSeen { counter_from: Option<IsoTime> },
    /// The question failed, was not asked yet, or not all of today was read.
    Unknown { reason: StatusReason },
}

/// The table to show
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LifeTable {
    pub name: String,
    /// Chosen by the person (`savesTable` in the settings of the service) and not by the app
    pub is_chosen: bool,
}

/// What people did with the service today. "Today" begins at midnight of this PC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SignsOfLife {
    pub day_start: IsoTime,
    /// Up to when the log was read. null if never
    pub read_to: Option<IsoTime>,
    /// Everything from the beginning of the day to `readTo` was read.
    pub is_whole: bool,
    /// The list was as long as it can be, so some names are missing today.
    pub some_missing: bool,
    pub saves: SavesToday,
    pub acts: Vec<LifeAct>,
    /// null if there is none to choose
    pub table: Option<LifeTable>,
}
