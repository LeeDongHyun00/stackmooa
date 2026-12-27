//! The projects a key can see

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::time::{Instant, timeout_at};

use super::calls::{self, Key, ask, collector, field};
use super::new_id;
use crate::contracts::collectors::Collector;
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{AppError, ProjectChoice};
use crate::net::{Answer, Failure, Net, Values};
use crate::redact::clean;

/// 20 of the first page and 100 of each other one
const MOST_PAGES: usize = 10;
const LONGEST_NAME: usize = 200;
const PAUSED: [&str; 2] = ["INACTIVE", "PAUSING"];
const GONE: &str = "REMOVED";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub provider: Provider,
    pub projects: Vec<Project>,
    /// False if there may be more.
    pub is_complete: bool,
    /// The permissions the provider said are missing when this key was checked
    pub missing: Vec<String>,
    /// The ones that were used without trouble then. All others are unknown.
    pub given: Vec<String>,
    /// The organization of the project they were tried with. In another one the same key may do more or less.
    pub tried_in: Option<String>,
}

/// `choice_id` is ours. The window never sees the one of the provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub choice_id: String,
    pub provider_id: String,
    pub name: String,
    pub region: Option<String>,
    pub organization: Option<String>,
    pub is_paused: bool,
}

impl List {
    /// This list instead of an older one of the same key. The window may still show the older one, so its projects keep their
    /// names. What the check found out about the key was not asked again, and a list that broke off takes no project away.
    pub fn instead_of(self, old: &Self) -> Self {
        let known = |project: &Project| old.projects.iter().find(|one| one.provider_id == project.provider_id);
        let named = |project: Project| Project { choice_id: known(&project).map_or_else(|| project.choice_id.clone(), |one| one.choice_id.clone()), ..project };
        let mut projects: Vec<Project> = self.projects.into_iter().map(named).collect();
        if !self.is_complete {
            let is_missing = |one: &&Project| projects.iter().all(|new| new.provider_id != one.provider_id);
            let missing: Vec<Project> = old.projects.iter().filter(is_missing).cloned().collect();
            projects.extend(missing);
        }
        Self { projects, is_complete: self.is_complete, ..old.clone() }
    }
}

impl Project {
    pub fn choice(&self) -> ProjectChoice {
        ProjectChoice { choice_id: self.choice_id.clone(), name: self.name.clone(), region: self.region.clone(), paused: self.is_paused }
    }
}

/// Why there is no list
#[derive(Debug)]
pub enum NoList {
    /// The provider answered that this key won't do.
    Refused { reason: StatusReason, missing: Vec<String> },
    /// Nothing is known about the key.
    Unheard(AppError),
}

impl From<AppError> for NoList {
    fn from(error: AppError) -> Self {
        Self::Unheard(error)
    }
}

/// `time` is for all pages together. When it is over, the list ends with what was read.
pub async fn list(net: &Arc<Net>, key: &Key, time: Duration) -> Result<List, NoList> {
    let end = Instant::now() + time;
    let first = collector(match key.provider {
        Provider::Supabase => "supabase.projects",
        Provider::Vercel => "vercel.projects",
    })?;
    let asked = timeout_at(end, ask(net, key, first, &Values::new(), None)).await;
    let Ok(asked) = asked else { return Err(calls::silence(net).await.into()) };
    let answer = asked.map_err(|failure| no_list(first, failure))?;
    let page = page(first, key.provider, &answer).ok_or_else(|| calls::no_answer(Some(StatusReason::FormatChanged)))?;
    let (missing, given) = (Vec::new(), Vec::new());
    let mut list = List { provider: key.provider, projects: Vec::new(), is_complete: page.is_whole, missing, given, tried_in: None };
    add(&mut list.projects, page.projects)?;
    follow(net, key, &mut list, page.next, end).await?;
    Ok(list)
}

fn no_list(collector: &Collector, failure: Failure) -> NoList {
    match failure {
        Failure::Failed(failed) if failed.reason == StatusReason::TokenInvalid => NoList::Refused { reason: failed.reason, missing: Vec::new() },
        Failure::Failed(failed) if calls::is_missing_permission(&failed) => NoList::Refused { reason: failed.reason, missing: collector.permissions.clone() },
        other => NoList::Unheard(calls::not_read(other)),
    }
}

