//! What the collecting asks with a stored key. The key itself never leaves this folder.

use std::sync::Arc;

use super::Connections;
use super::calls::send;
use super::check::values_of;
use crate::budget::Share;
use crate::contracts::collectors::{Collector, CollectorAuth};
use crate::contracts::common::StatusReason;
use crate::contracts::ipc::AppError;
use crate::net::{Call, Failure, Net, Online, Span, Values};
use crate::store::{Store, StoredConnection, StoredProject};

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

/// Why there is no answer
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Missed {
    pub reason: StatusReason,
    pub status: Option<u16>,
    /// How many requests may have reached the provider
    pub sent: usize,
}

impl Missed {
    /// The app didn't get as far as asking.
    pub const NOT_ASKED: Self = Self { reason: StatusReason::NotCheckedYet, status: None, sent: 0 };
}

impl Connections {
    /// Waits for the limits as long as it takes.
    pub async fn read(&self, store: &Arc<Store>, question: &Question) -> Result<Vec<Vec<u8>>, Missed> {
        let way = self.way_out(store).map_err(|_| Missed::NOT_ASKED)?;
        if question.collector.auth == CollectorAuth::None {
            return from_status_page(&way.net, question).await;
        }
        let now_ms = way.gate.clock().now().wall_ms;
        let key = self.key_of(store, &question.connection, now_ms).await.map_err(|error| no_key(&error))?;
        let mut answers = Vec::new();
        for more in &question.each {
            let next_run_ms = question.pause_ms.map(|pause| way.gate.clock().now().mono_ms.saturating_add(pause));
            let known = values_of(&question.project.provider_id, question.project.organization.as_deref());
            let values = known.into_iter().chain(more.clone()).collect();
            let call = Call { collector: question.collector, values: &values, share: question.share, span: question.span, next_run_ms };
            answers.push(send(&way.net, &key, &call, Some(&question.project.id)).await.map_err(|failure| missed(&failure))?.body);
        }
        Ok(answers)
    }
}

/// Everybody may read these pages, so no key is taken from the vault.
async fn from_status_page(net: &Net, question: &Question) -> Result<Vec<Vec<u8>>, Missed> {
    let call = Call { collector: question.collector, values: &Values::new(), share: question.share, span: None, next_run_ms: None };
    net.status_pages.get(&call).await.map(|answer| vec![answer.body]).map_err(|failure| missed(&failure))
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
        Failure::Failed(failed) => Missed { reason: failed.reason, status: failed.status, sent: if failed.online == Online::No { 0 } else { failed.tries } },
    }
}
