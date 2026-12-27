//! One question to a provider, with the definitions of the collector files

use std::sync::{Arc, OnceLock};

use secrecy::SecretString;
use serde_json::Value;

use crate::budget::Share;
use crate::contracts::collectors::{Collector, CollectorFile};
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{AppError, ErrorCode};
use crate::errors;
use crate::net::{Answer, Call, Caller, Failed, Failure, Net, Online, Refusal, Token, Values};

const OUTSIDE: &str = include_str!("../../../docs/stage1/collectors/external.json");
const FILES: [&str; 3] = [
    include_str!("../../../docs/stage1/collectors/supabase.json"),
    include_str!("../../../docs/stage1/collectors/supabase-logs.json"),
    include_str!("../../../docs/stage1/collectors/vercel.json"),
];

/// A key and whose limits it uses
#[derive(Clone)]
pub struct Key {
    pub provider: Provider,
    pub secret: SecretString,
    pub connection_id: String,
}

/// All that ask a provider with a key. A file this app was built with can always be read: a test looks.
pub fn collectors() -> &'static [Collector] {
    static ALL: OnceLock<Vec<Collector>> = OnceLock::new();
    ALL.get_or_init(|| FILES.into_iter().flat_map(read_file).collect())
}

/// The public pages on which Supabase tells about its own troubles. They are asked without a key.
pub fn status_pages() -> &'static [Collector] {
    static ALL: OnceLock<Vec<Collector>> = OnceLock::new();
    ALL.get_or_init(|| read_file(OUTSIDE).into_iter().filter(|one| one.id.starts_with("status.supabase")).collect())
}

fn read_file(text: &str) -> Vec<Collector> {
    let read = serde_json::from_str::<CollectorFile>(text).map(|file| file.collectors);
    read.map_err(|error| log::error!("a collector file can't be read: {error}")).unwrap_or_default()
}

pub fn collector(id: &str) -> Result<&'static Collector, AppError> {
    collectors().iter().chain(status_pages()).find(|one| one.id == id).ok_or_else(|| {
        log::error!("there is no collector {id}");
        errors::internal()
    })
}

/// `project` is our own id of the project the question is about.
pub async fn ask(net: &Arc<Net>, key: &Key, collector: &Collector, values: &Values, project: Option<&str>) -> Result<Answer, Failure> {
    send(net, key, &Call { collector, values, share: Share::Demand, span: None, next_run_ms: None }, project).await
}

pub async fn send(net: &Arc<Net>, key: &Key, call: &Call<'_>, project: Option<&str>) -> Result<Answer, Failure> {
    let token = match key.provider {
        Provider::Supabase => Token::Supabase(&key.secret),
        Provider::Vercel => Token::Vercel(&key.secret),
    };
    net.provider.get(call, Caller { connection: &key.connection_id, project }, token).await
}

/// The place `name` has in the answer, by the file. None if it is missing or null.
pub fn field<'a>(collector: &Collector, answer: &'a Value, name: &str) -> Option<&'a Value> {
    let path = collector.fields.as_ref()?.get(name)?;
    path.split('.').try_fold(answer, |value, step| value.get(step)).filter(|value| !value.is_null())
}

/// Whether the provider itself said that a permission is missing. It hides what a key may not see behind a 404 too, but a
/// project that was just deleted looks the same.
pub fn is_missing_permission(failed: &Failed) -> bool {
    failed.reason == StatusReason::MissingPermission && failed.status == Some(403)
}

/// Why nothing was heard, for the window. Who is to blame is only said if it is known.
pub fn not_read(failure: Failure) -> AppError {
    let failed = match failure {
        Failure::Refused(Refusal::BadToken) => return errors::say(ErrorCode::InvalidInput, "error.key_not_a_key", false),
        Failure::Refused(refusal) => {
            log::error!("nothing was asked: {refusal}");
            return errors::internal();
        }
        Failure::Failed(failed) => failed,
    };
    let reason = Some(failed.reason);
    match (failed.reason, failed.online) {
        (_, Online::No) => AppError { reason, ..network_down() },
        (StatusReason::RateLimited, _) => AppError { reason, ..errors::say(ErrorCode::RateLimited, "error.rate_limited", true) },
        // Nobody knows on which side it lies.
        (_, Online::Unknown) => no_answer(None),
        _ => no_answer(reason),
    }
}

/// Our own time was over before anybody answered. The tries were cut off, so nobody has looked yet whether there is internet.
pub async fn silence(net: &Net) -> AppError {
    match net.provider.is_online().await {
        Online::No => AppError { reason: Some(StatusReason::Timeout), ..network_down() },
        Online::Yes => no_answer(Some(StatusReason::Timeout)),
        Online::Unknown => no_answer(None),
    }
}

fn network_down() -> AppError {
    errors::say(ErrorCode::NetworkDown, "error.network_down", true)
}

pub fn no_answer(reason: Option<StatusReason>) -> AppError {
    AppError { reason, ..errors::say(ErrorCode::ReadFailed, "connect.no_answer", true) }
}
