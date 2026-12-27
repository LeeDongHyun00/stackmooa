//! What the answers of a provider mean, in the messages of the contract. Nothing here asks, stores or judges.
//!
//! Four things look alike and are not: a provider that says "nothing happened" (a zero), an answer in another shape
//! (`Unread::Shape`), a list that was cut off (`Unread::Cut`), and a cell nobody can know yet (it is left out).

mod answer;
mod gateway;
mod house;
mod items;
mod lists;
mod logs;
mod metrics;
mod own;
mod stats;
mod status;
#[cfg(test)]
mod tests;
mod usage;
mod vercel;

use serde_json::Value;

use crate::contracts::collectors::Collector;
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::{IngestItem, Provider};

pub use house::days_left;
pub use items::Cells;
pub use own::OwnChecks;
pub use stats::has_failures;
pub use vercel::{about, has_no_functions as has_no_vercel_functions};

/// What a parser has to know besides the answer
pub struct Asked<'a> {
    pub collector: &'a Collector,
    pub provider: Provider,
    /// The short name the app gave the project: r2
    pub alias: &'a str,
    /// The provider's id of the project. It never gets into an item.
    pub provider_id: &'a str,
    /// The region the project runs in, once it is known
    pub region: Option<&'a str>,
    /// When the answer came, on the clock of this PC
    pub as_of_ms: i64,
    /// The cells a question about a stretch of time was about
    pub cells: Option<Cells>,
    /// The whole look-back was read without a gap, so whoever is not in it was not there.
    pub is_whole: bool,
    /// The requests the app itself made
    pub own: &'a OwnChecks,
    /// What this collector remembers from the last time. Null at the beginning.
    pub memory: &'a Value,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Found {
    pub items: Vec<IngestItem>,
    /// To be remembered until the next time
    pub memory: Value,
    /// What another collector needs for its path: the Edge Functions of a list, or the deployment that is live. These are ids
    /// of the provider, so they are never stored.
    pub ids: Vec<String>,
    /// There is nothing to watch here, and why.
    pub absent: Option<StatusReason>,
    /// Something that was there is missing, and only a second look can tell whether it is gone.
    pub is_doubtful: bool,
}

impl Found {
    fn of(items: Vec<IngestItem>) -> Self {
        Self { items, ..Self::default() }
    }
}

/// An answer that came and says nothing. None of these is a zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// The answer has another shape. The name of the part, never its content.
    Shape(&'static str),
    /// The provider answered 200 and wrote an error into it.
    Error,
    /// The list was cut off at its limit. What is missing is not known.
    Cut,
    /// There are rows, but none about the time that was asked for.
    Elsewhere,
    /// The project is not in a list that was read to its end.
    NotListed,
}

/// Reads one answer with the parser the collector file names.
pub fn read(asked: &Asked<'_>, body: &[u8]) -> Result<Found, Unread> {
    match asked.collector.parser.as_str() {
        "supabase_projects" => house::projects(asked, &answer::json(body)?),
        "supabase_project" => house::project(asked, &answer::json(body)?),
        "supabase_health" => house::health(asked, &answer::json(body)?),
        "supabase_organization" => house::organization(asked, &answer::json(body)?),
        "supabase_disk" => house::disk(asked, &answer::json(body)?),
        "supabase_readonly" => house::read_only(asked, &answer::json(body)?),
        "supabase_backups" => lists::backups(asked, &answer::json(body)?),
        "supabase_advisors" => lists::advisors(asked, &answer::json(body)?),
        "supabase_functions" => lists::functions(asked, &answer::json(body)?),
        "supabase_usage_counts" => usage::counts(asked, &answer::json(body)?),
        "prometheus_text" => metrics::scrape(asked, body),
        "logs_edge" => gateway::requests(asked, &answer::json(body)?),
        "logs_db_errors" => logs::db_errors(asked, &answer::json(body)?),
        "logs_auth" => logs::sign_ins(asked, &answer::json(body)?),
        "logs_repeats" => logs::repeats(asked, &answer::json(body)?),
        "logs_functions" => logs::boot_errors(asked, &answer::json(body)?),
        "vercel_project" => vercel::project(asked, &answer::json(body)?),
        "vercel_domains" => vercel::domains(asked, &answer::json(body)?),
        "vercel_deployments" => vercel::deployments(asked, &answer::json(body)?),
        "vercel_deployment_detail" => vercel::functions(asked, &answer::json(body)?),
        "statuspage_incidents" => status::incidents(asked, &answer::json(body)?),
        "statuspage_components" => status::components(asked, &answer::json(body)?),
        _ => Err(Unread::Shape("parser")),
    }
}

/// The statistics of all Edge Functions are one place, so they are read together or not at all.
pub fn read_stats(asked: &Asked<'_>, bodies: &[Vec<u8>]) -> Result<Found, Unread> {
    let answers = bodies.iter().map(|body| answer::json(body)).collect::<Result<Vec<_>, _>>()?;
    stats::functions(asked, &answers)
}

/// Whether the last list of Edge Functions was empty. False if there was no list yet.
pub fn has_no_functions(memory: &Value) -> bool {
    memory.get(lists::SEEN).and_then(Value::as_object).is_some_and(serde_json::Map::is_empty)
}
