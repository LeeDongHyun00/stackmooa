//! The rules: who may ask now, and who has to wait until when

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::clock::Moment;
use super::rest;
use super::snapshot::{BucketSnapshot, SavedRequest, SavedSlowdown, Snapshot};
use super::table::{Rule, Table};

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
/// Two refusals this close to each other double the interval.
const REFUSED_AGAIN_MS: i64 = 10 * MINUTE_MS;
/// Doubled three times is eight times.
const MOST_STEPS: u8 = 3;
/// The budget whose 402 means that the scan quota is used up
const LOGS: &str = "supabase.logs";

/// Who uses a share of the log budget. In a budget without shares only `Backfill` differs from the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Share {
    Pulse,
    Detail,
    Backfill,
    Demand,
    /// The look whether the internet is there. In the budget of the status pages one place belongs to it alone.
    Look,
}

impl Share {
    /// The four of the log budget
    pub const ALL: [Self; 4] = [Self::Pulse, Self::Detail, Self::Backfill, Self::Demand];

    pub fn name(self) -> &'static str {
        match self {
            Self::Pulse => "pulse",
            Self::Detail => "detail",
            Self::Backfill => "backfill",
            Self::Demand => "demand",
            Self::Look => "look",
        }
    }

    fn may_borrow(self) -> bool {
        matches!(self, Self::Pulse | Self::Detail)
    }

    /// In a budget without shares
    fn is_ordinary(self) -> bool {
        !matches!(self, Self::Backfill | Self::Look)
    }
}

/// Whose requests are counted together, named with our own ids and never with the provider's
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    /// Requests without a token
    App,
    Connection(String),
    Project {
        connection: String,
        project: String,
    },
}

/// One count of requests
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Place {
    pub budget: String,
    pub owner: Owner,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("there is no budget called {0}")]
pub struct UnknownBudget(pub String);

/// A place in line
#[derive(Debug, PartialEq, Eq)]
pub struct Ticket {
    place: Place,
    number: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Counted. Send it now.
    Go,
    /// Not before this monotonic time, and maybe later: others may stand in front.
    Wait { until_ms: i64 },
}

/// How much slower the schedule should ask. The cap stays the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// 1, 2, 4 or 8 times the usual interval
    Times(u8),
    Hourly,
}

#[derive(Debug, Clone, Copy)]
struct Sent {
    at_ms: i64,
    /// The share it was taken from: `Backfill` for a borrowed one
    share: Share,
}

#[derive(Debug)]
struct Waiting {
    number: u64,
    share: Share,
}

#[derive(Debug, Clone, Copy)]
struct Slowdown {
    steps: u8,
    last_refusal_ms: i64,
}

impl Slowdown {
    /// One step back for every hour without a refusal
    fn steps_at(self, now_ms: i64) -> u8 {
        let back = (now_ms.saturating_sub(self.last_refusal_ms) / HOUR_MS).clamp(0, i64::from(MOST_STEPS));
        self.steps.saturating_sub(u8::try_from(back).unwrap_or(MOST_STEPS))
    }

    fn is_recent(self, now_ms: i64) -> bool {
        now_ms.saturating_sub(self.last_refusal_ms) <= REFUSED_AGAIN_MS
    }
}

#[derive(Debug, Default)]
struct Bucket {
    /// Oldest first
    sent: Vec<Sent>,
    /// First come, first served
    line: Vec<Waiting>,
    rest_until_ms: Option<i64>,
    slowdown: Option<Slowdown>,
    quota: Quota,
}

/// What the logs last said about the scan quota
#[derive(Debug, Clone, Copy, Default)]
struct Quota {
    is_used_up: bool,
    /// When the request that said so went out. `None`: nobody has said anything in this run.
    sent_ms: Option<i64>,
}

impl Quota {
    /// Only a 402 and a success say anything about the quota. The request sent last counts, not the answer that came last.
    fn after(self, status: u16, sent_ms: i64) -> Self {
        let is_used_up = status == 402;
        let is_newer = self.sent_ms.is_none_or(|last_ms| if is_used_up { sent_ms >= last_ms } else { sent_ms > last_ms });
        if is_newer && (is_used_up || (200..300).contains(&status)) { Self { is_used_up, sent_ms: Some(sent_ms) } } else { self }
    }
}

