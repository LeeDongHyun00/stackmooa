//! Lets requests stand in line for the limits. The whole app shares one gate.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;

use tokio::sync::Notify;

use super::clock::{Clock, Moment};
use super::limits::{Answer, Limits, Pace, Place, Share, Ticket, UnknownBudget};
use super::snapshot::Snapshot;

/// Gets the newest snapshot before every request and after every refusal, always in order. It should be quick: the line
/// stands still meanwhile. Whatever goes wrong while keeping it stays with the caller; the app goes on watching.
pub type Keep = Box<dyn Fn(&Snapshot) + Send + Sync>;

const LOOK_AGAIN_MS: i64 = 250;

pub struct Gate {
    limits: Mutex<Limits>,
    clock: Arc<dyn Clock>,
    keep: Keep,
    moved: Notify,
}

/// One request may go out, now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pass {
    pub at: Moment,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoPass {
    #[error("not possible in time")]
    TooLate,
    #[error(transparent)]
    Unknown(#[from] UnknownBudget),
}

/// The part of an answer that concerns the limits
#[derive(Debug, Clone, Default)]
pub struct Heard {
    pub status: u16,
    pub retry_after: Option<String>,
    pub reset: Option<String>,
}

impl Gate {
    pub fn new(limits: Limits, clock: Arc<dyn Clock>, keep: Keep) -> Self {
        Self { limits: Mutex::new(limits), clock, keep, moved: Notify::new() }
    }

    pub fn clock(&self) -> &dyn Clock {
        &*self.clock
    }

    /// Waits until the request may go out. With `before_ms` (monotonic) it gives up as soon as it can't be in time.
    /// Dropping the future leaves the line.
    pub async fn pass(&self, place: &Place, share: Share, before_ms: Option<i64>) -> Result<Pass, NoPass> {
        let spot = self.stand(place, share)?;
        loop {
            // Listening starts before asking, so a move in between isn't missed.
            let mut moved = pin!(self.moved.notified());
            moved.as_mut().enable();
            let until_ms = match self.ask(&spot, before_ms) {
                Ok(pass) => return Ok(pass),
                Err(until_ms) => until_ms,
            };
            let until_ms = match before_ms {
                Some(before) if until_ms >= before => return Err(NoPass::TooLate),
                _ => until_ms,
            };
            let left_ms = until_ms.saturating_sub(self.clock.now().mono_ms);
            // Only somebody in front is in the way. The line wakes us when it moves; this is only in case it doesn't.
            let left_ms = if left_ms <= 1 { LOOK_AGAIN_MS } else { left_ms };
            first(moved, self.clock.sleep(left_ms)).await;
        }
    }

    /// Goes now or not at all.
    pub fn try_pass(&self, place: &Place, share: Share) -> Result<Pass, NoPass> {
        let spot = self.stand(place, share)?;
        self.ask(&spot, None).map_err(|_| NoPass::TooLate)
    }

    /// Takes in what the provider answered to the request of `pass`.
    pub fn heard(&self, place: &Place, pass: Pass, heard: &Heard) {
        let mut limits = self.lock();
        let now = self.clock.now();
        let before = limits.snapshot(now);
        limits.answered(place, heard.status, pass.at.mono_ms, heard.retry_after.as_deref(), heard.reset.as_deref(), now);
        let after = limits.snapshot(now);
        if before != after {
            (self.keep)(&after);
        }
        drop(limits);
        self.moved.notify_waiters();
    }

    pub fn pace(&self, place: &Place) -> Pace {
        self.lock().pace(place, self.clock.now().mono_ms)
    }

    pub fn rest_left_ms(&self, place: &Place) -> i64 {
        self.lock().rest_left_ms(place, self.clock.now().mono_ms)
    }

    fn ask(&self, spot: &Spot<'_>, before_ms: Option<i64>) -> Result<Pass, i64> {
        let mut limits = self.lock();
        let at = self.clock.now();
        if before_ms.is_some_and(|before| at.mono_ms >= before) {
            return Err(at.mono_ms);
        }
        match limits.ask(&spot.ticket, at.mono_ms) {
            Answer::Go => {
                (self.keep)(&limits.snapshot(at));
                Ok(Pass { at })
            }
            Answer::Wait { until_ms } => Err(until_ms),
        }
    }

    fn stand(&self, place: &Place, share: Share) -> Result<Spot<'_>, UnknownBudget> {
        let ticket = self.lock().join(place, share)?;
        Ok(Spot { gate: self, ticket })
    }

    #[cfg(test)]
    pub fn into_limits(self) -> Limits {
        self.limits.into_inner().unwrap_or_else(PoisonError::into_inner)
    }

    fn lock(&self) -> MutexGuard<'_, Limits> {
        self.limits.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Leaves the line when it is dropped, whether the request went out, came too late or was given up.
struct Spot<'a> {
    gate: &'a Gate,
    ticket: Ticket,
}

impl Drop for Spot<'_> {
    fn drop(&mut self) {
        self.gate.lock().leave(&self.ticket);
        self.gate.moved.notify_waiters();
    }
}

/// Ends as soon as one of the two does.
async fn first(one: impl Future<Output = ()>, other: impl Future<Output = ()>) {
    let (mut one, mut other) = (pin!(one), pin!(other));
    poll_fn(|context| if one.as_mut().poll(context).is_ready() || other.as_mut().poll(context).is_ready() { Poll::Ready(()) } else { Poll::Pending }).await;
}
