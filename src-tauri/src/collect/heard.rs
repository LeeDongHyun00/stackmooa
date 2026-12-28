//! What an answer says besides what it is about: what went wrong, whose clock it tells, and how many requests it cost.

use serde_json::Value;

use super::hands::Hands;
use super::read::{Found, OwnChecks, Unread};
use crate::budget::Moment;
use crate::connect::{Missed, Reply};
use crate::contracts::collectors::{Collector, CollectorAuth};
use crate::contracts::common::StatusReason;

#[derive(Debug, Clone, Copy)]
pub enum Trouble {
    Missed(Missed),
    Unread(Unread),
}

impl Trouble {
    pub fn reason(self) -> StatusReason {
        match self {
            Self::Missed(missed) => missed.reason,
            Self::Unread(Unread::Shape(_) | Unread::Elsewhere) => StatusReason::FormatChanged,
            Self::Unread(Unread::Error) => StatusReason::ProviderError,
            Self::Unread(Unread::Cut) => StatusReason::LogLineLimit,
            Self::Unread(Unread::NotListed) => StatusReason::MissingPermission,
        }
    }
}

/// How many requests of this app the provider may have counted
pub fn own_requests(answer: &Result<Reply, Missed>) -> usize {
    match answer {
        Ok(reply) => reply.sent,
        Err(missed) if missed.status.is_some_and(|status| status < 500) => 0,
        Err(missed) => missed.sent,
    }
}

/// A look at the health is a request to the sign-in service, also if it failed. What the management API itself refused never got there.
pub fn with_own_checks(memory: &Value, count: usize, now_ms: i64) -> Value {
    let own = (0..count).fold(own_checks(memory), |own, _| own.with(now_ms));
    serde_json::to_value(own).unwrap_or_default()
}

/// The pages everybody can read come from a cache, so their time may be minutes old.
pub fn is_cached(collector: &Collector) -> bool {
    collector.auth == CollectorAuth::None
}

/// What time it is, by whoever answered. Only an answer that was understood is surely from the provider: an error, or something that
/// means nothing here, can come from a firewall or the sign-in of a hotel, and its clock may be wrong.
pub fn heard(hands: Hands, collector: &Collector, result: &Result<Found, Trouble>, ahead_ms: Option<i64>, now: Moment) -> Hands {
    match result {
        Err(Trouble::Missed(Missed { reason: StatusReason::BlockedOnTheWay, .. })) => hands,
        Ok(_) | Err(Trouble::Unread(Unread::Cut)) if !is_cached(collector) => hands.after(ahead_ms, now),
        // Not one word of it was what the provider answers with.
        Err(Trouble::Unread(_)) => hands,
        _ => hands.roughly_after(ahead_ms, now),
    }
}

pub fn own_checks(memory: &Value) -> OwnChecks {
    serde_json::from_value(memory.clone()).unwrap_or_default()
}