/// Reads on until the provider says that this was all. Whatever stands in the way, what was read stays, and the list says that it is not whole.
async fn follow(net: &Arc<Net>, key: &Key, list: &mut List, mut next: Option<String>, end: Instant) -> Result<(), AppError> {
    let collector = collector("vercel.projects_next")?;
    let mut pages = 1;
    while let Some(from) = next.take() {
        let values = Values::from([("from".to_owned(), from)]);
        let asked = async { timeout_at(end, ask(net, key, collector, &values, None)).await.ok()?.ok() };
        let answer = if pages < MOST_PAGES { asked.await } else { None };
        let Some(page) = answer.and_then(|answer| page(collector, key.provider, &answer)) else {
            list.is_complete = false;
            return Ok(());
        };
        // Whoever gets the same page again would go round in circles.
        let has_new = add(&mut list.projects, page.projects)?;
        list.is_complete &= page.is_whole && (has_new || page.next.is_none());
        next = page.next.filter(|_| has_new);
        pages += 1;
    }
    Ok(())
}

struct Page {
    projects: Vec<Row>,
    next: Option<String>,
    /// Every row could be read, and it is clear whether there is another page.
    is_whole: bool,
}

struct Row {
    provider_id: String,
    name: String,
    region: Option<String>,
    organization: Option<String>,
    is_paused: bool,
}

/// None if this is no list at all.
fn page(collector: &Collector, provider: Provider, answer: &Answer) -> Option<Page> {
    let body: Value = serde_json::from_slice(&answer.body).ok()?;
    let rows = match provider {
        Provider::Supabase => body.as_array()?,
        Provider::Vercel => field(collector, &body, "rows")?.as_array()?,
    };
    let projects: Vec<Row> = rows.iter().filter(|row| status(collector, row) != Some(GONE)).filter_map(|row| read(collector, provider, row)).collect();
    let gone = rows.iter().filter(|row| status(collector, row) == Some(GONE)).count();
    let (next, is_clear) = if provider == Provider::Vercel { next_page(&body) } else { (None, true) };
    Some(Page { is_whole: is_clear && projects.len() + gone == rows.len(), projects, next })
}

/// Where the next page begins, and whether that was said at all
fn next_page(body: &Value) -> (Option<String>, bool) {
    match body.get("pagination").and_then(|pagination| pagination.get("next")) {
        Some(Value::Null) => (None, true),
        Some(Value::String(next)) => (Some(next.clone()), true),
        Some(Value::Number(next)) => (Some(next.to_string()), true),
        _ => (None, false),
    }
}

fn status<'a>(collector: &Collector, row: &'a Value) -> Option<&'a str> {
    field(collector, row, "status")?.as_str()
}

fn read(collector: &Collector, provider: Provider, row: &Value) -> Option<Row> {
    let text = |name: &str| field(collector, row, name).and_then(Value::as_str).filter(|text| !text.is_empty());
    let provider_id = text(if provider == Provider::Supabase { "ref" } else { "id" })?;
    let is_paused = status(collector, row).is_some_and(|status| PAUSED.contains(&status)) || row.get("paused") == Some(&Value::Bool(true));
    Some(Row {
        provider_id: provider_id.to_owned(),
        name: shown(text("name")?),
        region: text("region").map(shown),
        organization: text("organization").filter(|slug| slug.len() <= LONGEST_NAME).map(str::to_owned),
        is_paused,
    })
}

/// What the window may see of a text from outside
fn shown(text: &str) -> String {
    clean(text).chars().take(LONGEST_NAME).collect()
}

/// Whether there was a new one among them
fn add(projects: &mut Vec<Project>, rows: Vec<Row>) -> Result<bool, AppError> {
    let mut known: HashSet<String> = projects.iter().map(|project| project.provider_id.clone()).collect();
    let before = projects.len();
    for Row { provider_id, name, region, organization, is_paused } in rows {
        if known.insert(provider_id.clone()) {
            projects.push(Project { choice_id: new_id()?, provider_id, name, region, organization, is_paused });
        }
    }
    Ok(projects.len() > before)
}
