//! Carries the looks out: keeps to the limits, tries again, follows redirects, and finds out whose fault it is if nothing opens.

use std::sync::Arc;
use std::time::Duration;

use super::control::Control;
use super::domains::Domains;
use super::files::{self, FILES, File, MOST_BYTES};
use super::site::{self, Failure, Next, Opening, Seen};
use super::wire::{Look, Phases, Reply, Stop, Target, Wire};
use super::{NoProbe, SITE};
use crate::budget::{Gate, Heard, Moment, Owner, Pass, Place, Share};
use crate::contracts::common::StatusReason;

const LIMIT: Duration = Duration::from_secs(10);
const TRIES: u32 = 3;
const PAUSE_MS: i64 = 1000;
/// No new try after this long: the next minute has a look of its own.
const TRY_UNTIL_MS: i64 = 20_000;
/// A place among the requests that isn't free by then is left to the next minute.
const WAIT_MS: i64 = 15_000;
/// The files need more requests than a minute has places for them.
const FILES_WAIT_MS: i64 = 5 * 60_000;
const MOST_REDIRECTS: usize = 3;
const MOST_PAGE_BYTES: usize = 1024 * 1024;

/// What stays from one minute to the next
pub struct Tools {
    wire: Wire,
    control: Control,
}

impl Tools {
    pub fn new() -> Result<Self, NoProbe> {
        Ok(Self::with(Wire::new()?))
    }

    pub fn with(wire: Wire) -> Self {
        Self { wire, control: Control::default() }
    }
}

pub struct Prober {
    tools: Arc<Tools>,
    gate: Arc<Gate>,
}

/// The right time at one moment of the clock that never jumps
#[derive(Debug, Clone, Copy)]
pub struct Hour(pub Moment);

impl Hour {
    pub fn at(self, now: Moment) -> i64 {
        self.0.wall_ms.saturating_add(now.mono_ms.saturating_sub(self.0.mono_ms))
    }
}

/// What the look for open files came to
#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    pub open: Vec<&'static File>,
    /// Set if not every file could be judged
    pub but: Option<StatusReason>,
}

impl Prober {
    pub fn new(tools: Arc<Tools>, gate: Arc<Gate>) -> Self {
        Self { tools, gate }
    }

    pub fn now(&self) -> Moment {
        self.gate.clock().now()
    }

    /// Whether the internet can be reached from this PC the same way the site is. None if nobody could find out.
    pub async fn is_online(&self, since: Moment, hour: Hour) -> Option<bool> {
        self.tools.control.works(&self.tools.wire, &self.gate, since, hour.at(self.now())).await
    }

    /// Opens the first page of a domain. None if there was no place among the requests.
    pub async fn look(&self, domains: &Domains, host: &str, keyword: Option<&str>, share: Share, hour: Hour) -> Option<Seen> {
        let start_ms = self.now().mono_ms;
        let mut last = None;
        for number in 0..TRIES {
            if number > 0 {
                self.gate.clock().sleep(PAUSE_MS).await;
            }
            let Some(seen) = self.walk(domains, host, keyword, share, hour).await else { break };
            // A page without the text will not have it a second later.
            let is_final = !matches!(seen.opening, Opening::Down(failure) if failure != Failure::Keyword);
            last = Some(seen);
            if is_final || self.now().mono_ms.saturating_sub(start_ms) > TRY_UNTIL_MS {
                break;
            }
        }
        last
    }

