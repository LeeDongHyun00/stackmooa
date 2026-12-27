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
/// How the keys of a provider begin. The other one never gets to see them.
const SUPABASE_KEYS: [&str; 1] = ["sbp_"];
const VERCEL_KEYS: [&str; 5] = ["vcp_", "vci_", "vca_", "vcr_", "vck_"];
/// The ones that open the API. The others are for renewing a sign-in and for the AI gateway.
const VERCEL_TOKENS: [&str; 3] = ["vcp_", "vci_", "vca_"];
/// Older tokens of Vercel have no beginning, only this many letters and digits.
const VERCEL_PLAIN: usize = 24;
/// After the beginning. No token is known to have fewer, and a short word with the right beginning is none.
const FEWEST_LETTERS: usize = 20;
/// Supabase keys whose owner chose what they may do begin so. The older ones may do everything.
const SCOPED: &str = "sbp_fc";
/// What Supabase's own tool puts between the beginning and the rest of an older key
const OLDER_KINDS: [&str; 2] = ["oauth_", "v0_"];
const OLDER_DIGITS: usize = 40;

/// What a key may read, by the names on the page where it was made
#[derive(Debug, Default)]
pub struct Permissions {
    pub missing: Vec<String>,
    pub given: Vec<String>,
    /// Neither given nor missing, as far as anybody knows
    pub unknown: Vec<String>,
    /// The provider no longer takes this key at all.
    pub is_refused: bool,
    /// How many questions got an answer that says something about the key
    pub heard: usize,
    /// Why one of the others got none. Without a failure the time was over.
    pub failure: Option<Failure>,
}

impl Connections {
    pub async fn check(&self, store: &Arc<Store>, provider: Provider, pasted: SecretString, now_ms: i64) -> Result<ConnectionCheck, AppError> {
        let began = Instant::now();
        let secret = Secret::accept(&pasted).map_err(not_taken)?;
        drop(pasted);
        if belongs_to_other(provider, secret.value().expose_secret()) {
            return Err(errors::say(ErrorCode::WrongProvider, "error.wrong_provider", false));
        }
        if !has_shape_of(provider, secret.value().expose_secret()) {
            let key = if provider == Provider::Supabase { "error.key_not_supabase" } else { "error.key_not_vercel" };
            return Err(errors::say(ErrorCode::InvalidInput, key, false));
        }
        let can_write = provider == Provider::Vercel || may_do_everything(secret.value().expose_secret());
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
        // The ten minutes begin when the answer is there, however long it took.
        let took_ms = i64::try_from(began.elapsed().as_millis()).unwrap_or(0);
        let check_id = self.held.hold(provider, secret, now_ms.saturating_add(took_ms))?;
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

/// Whether this can be a token of the provider at all. A password or the address of a database never leaves the PC.
/// Only a password of exactly 24 letters and digits can't be told from an older token of Vercel.
fn has_shape_of(provider: Provider, key: &str) -> bool {
    let is_letters = |rest: &str| rest.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    let begins = |starts: &[&str]| starts.iter().filter_map(|start| key.strip_prefix(start)).any(|rest| rest.len() >= FEWEST_LETTERS && is_letters(rest));
    match provider {
        Provider::Supabase => begins(&SUPABASE_KEYS),
        Provider::Vercel => begins(&VERCEL_TOKENS) || key.len() == VERCEL_PLAIN && key.bytes().all(|byte| byte.is_ascii_alphanumeric()),
    }
}

/// An older Supabase key can begin like a scoped one by chance. Whatever can be an older one counts as one.
fn may_do_everything(key: &str) -> bool {
    let rest = key.strip_prefix(SUPABASE_KEYS[0]).unwrap_or(key);
    let digits = OLDER_KINDS.iter().find_map(|kind| rest.strip_prefix(kind)).unwrap_or(rest);
    let is_older = digits.len() == OLDER_DIGITS && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_older || !key.starts_with(SCOPED)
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
    let (mut given, mut missing, mut is_refused, mut heard, mut failure) = (Vec::new(), Vec::new(), false, 0, None);
    while let Ok(Some(answer)) = timeout_at(end, answers.join_next()).await {
        match answer {
            Ok((collector, Ok(_))) => {
                heard += 1;
                given.extend(&collector.permissions);
            }
            Ok((collector, Err(Failure::Failed(failed)))) if calls::is_missing_permission(&failed) => {
                heard += 1;
                missing.extend(&collector.permissions);
            }
            Ok((_, Err(Failure::Failed(failed)))) if failed.reason == StatusReason::TokenInvalid => is_refused = true,
            Ok((_, Err(other))) => failure = failure.or(Some(other)),
            Err(error) => log::error!("a question ended early: {error}"),
        }
    }
    // A key that opened anything is a good key.
    let is_refused = is_refused && heard == 0;
    let names = |of: &dyn Fn(&&&String) -> bool| wanted.iter().filter(of).map(|name| (*name).clone()).collect();
    // A permission two questions need is only given if none of them said otherwise.
    Ok(Permissions {
        missing: names(&|name| missing.contains(name)),
        given: names(&|name| given.contains(name) && !missing.contains(name)),
        unknown: names(&|name| !missing.contains(name) && !given.contains(name)),
        is_refused,
        heard,
        failure,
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
