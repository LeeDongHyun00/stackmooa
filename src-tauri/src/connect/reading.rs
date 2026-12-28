//! What the collecting asks with a stored key. The key itself never leaves this folder.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use super::Connections;
use super::calls::send;
use super::check::values_of;
use crate::budget::{Clock, Share};
use crate::contracts::collectors::{Collector, CollectorAuth};
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{AppError, ConnectionStatus};
use crate::net::{Call, Failure, Net, Online, Span, Values};
use crate::store::{Store, StoredConnection, StoredProject};

/// How often a question on its way looks whether its key still counts
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// One look of a collector. With more than one of `each` the same is asked for all of them, and only all answers are an answer.
#[derive(Debug, Clone)]
pub struct Question {
    pub collector: &'static Collector,
    pub connection: StoredConnection,
    pub project: StoredProject,
    pub share: Share,
    pub span: Option<Span>,
    /// More values for the path, one set for each request
    pub each: Vec<Values>,
    /// How long until the same is asked again anyway
    pub pause_ms: Option<i64>,
}

/// What came back, one body for each request
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub bodies: Vec<Vec<u8>>,
    /// How far the clock of this PC is ahead of the one of the provider. None if that can't be told.
    pub ahead_ms: Option<i64>,
    /// How many requests may have reached the provider, with those that had to be repeated
    pub sent: usize,
}

/// Why there is no answer
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Missed {
    pub reason: StatusReason,
    pub status: Option<u16>,
    /// How many requests may have reached the provider
    pub sent: usize,
    /// As in `Reply`: an answer that says no carries a date as well.
    pub ahead_ms: Option<i64>,
}

impl Missed {
    /// The app didn't get as far as asking.
    pub const NOT_ASKED: Self = Self { reason: StatusReason::NotCheckedYet, status: None, sent: 0, ahead_ms: None };
}

impl Connections {
    /// Waits for the limits as long as it takes, but not longer than the connection has this key.
    pub async fn read(&self, store: &Arc<Store>, question: &Question) -> Result<Reply, Missed> {
        let mut unused = pin!(until_unused(store, &question.connection));
        let mut answer = pin!(self.ask(store, question));
        poll_fn(|context| match unused.as_mut().poll(context) {
            Poll::Ready(()) => Poll::Ready(Err(Missed::NOT_ASKED)),
            Poll::Pending => answer.as_mut().poll(context),
        })
        .await
    }

    async fn ask(&self, store: &Arc<Store>, question: &Question) -> Result<Reply, Missed> {
        let way = self.way_out(store).map_err(|_| Missed::NOT_ASKED)?;
        if question.collector.auth == CollectorAuth::None {
            return from_status_page(&way.net, question, way.gate.clock()).await;
        }
        let now_ms = way.gate.clock().now().wall_ms;
        let key = self.key_of(store, &question.connection, now_ms).await.map_err(|error| no_key(&error))?;
        let (mut bodies, mut ahead_ms, mut sent) = (Vec::new(), None, 0);
        for more in &question.each {
            let next_run_ms = question.pause_ms.map(|pause| way.gate.clock().now().mono_ms.saturating_add(pause));
            let known = match question.project.provider {
                Provider::Supabase => values_of(&question.project.provider_id, question.project.organization.as_deref()),
                Provider::Vercel => Values::from([("projectId".to_owned(), question.project.provider_id.clone())]),
            };
            let values = known.into_iter().chain(more.clone()).collect();
            let call = Call { collector: question.collector, values: &values, share: question.share, span: question.span, next_run_ms };
            let answer = send(&way.net, &key, &call, Some(&question.project.id)).await.map_err(|failure| missed(&failure))?;
            ahead_ms = answer.date_ms.map(|date| way.gate.clock().now().wall_ms.saturating_sub(date));
            sent += 1 + answer.earlier;
            bodies.push(answer.body);
        }
        Ok(Reply { bodies, ahead_ms, sent })
    }
}

/// Comes back once the key was removed, swapped or refused. If that can't be told, the key is not used either.
async fn until_unused(store: &Store, connection: &StoredConnection) {
    let is_usable = |one: &StoredConnection| one.id == connection.id && one.secret_ref == connection.secret_ref && one.status == ConnectionStatus::Ok;
    while store.connections().is_ok_and(|all| all.iter().any(is_usable)) {
        tokio::time::sleep(LOOK_AGAIN).await;
    }
}

/// Everybody may read these pages, so no key is taken from the vault.
async fn from_status_page(net: &Net, question: &Question, clock: &dyn Clock) -> Result<Reply, Missed> {
    let call = Call { collector: question.collector, values: &Values::new(), share: question.share, span: None, next_run_ms: None };
    net.status_pages
        .get(&call)
        .await
        .map(|answer| {
            let ahead_ms = answer.date_ms.map(|date| clock.now().wall_ms.saturating_sub(date));
            Reply { sent: 1 + answer.earlier, bodies: vec![answer.body], ahead_ms }
        })
        .map_err(|failure| missed(&failure))
}

/// A key that is gone from the vault is as good as a refused one. A vault that doesn't open says nothing about the key.
fn no_key(error: &AppError) -> Missed {
    let is_gone = error.reason == Some(StatusReason::TokenInvalid);
    if is_gone { Missed { reason: StatusReason::TokenInvalid, ..Missed::NOT_ASKED } } else { Missed::NOT_ASKED }
}

fn missed(failure: &Failure) -> Missed {
    match failure {
        Failure::Refused(refusal) => {
            log::error!("nothing was asked: {refusal}");
            Missed::NOT_ASKED
        }
        Failure::Failed(failed) => {
            Missed { reason: failed.reason, status: failed.status, sent: if failed.online == Online::No { 0 } else { failed.tries }, ahead_ms: failed.ahead_ms }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::ipc::ExpirySource;
    use crate::testing::TempDir;

    fn connection(secret: &str) -> StoredConnection {
        StoredConnection {
            id: "key".to_owned(),
            provider: Provider::Supabase,
            secret_ref: secret.to_owned(),
            status: ConnectionStatus::Ok,
            expires_ms: None,
            expiry_source: ExpirySource::Unknown,
            created_ms: 0,
        }
    }

    #[test]
    fn a_question_ends_once_its_key_no_longer_counts() {
        let dir = TempDir::new();
        let store = Store::open(&dir.path().join("a.db")).unwrap();
        store.add_connection(&connection("secret-1"), &[]).unwrap();
        let ends = |secret: &str| {
            let connection = connection(secret);
            tauri::async_runtime::block_on(async { tokio::time::timeout(Duration::from_millis(50), until_unused(&store, &connection)).await.is_ok() })
        };
        assert!(!ends("secret-1"));
        store.change_secret("key", "secret-2", (None, ExpirySource::Unknown), &[], 0).unwrap();
        assert!(ends("secret-1") && !ends("secret-2"));
        store.refuse_connection("key", 0).unwrap();
        assert!(ends("secret-2"));
    }
}