    async fn walk(&self, domains: &Domains, host: &str, keyword: Option<&str>, share: Share, hour: Hour) -> Option<Seen> {
        let most = if keyword.is_some() { MOST_PAGE_BYTES } else { 0 };
        let first = self.get(&Target { host, path: "/" }, most, (share, WAIT_MS), hour).await?;
        let mut seen = Seen {
            opening: Opening::Up,
            leads: site::leads(first.end.as_ref().map_err(|stop| *stop)),
            shown: first.shown,
            phases: first.phases,
            is_answered: matches!(first.end, Ok(_) | Err(Stop::Garbled)),
        };
        let (mut end, mut at) = (first.end, (host.to_owned(), "/".to_owned()));
        for _ in 0..MOST_REDIRECTS {
            let Some(reply) = end.as_ref().ok().filter(|reply| site::is_redirect(reply) && !site::is_blocked(reply)) else { break };
            match site::next(domains, &at.0, &at.1, reply.location.as_deref()) {
                Next::Follow { host, path } => {
                    let look = self.get(&Target { host: &host, path: &path }, most, (share, WAIT_MS), hour).await?;
                    seen.phases = sum(seen.phases, look.phases);
                    (end, at) = (look.end, (host, path));
                }
                next => return Some(Seen { opening: at_the_border(&next, keyword), ..seen }),
            }
        }
        seen.opening = match &end {
            Err(stop) => site::opening_without_answer(*stop),
            // Still sent on. Without a cookie this can go on for ever, where a browser arrives.
            Ok(reply) if site::is_redirect(reply) && !site::is_blocked(reply) => Opening::Unknown(StatusReason::SiteBlocksProbe),
            Ok(reply) => site::opening_of(reply, keyword),
        };
        Some(seen)
    }

    /// Whether the address the user named for this answers with 2xx. None if that can't be told.
    pub async fn is_healthy(&self, host: &str, path: &str, hour: Hour) -> Option<Result<bool, Stop>> {
        let look = self.get(&Target { host, path }, 0, (Share::Detail, WAIT_MS), hour).await?;
        match look.end {
            // It is behind a wall, or somewhere else than the user said.
            Ok(reply) if site::is_blocked(&reply) || site::is_redirect(&reply) => None,
            Ok(reply) => Some(Ok((200..300).contains(&reply.status))),
            Err(Stop::Fenced | Stop::Garbled) => None,
            Err(stop) => Some(Err(stop)),
        }
    }

    /// `nothing`: a path that surely leads to no file
    pub async fn files(&self, host: &str, nothing: &str, hour: Hour) -> Result<Found, StatusReason> {
        let nothing = self.beginning(host, nothing, hour).await?;
        files::can_tell(nothing.as_ref().map_err(|stop| *stop))?;
        let Ok(nothing) = nothing else { return Err(StatusReason::Timeout) };
        let mut found = Found { open: Vec::new(), but: None };
        for file in &FILES {
            let said = self.beginning(host, file.path, hour).await;
            match said.and_then(|reply| files::is_open(file, reply.as_ref().map_err(|stop| *stop), &nothing)) {
                Ok(true) => found.open.push(file),
                Ok(false) => {}
                Err(reason) => found.but = Some(reason),
            }
        }
        Ok(found)
    }

    async fn beginning(&self, host: &str, path: &str, hour: Hour) -> Result<Result<Reply, Stop>, StatusReason> {
        let look = self.get(&Target { host, path }, MOST_BYTES, (Share::Backfill, FILES_WAIT_MS), hour).await;
        look.map(|look| look.end).ok_or(StatusReason::NotCheckedYet)
    }

    /// None if no place among the requests became free in time.
    async fn get(&self, target: &Target<'_>, most: usize, (share, wait_ms): (Share, i64), hour: Hour) -> Option<Look> {
        let place = Place { budget: SITE.to_owned(), owner: Owner::App };
        let pass = self.gate.pass(&place, share, Some(self.now().mono_ms.saturating_add(wait_ms))).await.ok()?;
        let look = self.tools.wire.get(target, most, LIMIT, hour.at(self.now())).await;
        self.tell(&place, pass, &look);
        Some(look)
    }

    /// A site that says "too many" is asked less often, like a provider.
    fn tell(&self, place: &Place, pass: Pass, look: &Look) {
        if let Ok(reply) = &look.end {
            self.gate.heard(place, pass, &Heard { status: reply.status, ..Heard::default() });
        }
    }
}

/// The way leads out of the user's own domains. The site answered, and what is there is none of our business.
fn at_the_border(next: &Next, keyword: Option<&str>) -> Opening {
    if [Next::Login, Next::Lost].contains(next) || keyword.is_some() { Opening::Unknown(StatusReason::SiteBlocksProbe) } else { Opening::Up }
}

fn sum(one: Phases, other: Phases) -> Phases {
    let add = |one: Option<f64>, other: Option<f64>| Some(one? + other?);
    Phases {
        dns: add(one.dns, other.dns),
        connect: add(one.connect, other.connect),
        tls: add(one.tls, other.tls),
        first_byte: add(one.first_byte, other.first_byte),
    }
}
