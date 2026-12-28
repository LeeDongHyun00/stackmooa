//! Lets requests stand in line for the limits. The whole app shares one gate.

use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;

use tokio::sync::Notify;

use super::clock::{Clock, Moment};
use super::limits::{Answer, Limits, Pace, Place, Share, Ticket, UnknownBudget};
use super::rest;
use super::snapshot::Snapshot;

/// Gets the newest snapshot before every request and after every refusal, always in order. It should be quick: the line
/// stands still meanwhile, and calling the gate from inside would wait for itself for ever. Whatever goes wrong while keeping
/// it stays with the caller; the app goes on watching.
pub type Keep = Box<dyn Fn(&Snapshot) + Send + Sync>;

const LOOK_AGAIN_MS: i64 = 250;
/// The two clocks never run exactly alike. More than this, and somebody moved the wall clock or the PC slept.
const MOVED_MS: u64 = 1000;

pub struct Gate {
    held: Mutex<Held>,
    clock: Arc<dyn Clock>,
    keep: Keep,
    moved: Notify,
}

struct Held {
    limits: Limits,
    /// How far apart the two clocks were at the newest snapshot
    apart_ms: i64,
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
#[derive(Clone, Default)]
pub struct Heard {
    pub status: u16,
    pub retry_after: Option<String>,
    pub reset: Option<String>,
    /// The clock of the provider. The one of this PC can be wrong.
    pub date: Option<String>,
}

/// A provider can write anything into a header, so none is printed.
impl fmt::Debug for Heard {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Heard").field("status", &self.status).finish_non_exhaustive()
    }
}

impl Heard {
    /// How long the provider wants to be left alone, if it says so
    pub fn retry_after_ms(&self, wall_ms: i64) -> Option<i64> {
        rest::told_ms(self.retry_after.as_deref()?, self.provider_ms(wall_ms))
    }

    /// The time on the clock of the provider
    pub fn date_ms(&self) -> Option<i64> {
        self.date.as_deref().and_then(rest::date_ms)
    }

    fn provider_ms(&self, wall_ms: i64) -> i64 {
        self.date_ms().unwrap_or(wall_ms)
    }
}

impl Gate {
    pub fn new(limits: Limits, clock: Arc<dyn Clock>, keep: Keep) -> Self {
        let held = Mutex::new(Held { limits, apart_ms: apart_ms(clock.now()) });
        Self { held, clock, keep, moved: Notify::new() }
    }

    pub fn clock(&self) -> &dyn Clock {
        &*self.clock
    }

    /// Waits until the request may go out. With `before_ms` (monotonic) it gives up as soon as it can't be in time.
    /// Dropping the future leaves the line.
    pub async fn pass(&self, place: &Place, share: Share, before_ms: Option<i64>) -> Result<Pass, NoPass> {
        let spot = self.stand(place, share)?;
        loop {
            // Listening starts here, before asking, so a move in between isn't missed.
            let moved = self.moved.notified();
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

    /// The earliest time (monotonic), not before `from_ms`, at which a request can go, as far as can be known now. Others who
    /// come later can still take the place.
    pub fn soonest(&self, place: &Place, share: Share, from_ms: i64) -> i64 {
        self.lock().limits.soonest(place, share, self.clock.now().mono_ms, from_ms)
    }

    /// Goes now or not at all.
    pub fn try_pass(&self, place: &Place, share: Share) -> Result<Pass, NoPass> {
        let spot = self.stand(place, share)?;
        self.ask(&spot, None).map_err(|_| NoPass::TooLate)
    }

    /// Takes in what the provider answered to the request of `pass`.
    pub fn heard(&self, place: &Place, pass: Pass, heard: &Heard) {
        let mut held = self.lock();
        let now = self.clock.now();
        let before = held.limits.snapshot(now);
        let told = Moment { wall_ms: heard.provider_ms(now.wall_ms), ..now };
        held.limits.answered(place, heard.status, pass.at.mono_ms, heard.retry_after.as_deref(), heard.reset.as_deref(), told);
        if before != held.limits.snapshot(now) {
            self.hand_over(&mut held, now);
        }
        drop(held);
        self.moved.notify_waiters();
    }

    /// Hands over a new snapshot when the wall clock was moved. The old one has the old time, and a restart would take its
    /// requests for long gone. Every request looks too, but between two of them somebody has to: the schedule should call this
    /// every few seconds. A clock that is moved while the app is closed can't be noticed.
    pub fn check_clock(&self) {
        let mut held = self.lock();
        let now = self.clock.now();
        self.look_at_clock(&mut held, now);
    }

    pub fn pace(&self, place: &Place) -> Pace {
        self.lock().limits.pace(place, self.clock.now().mono_ms)
    }

    pub fn rest_left_ms(&self, place: &Place) -> i64 {
        self.lock().limits.rest_left_ms(place, self.clock.now().mono_ms)
    }

    fn ask(&self, spot: &Spot<'_>, before_ms: Option<i64>) -> Result<Pass, i64> {
        let mut held = self.lock();
        let at = self.clock.now();
        self.look_at_clock(&mut held, at);
        if before_ms.is_some_and(|before| at.mono_ms >= before) {
            return Err(at.mono_ms);
        }
        match held.limits.ask(&spot.ticket, at.mono_ms) {
            Answer::Go => {
                self.hand_over(&mut held, at);
                Ok(Pass { at })
            }
            Answer::Wait { until_ms } => Err(until_ms),
        }
    }

    fn look_at_clock(&self, held: &mut Held, now: Moment) {
        if apart_ms(now).abs_diff(held.apart_ms) > MOVED_MS {
            self.hand_over(held, now);
        }
    }

    fn hand_over(&self, held: &mut Held, now: Moment) {
        held.apart_ms = apart_ms(now);
        (self.keep)(&held.limits.snapshot(now));
    }

    fn stand(&self, place: &Place, share: Share) -> Result<Spot<'_>, UnknownBudget> {
        let ticket = self.lock().limits.join(place, share)?;
        Ok(Spot { gate: self, ticket })
    }

    /// Stands in line without ever asking.
    #[cfg(test)]
    pub fn stand_for_tests(&self, place: &Place) -> impl Drop {
        self.stand(place, Share::Detail).unwrap()
    }

    #[cfg(test)]
    pub fn into_limits(self) -> Limits {
        self.held.into_inner().unwrap_or_else(PoisonError::into_inner).limits
    }

    fn lock(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn apart_ms(at: Moment) -> i64 {
    at.wall_ms.saturating_sub(at.mono_ms)
}

/// Leaves the line when it is dropped, whether the request went out, came too late or was given up.
struct Spot<'a> {
    gate: &'a Gate,
    ticket: Ticket,
}

impl Drop for Spot<'_> {
    fn drop(&mut self) {
        self.gate.lock().limits.leave(&self.ticket);
        self.gate.moved.notify_waiters();
    }
}

/// Ends as soon as one of the two does.
async fn first(one: impl Future<Output = ()>, other: impl Future<Output = ()>) {
    let (mut one, mut other) = (pin!(one), pin!(other));
    poll_fn(|context| if one.as_mut().poll(context).is_ready() || other.as_mut().poll(context).is_ready() { Poll::Ready(()) } else { Poll::Pending }).await;
}
