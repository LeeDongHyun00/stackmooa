//! Trying out a key: which projects it sees, what it may read, and when it runs out

use std::sync::Arc;
use std::time::Duration;

use secrecy::{ExposeSecret, SecretString};
use serde_json::Value;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout, timeout_at};

use super::calls::{self, Key, ask, collector, field};
use super::projects::{self, List, NoList, Project};
use super::{Checked, Connections, locked, new_id};
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{AppError, ConnectionCheck, ErrorCode};
use crate::errors;
use crate::net::{Failure, Net, Values};
use crate::secrets::{Refused, Secret};
use crate::store::{Store, iso};

/// One small question for every permission, the way the collectors ask it later. `supabase.projects` was asked before.
pub const PROBES: [&str; 9] = [
    "supabase.project",
    "supabase.organization",
    "supabase.usage_recent",
    "supabase.metrics",
    "supabase.disk",
    "supabase.readonly",
    "supabase.advisors",
    "supabase.functions",
    "supabase.backups",
];
/// How the keys of a provider begin. The other one never gets to see them. A key without such a beginning is asked with.
const SUPABASE_KEYS: [&str; 1] = ["sbp_"];
const VERCEL_KEYS: [&str; 5] = ["vcp_", "vci_", "vca_", "vcr_", "vck_"];
/// Supabase keys whose owner chose what they may do. All others may do everything.
const SCOPED: &str = "sbp_fc";

/// What a key may read, by the names on the page where it was made
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Permissions {
    pub missing: Vec<String>,
    pub given: Vec<String>,
    /// Neither given nor missing, as far as anybody knows
    pub unknown: Vec<String>,
    /// The provider no longer takes this key at all.
    pub is_refused: bool,
}

impl Connections {
    pub async fn check(&self, store: &Arc<Store>, provider: Provider, pasted: SecretString, now_ms: i64) -> Result<ConnectionCheck, AppError> {
        let secret = Secret::accept(&pasted).map_err(not_taken)?;
        drop(pasted);
        if belongs_to_other(provider, secret.value().expose_secret()) {
            return Err(errors::say(ErrorCode::WrongProvider, "error.wrong_provider", false));
        }
        let can_write = provider == Provider::Vercel || !secret.value().expose_secret().starts_with(SCOPED);
        let net = self.way_out(store)?.net;
        let key = Key { provider, secret: secret.value().clone(), connection_id: new_id()? };
        let blank = ConnectionCheck {
            check_id: None,
            provider,
            ok: false,
            reason: None,
            missing_permissions: Vec::new(),
            unchecked_permissions: Vec::new(),
            can_write,
            projects: Vec::new(),
            all_projects: false,
            expires_at: None,
        };
        let mut list = match projects::list(&net, &key, self.times.list).await {
            Ok(list) => list,
            Err(NoList::Refused { reason, missing }) => return Ok(ConnectionCheck { reason: Some(reason), missing_permissions: missing, ..blank }),
            Err(NoList::Unheard(error)) => return Err(error),
        };
        let permissions = permissions(&net, &key, PROBES.to_vec(), chosen_for_trying(&list), self.times.permissions).await?;
        let expires_ms = expiry(&net, &key, self.times.permissions).await;
        list.missing.clone_from(&permissions.missing);
        list.given = permissions.given;
        list.tried_in = chosen_for_trying(&list).and_then(|project| project.organization.clone());
        let check_id = self.held.hold(provider, secret, now_ms)?;
        let answer = ConnectionCheck {
            check_id: Some(check_id.clone()),
            ok: true,
            missing_permissions: permissions.missing,
            unchecked_permissions: permissions.unknown,
            projects: list.projects.iter().map(Project::choice).collect(),
            all_projects: list.is_complete,
            expires_at: expires_ms.map(iso).transpose()?,
            ..blank
        };
        locked(&self.checked).insert(check_id, Checked { connection_id: key.connection_id, list, expires_ms });
        Ok(answer)
    }
}

fn not_taken(refused: Refused) -> AppError {
    let key = match refused {
        Refused::Empty => "error.key_empty",
        Refused::TooLong => "error.key_too_long",
        Refused::NotAKey => "error.key_not_a_key",
        Refused::ServiceRole => "error.key_service_role",
        Refused::SecretKey => "error.key_secret",
    };
    errors::say(ErrorCode::InvalidInput, key, false)
}