impl Bucket {
    fn tidy(&mut self, now_ms: i64) {
        self.sent.retain(|sent| counts(sent, now_ms));
        self.rest_until_ms = self.rest_until_ms.filter(|until| *until > now_ms);
    }

    /// When the count of the requests of `whose` falls below `most`. `None`: it is below now.
    fn full_until(&self, whose: impl Fn(Share) -> bool, most: usize) -> Option<i64> {
        let mut counted = self.sent.iter().filter(|sent| whose(sent.share)).map(|sent| sent.at_ms);
        let too_many = counted.clone().count().checked_sub(most)?;
        // With `most` at zero there never is a place.
        Some(counted.nth(too_many).map_or(i64::MAX, |at_ms| at_ms.saturating_add(MINUTE_MS)))
    }

    fn waits_before(&self, number: u64, who: impl Fn(Share) -> bool) -> bool {
        self.line.iter().any(|waiting| waiting.number < number && who(waiting.share))
    }

    fn waits(&self, who: impl Fn(Share) -> bool) -> bool {
        self.line.iter().any(|waiting| who(waiting.share))
    }

    /// The share to take the request from, or the earliest time that can be worked out. When somebody stands in front,
    /// that is the next moment, and `Gate` wakes the line whenever it moves.
    fn choose(&self, rule: &Rule, number: u64, share: Share, now_ms: i64) -> Result<Share, i64> {
        if let Some(until) = self.rest_until_ms.or_else(|| self.full_until(|_| true, rule.cap)) {
            return Err(until);
        }
        let next = now_ms.saturating_add(1);
        match &rule.shares {
            Some(shares) => self.choose_shared(shares, number, share, next),
            None => self.choose_unshared(rule, number, share, next),
        }
    }

    /// When a request can go, not before `at_ms`, if nobody else stands in line. It is counted here as if it had gone.
    fn goes_at(&mut self, rule: &Rule, share: Share, mut at_ms: i64) -> i64 {
        while at_ms < i64::MAX {
            self.tidy(at_ms);
            match self.choose(rule, u64::MAX, share, at_ms) {
                Ok(share) => {
                    self.sent.push(Sent { at_ms, share });
                    break;
                }
                Err(until_ms) => at_ms = until_ms.max(at_ms.saturating_add(1)),
            }
        }
        at_ms
    }

    fn choose_shared(&self, shares: &BTreeMap<Share, usize>, number: u64, share: Share, next: i64) -> Result<Share, i64> {
        let full = |share: Share| self.full_until(|other| other == share, shares.get(&share).copied().unwrap_or(0));
        if self.waits_before(number, |other| other == share) {
            let own = full(share).unwrap_or(next);
            return Err(if share.may_borrow() { own.min(full(Share::Backfill).unwrap_or(next)) } else { own });
        }
        // Whoever may borrow and still waits gets the next free place of the backfill.
        if share == Share::Backfill && self.waits(Share::may_borrow) {
            return Err(full(share).unwrap_or(next));
        }
        let Some(own) = full(share) else { return Ok(share) };
        if !share.may_borrow() {
            return Err(own);
        }
        match full(Share::Backfill) {
            Some(borrowed) => Err(own.min(borrowed)),
            None if share == Share::Detail && self.waits(|other| other == Share::Pulse) => Err(next),
            None => Ok(Share::Backfill),
        }
    }

    fn choose_unshared(&self, rule: &Rule, number: u64, share: Share, next: i64) -> Result<Share, i64> {
        // It never stands behind the others: it needs its place now or not at all.
        if share == Share::Look {
            return Ok(share);
        }
        if let Some(until) = self.full_until(|other| other != Share::Look, rule.cap - rule.kept) {
            return Err(until);
        }
        if share.is_ordinary() {
            return if self.waits_before(number, Share::is_ordinary) { Err(next) } else { Ok(share) };
        }
        // Half stays free for ordinary requests that come a moment later.
        if let Some(until) = self.full_until(|other| other == share, (rule.cap / 2).max(1)) {
            return Err(until);
        }
        let in_front = self.waits(Share::is_ordinary) || self.waits_before(number, |other| other == share);
        if in_front { Err(next) } else { Ok(share) }
    }
}

/// A request exactly 60 seconds old no longer counts.
fn counts(sent: &Sent, now_ms: i64) -> bool {
    now_ms.saturating_sub(sent.at_ms) < MINUTE_MS
}

pub struct Limits {
    table: Table,
    buckets: BTreeMap<Place, Bucket>,
    next_number: u64,
}

impl Limits {
    pub fn new(table: Table) -> Self {
        Self { table, buckets: BTreeMap::new(), next_number: 0 }
    }

    /// Goes on where an earlier run stopped. Budgets this version doesn't know are left out.
    pub fn restore(table: Table, snapshot: &Snapshot, now: Moment) -> Self {
        let known = snapshot.buckets.iter().filter(|saved| table.rule(&saved.place.budget).is_some());
        let buckets = known.map(|saved| (saved.place.clone(), restore_bucket(saved, now))).collect();
        Self { table, buckets, next_number: 0 }
    }

    /// Stands in line. Every ticket has to end with `Go` or `leave`, or it blocks the others.
    pub fn join(&mut self, place: &Place, share: Share) -> Result<Ticket, UnknownBudget> {
        if self.table.rule(&place.budget).is_none() {
            return Err(UnknownBudget(place.budget.clone()));
        }
        let number = self.next_number;
        self.next_number += 1;
        self.buckets.entry(place.clone()).or_default().line.push(Waiting { number, share });
        Ok(Ticket { place: place.clone(), number })
    }

    pub fn leave(&mut self, ticket: &Ticket) {
        if let Some(bucket) = self.buckets.get_mut(&ticket.place) {
            bucket.line.retain(|waiting| waiting.number != ticket.number);
        }
    }

    /// With `Go` the request is counted and the ticket is used up. A used-up ticket never goes again.
    pub fn ask(&mut self, ticket: &Ticket, now_ms: i64) -> Answer {
        let never = Answer::Wait { until_ms: i64::MAX };
        let (Some(rule), Some(bucket)) = (self.table.rule(&ticket.place.budget), self.buckets.get_mut(&ticket.place)) else {
            return never;
        };
        let Some(share) = bucket.line.iter().find(|waiting| waiting.number == ticket.number).map(|waiting| waiting.share) else {
            return never;
        };
        bucket.tidy(now_ms);
        match bucket.choose(rule, ticket.number, share, now_ms) {
            Ok(share) => {
                bucket.line.retain(|waiting| waiting.number != ticket.number);
                bucket.sent.push(Sent { at_ms: now_ms, share });
                Answer::Go
            }
            Err(until_ms) => Answer::Wait { until_ms },
        }
    }

    /// The earliest moment, not before `from_ms`, at which a request can go if those in front of it go as soon as they can.
    /// Others who join later can still make it later.
    pub fn soonest(&self, place: &Place, share: Share, now_ms: i64, from_ms: i64) -> i64 {
        let (Some(rule), Some(bucket)) = (self.table.rule(&place.budget), self.buckets.get(place)) else { return from_ms };
        // Tried on a copy without a line, where the next moment to look is always known.
        let mut trial = Bucket { sent: bucket.sent.clone(), rest_until_ms: bucket.rest_until_ms, ..Bucket::default() };
        let goes_before = |other: Share| if rule.shares.is_none() && share.is_ordinary() { other.is_ordinary() } else { other == share };
        let in_front = bucket.line.iter().map(|waiting| waiting.share).filter(|other| share != Share::Look && goes_before(*other));
        let free_ms = in_front.fold(now_ms, |at_ms, other| trial.goes_at(rule, other, at_ms));
        trial.goes_at(rule, share, free_ms.max(from_ms))
    }