fn belongs_to_other(provider: Provider, key: &str) -> bool {
    let foreign: &[&str] = if provider == Provider::Supabase { &VERCEL_KEYS } else { &SUPABASE_KEYS };
    // Not only at the start: `VERCEL_TOKEN=vcp_…` copied from a settings file is the same key.
    foreign.iter().any(|start| key.contains(start))
}

/// A project that sleeps answers differently, so one that is awake goes first.
fn chosen_for_trying(list: &List) -> Option<&Project> {
    list.projects.iter().find(|project| !project.is_paused).or(list.projects.first())
}

/// What a project has to say for the places in the paths. One without its organization can't be asked about that.
pub fn values_of(provider_id: &str, organization: Option<&str>) -> Values {
    let organization = organization.map(|slug| ("organization".to_owned(), slug.to_owned()));
    std::iter::once(("ref".to_owned(), provider_id.to_owned())).chain(organization).collect()
}

/// Asks all at once. What has not answered when the time is over stays unknown. Vercel has no permissions to choose.
async fn permissions(net: &Arc<Net>, key: &Key, probes: Vec<&str>, project: Option<&Project>, time: Duration) -> Result<Permissions, AppError> {
    if key.provider == Provider::Vercel {
        return Ok(Permissions::default());
    }
    let asked = project.map(|project| (project.choice_id.as_str(), values_of(&project.provider_id, project.organization.as_deref())));
    try_out(net, key, probes, asked, time).await
}

/// `project` is our id of it and what the paths need.
pub async fn try_out(net: &Arc<Net>, key: &Key, probes: Vec<&str>, project: Option<(&str, Values)>, time: Duration) -> Result<Permissions, AppError> {
    let mut answers = JoinSet::new();
    let mut wanted = Vec::new();
    for id in probes {
        let collector = collector(id)?;
        wanted.extend(&collector.permissions);
        let Some((project, values)) = project.clone() else { continue };
        let (net, key, project) = (Arc::clone(net), key.clone(), project.to_owned());
        answers.spawn(async move { (collector, ask(&net, &key, collector, &values, Some(&project)).await) });
    }
    let end = Instant::now() + time;
    let (mut given, mut missing, mut is_refused) = (Vec::new(), Vec::new(), false);
    while let Ok(Some(answer)) = timeout_at(end, answers.join_next()).await {
        match answer {
            Ok((collector, Ok(_))) => given.extend(&collector.permissions),
            Ok((collector, Err(Failure::Failed(failed)))) if calls::is_missing_permission(&failed) => missing.extend(&collector.permissions),
            Ok((_, Err(Failure::Failed(failed)))) => is_refused |= failed.reason == StatusReason::TokenInvalid,
            _ => {}
        }
    }
    // A key that opened anything is a good key.
    let is_refused = is_refused && given.is_empty() && missing.is_empty();
    let names = |of: &dyn Fn(&&&String) -> bool| wanted.iter().filter(of).map(|name| (*name).clone()).collect();
    // A permission two questions need is only given if none of them said otherwise.
    Ok(Permissions {
        missing: names(&|name| missing.contains(name)),
        given: names(&|name| given.contains(name) && !missing.contains(name)),
        unknown: names(&|name| !missing.contains(name) && !given.contains(name)),
        is_refused,
    })
}

/// Only Vercel tells, and not to every key. That it doesn't says nothing about the key: the projects were read with it.
async fn expiry(net: &Arc<Net>, key: &Key, time: Duration) -> Option<i64> {
    if key.provider != Provider::Vercel {
        return None;
    }
    let collector = collector("vercel.token").ok()?;
    let answer = timeout(time, ask(net, key, collector, &Values::new(), None)).await.ok()?.ok()?;
    let body: Value = serde_json::from_slice(&answer.body).ok()?;
    let at = field(collector, &body, "expiresAt")?;
    // The documents show it as a number in one place and as text in another.
    at.as_i64().or_else(|| at.as_str()?.parse().ok()).filter(|at| *at > 0 && iso(*at).is_ok())
}