    /// Takes in the status of an answer to a request that went out at `sent_ms`. The wall clock in `now` is only compared with
    /// the times the provider gives, so it is best the provider's own.
    pub fn answered(&mut self, place: &Place, status: u16, sent_ms: i64, retry_after: Option<&str>, reset: Option<&str>, now: Moment) {
        let Some(rule) = self.table.rule(&place.budget) else { return };
        let bucket = self.buckets.entry(place.clone()).or_default();
        if place.budget == LOGS {
            bucket.quota = bucket.quota.after(status, sent_ms);
        }
        if status != 429 {
            return;
        }
        let until = now.mono_ms.saturating_add(rest::rest_ms(retry_after, reset, rule.reset, now.wall_ms));
        bucket.rest_until_ms = Some(bucket.rest_until_ms.map_or(until, |earlier| earlier.max(until)));
        // Requests that were already on their way belong to the same refusal.
        if bucket.slowdown.is_some_and(|slow| sent_ms < slow.last_refusal_ms) {
            return;
        }
        let steps = bucket.slowdown.map_or(0, |slow| (slow.steps_at(now.mono_ms) + u8::from(slow.is_recent(now.mono_ms))).min(MOST_STEPS));
        bucket.slowdown = Some(Slowdown { steps, last_refusal_ms: now.mono_ms });
    }

    pub fn pace(&self, place: &Place, now_ms: i64) -> Pace {
        match self.buckets.get(place) {
            Some(bucket) if bucket.quota.is_used_up => Pace::Hourly,
            Some(Bucket { slowdown: Some(slow), .. }) => Pace::Times(1 << slow.steps_at(now_ms)),
            _ => Pace::Times(1),
        }
    }

    /// How long this budget still rests after a 429
    pub fn rest_left_ms(&self, place: &Place, now_ms: i64) -> i64 {
        self.buckets.get(place).and_then(|bucket| bucket.rest_until_ms).map_or(0, |until| until.saturating_sub(now_ms).max(0))
    }

    pub fn snapshot(&self, now: Moment) -> Snapshot {
        let saved = self.buckets.iter().map(|(place, bucket)| save_bucket(place, bucket, now));
        Snapshot {
            buckets: saved.filter(|saved| !saved.sent.is_empty() || saved.rest_until_ms.is_some() || saved.slowdown.is_some() || saved.hourly).collect(),
        }
    }
}

fn save_bucket(place: &Place, bucket: &Bucket, now: Moment) -> BucketSnapshot {
    // Counted back from now, so it doesn't matter whether the wall clock was moved in between.
    let wall = |mono_ms: i64| now.wall_ms.saturating_sub(now.mono_ms.saturating_sub(mono_ms));
    let sent = bucket.sent.iter().filter(|sent| counts(sent, now.mono_ms));
    let slowdown = bucket.slowdown.filter(|slow| slow.steps_at(now.mono_ms) > 0 || slow.is_recent(now.mono_ms));
    BucketSnapshot {
        place: place.clone(),
        sent: sent.map(|sent| SavedRequest { at_ms: wall(sent.at_ms), share: sent.share }).collect(),
        rest_until_ms: bucket.rest_until_ms.filter(|until| *until > now.mono_ms).map(wall),
        slowdown: slowdown.map(|slow| SavedSlowdown { steps: slow.steps, last_refusal_ms: wall(slow.last_refusal_ms) }),
        hourly: bucket.quota.is_used_up,
    }
}

fn restore_bucket(saved: &BucketSnapshot, now: Moment) -> Bucket {
    // A saved time in the future counts as now: the clock was moved.
    let mono = |wall_ms: i64| now.mono_ms.saturating_sub(now.wall_ms.saturating_sub(wall_ms).max(0));
    let mut sent: Vec<Sent> = saved.sent.iter().map(|request| Sent { at_ms: mono(request.at_ms), share: request.share }).collect();
    sent.sort_by_key(|sent| sent.at_ms);
    let rest_until_ms = saved.rest_until_ms.map(|until| now.mono_ms.saturating_add(rest::longest(until.saturating_sub(now.wall_ms))));
    let slowdown = saved.slowdown.as_ref().map(|slow| Slowdown { steps: slow.steps.min(MOST_STEPS), last_refusal_ms: mono(slow.last_refusal_ms) });
    let quota = Quota { is_used_up: saved.hourly, sent_ms: None };
    let mut bucket = Bucket { sent, line: Vec::new(), rest_until_ms, slowdown, quota };
    bucket.tidy(now.mono_ms);
    bucket
}
