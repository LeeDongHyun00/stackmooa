//! One run of a collector: ask, repeat where that helps, and say what came of it

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use crate::budget::{Gate, Heard, Pass, Place, Share};
use crate::contracts::collectors::Collector;
use crate::contracts::common::StatusReason;

use super::address::{Address, Bases, Host, Refusal, Span, Values};
use super::http::{Bearer, Broken, Cause, Http, Reply, Trouble};
use super::internet::Internet;
use super::meaning;

/// The waits before the second and the third try. How many there are at most says `Collector.tries`.
pub(super) const REPEATS: [f64; 2] = [2000.0, 8000.0];
/// ±30%
const SPREAD: f64 = 0.3;
/// Who wants to be left alone for longer gets no repeat. The next regular run comes anyway.
const LONGEST_WAIT_MS: i64 = 60_000;

/// Gives numbers from 0 to 1.
pub type Chance = Arc<dyn Fn() -> f64 + Send + Sync>;

pub struct Call<'a> {
    pub collector: &'a Collector,
    pub values: &'a Values,
    /// Which share of the budget pays. `Backfill` also asks the way the file wants it for the past.
    pub share: Share,
    /// Only for log questions
    pub span: Option<Span>,
    /// When the next regular run of this collector is due, on the clock of the `Gate` (monotonic). A repeat that can't
    /// go before that is dropped.
    pub next_run_ms: Option<i64>,
}

#[derive(PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
    /// When it was given, on the clock of the provider. The one of this PC can be wrong.
    pub date_ms: Option<i64>,
    /// How many tries before this one the provider may have carried out all the same
    pub earlier: usize,
}

/// A body can hold personal data, so it is never printed.
impl fmt::Debug for Answer {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "Answer {{ status: {}, body: {} bytes }}", self.status, self.body.len())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    /// Nothing was sent.
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error("reading failed: {:?}", .0.reason)]
    Failed(Failed),
}

/// Whether the internet worked when the last try failed
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Online {
    /// The last try had an answer, or somebody else answered after it.
    Yes,
    No,
    /// Nobody could be asked. `ProviderError` and `Timeout` then only say what it looked like: the fault can lie anywhere.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    pub reason: StatusReason,
    pub online: Online,
    /// The status of the last try, if an answer came
    pub status: Option<u16>,
    /// The names a 403 gives, as the provider writes them
    pub missing_permissions: Vec<String>,
    pub tries: usize,
    /// How far the clock of this PC is ahead of whoever answered the last try. A no tells the time as well as a yes.
    pub ahead_ms: Option<i64>,
}

/// One try that brought nothing
struct Miss {
    reason: StatusReason,
    status: Option<u16>,
    missing_permissions: Vec<String>,
    may_pass: bool,
    /// How long the provider wants to be left alone before the next try
    wait_ms: i64,
    cause: Option<Cause>,
    ahead_ms: Option<i64>,
}

impl Miss {
    /// Whether the provider may have done what was asked, though no answer came. Not if it said no, and not without a connection.
    fn may_be_carried_out(&self) -> bool {
        match self.status {
            Some(status) => meaning::is_success(status) || status >= 500,
            None => !matches!(self.cause, Some(Cause::Dns | Cause::Connect | Cause::Tls)),
        }
    }
}

enum Next {
    Go(Pass),
    /// There is no other try. `after_wait`: that only turned out after waiting for it.
    Stop {
        after_wait: bool,
    },
}

pub struct Runner {
    http: Http,
    gate: Arc<Gate>,
    internet: Arc<Internet>,
    chance: Chance,
    bases: Arc<Bases>,
}

impl Runner {
    pub fn new(http: Http, gate: Arc<Gate>, internet: Arc<Internet>, chance: Chance, bases: Arc<Bases>) -> Self {
        Self { http, gate, internet, chance, bases }
    }

    /// The first try waits for the budget as long as it takes.
    pub async fn run(&self, call: &Call<'_>, host: Host, place: &Place, bearer: Option<&Bearer>) -> Result<Answer, Failure> {
        let address = Address::of(&self.bases, host, call.collector, call.values, call.share, call.span)?;
        let mut pass = self.gate.pass(place, call.share, None).await.map_err(Refusal::from)?;
        let (mut tries, mut earlier) = (1, 0);
        loop {
            let miss = match self.ask(call, place, &address, bearer, pass).await {
                Ok(answer) => return Ok(Answer { earlier, ..answer }),
                Err(miss) => miss,
            };
            let was_carried_out = miss.may_be_carried_out();
            let answers = self.internet.answers();
            match self.next_try(call, place, &miss, tries).await {
                Next::Go(next) => pass = next,
                Next::Stop { after_wait } => {
                    let online = self.online(&miss, answers, after_wait).await;
                    return Err(Failure::Failed(settle(&call.collector.id, miss, online, tries)));
                }
            }
            tries += 1;
            earlier += usize::from(was_carried_out);
        }
    }

    pub async fn is_online(&self) -> Online {
        match self.internet.works(self.internet.answers()).await {
            Some(true) => Online::Yes,
            Some(false) => Online::No,
            None => Online::Unknown,
        }
    }

    /// `answers`: how many there were, from any host, when the last try was over
    async fn online(&self, miss: &Miss, answers: u64, after_wait: bool) -> Online {
        if miss.status.is_some() {
            return Online::Yes;
        }
        match self.internet.works(answers).await {
            Some(false) => Online::No,
            // Whoever answered after a wait may have done so only once the line was back.
            Some(true) if !after_wait => Online::Yes,
            _ => Online::Unknown,
        }
    }

    async fn ask(&self, call: &Call<'_>, place: &Place, address: &Address, bearer: Option<&Bearer>, pass: Pass) -> Result<Answer, Miss> {
        let collector = call.collector;
        let time = Duration::from_secs(u64::from(collector.timeout_sec));
        let on_way = self.internet.sets_out(address.host());
        let replied = self.http.get(address, bearer, time, |status| meaning::wants_body(collector, status)).await;
        let heard = match &replied {
            Ok(reply) => Some(&reply.heard),
            Err(broken) => broken.heard.as_ref(),
        };
        if let Some(heard) = heard {
            self.gate.heard(place, pass, heard);
        }
        self.internet.learn(address.host(), heard.is_some());
        drop(on_way);
        let wall_ms = self.gate.clock().now().wall_ms;
        let wait_ms = heard.and_then(|heard| heard.retry_after_ms(wall_ms)).unwrap_or(0);
        let ahead_ms = heard.and_then(Heard::date_ms).map(|date_ms| wall_ms.saturating_sub(date_ms));
        let result = judge(collector, replied, bearer.is_some()).map_err(|miss| Miss { wait_ms, ahead_ms, ..miss });
        if let Err(miss) = &result {
            let took_ms = self.gate.clock().now().mono_ms.saturating_sub(pass.at.mono_ms);
            log::warn!("{}", log_line(&collector.id, miss, took_ms));
        }
        result
    }

    /// Waits for the next try. If it can be seen now that it won't go before the next regular run, nobody waits for it.
    async fn next_try(&self, call: &Call<'_>, place: &Place, miss: &Miss, tries: usize) -> Next {
        const NONE: Next = Next::Stop { after_wait: false };
        let most = usize::try_from(call.collector.tries).unwrap_or(usize::MAX);
        if tries >= most || !miss.may_pass || miss.wait_ms > LONGEST_WAIT_MS {
            return NONE;
        }
        let Some(usual_ms) = REPEATS.get(tries - 1) else { return NONE };
        let delay_ms = spread(*usual_ms, (self.chance)()).max(miss.wait_ms);
        let clock = self.gate.clock();
        let at_ms = self.gate.soonest(place, call.share, clock.now().mono_ms.saturating_add(delay_ms));
        if call.next_run_ms.is_some_and(|due_ms| at_ms >= due_ms) {
            return NONE;
        }
        clock.sleep(delay_ms).await;
        // Others may have taken the place meanwhile.
        self.gate.pass(place, call.share, call.next_run_ms).await.map_or(Next::Stop { after_wait: true }, Next::Go)
    }
}

/// The last word on a run, and its line in the app log if that says more than the one of the last try
fn settle(collector: &str, miss: Miss, online: Online, tries: usize) -> Failed {
    let reason = if online == Online::No { StatusReason::NetworkDown } else { miss.reason };
    if tries > 1 || online != Online::Yes {
        let doubt = if online == Online::Unknown { ", and nobody knows whether the internet works" } else { "" };
        log::warn!("{collector}: {reason:?} after {tries} tries{doubt}");
    }
    Failed { reason, online, status: miss.status, missing_permissions: miss.missing_permissions, tries, ahead_ms: miss.ahead_ms }
}

#[allow(clippy::cast_possible_truncation)]
fn spread(ms: f64, chance: f64) -> i64 {
    let chance = if chance.is_nan() { 0.5 } else { chance.clamp(0.0, 1.0) };
    (ms * (1.0 - SPREAD + 2.0 * SPREAD * chance)).round() as i64
}

fn judge(collector: &Collector, replied: Result<Reply, Broken>, with_token: bool) -> Result<Answer, Miss> {
    let Reply { heard, body, is_cut } = replied.map_err(broke)?;
    let status = heard.status;
    let miss = |reason| Miss { reason, status: Some(status), missing_permissions: Vec::new(), may_pass: false, wait_ms: 0, cause: None, ahead_ms: None };
    if meaning::is_success(status) {
        let body = body.unwrap_or_default();
        return meaning::from_body(collector, status, &body)
            .map_or(Ok(Answer { status, body, date_ms: heard.date_ms(), earlier: 0 }), |reason| Err(miss(reason)));
    }
    let reason = if is_cut && meaning::depends_on_body(collector, status) {
        // It may have been about the token or about a permission.
        StatusReason::ProviderError
    } else {
        meaning::reason(collector, status, body.as_deref(), with_token)
    };
    let names = body.filter(|_| status == 403).map(|body| meaning::missing_permissions(&body));
    let cause = is_cut.then_some(Cause::Broken);
    Err(Miss { missing_permissions: names.unwrap_or_default(), may_pass: is_cut || meaning::is_passing(status), cause, ..miss(reason) })
}

fn broke(broken: Broken) -> Miss {
    let (reason, may_pass, cause) = match broken.trouble {
        Trouble::Timeout => (StatusReason::Timeout, true, None),
        Trouble::Cut(cause) => (StatusReason::ProviderError, true, Some(cause)),
        Trouble::Unreadable => (StatusReason::FormatChanged, false, None),
    };
    Miss { reason, status: broken.heard.map(|heard| heard.status), missing_permissions: Vec::new(), may_pass, wait_ms: 0, cause, ahead_ms: None }
}

/// Everything the app log gets to see of a try
fn log_line(collector: &str, miss: &Miss, took_ms: i64) -> String {
    let status = miss.status.map_or_else(|| "no answer".to_owned(), |status| status.to_string());
    let cause = miss.cause.map(|cause| format!(" ({})", cause.code())).unwrap_or_default();
    format!("{collector}: {status}{cause}, {:?}, {took_ms} ms", miss.reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_may_have_got_through_counts_as_carried_out() {
        let of = |status, cause| {
            Miss { reason: StatusReason::ProviderError, status, missing_permissions: Vec::new(), may_pass: true, wait_ms: 0, cause, ahead_ms: None }
                .may_be_carried_out()
        };
        assert!([None, Some(Cause::Broken)].map(|cause| of(None, cause)).iter().all(|one| *one), "a timeout, or a line that broke");
        assert!([Cause::Dns, Cause::Connect, Cause::Tls].iter().all(|cause| !of(None, Some(*cause))), "it never got out");
        assert_eq!([200, 503, 403, 429].map(|status| of(Some(status), None)), [true, true, false, false]);
    }

    #[test]
    fn spreads_the_waits_by_thirty_percent_and_survives_a_broken_die() {
        assert_eq!([0.0, 0.5, 1.0].map(|chance| spread(2000.0, chance)), [1400, 2000, 2600]);
        assert_eq!([0.0, 0.5, 1.0].map(|chance| spread(8000.0, chance)), [5600, 8000, 10400]);
        assert_eq!([-5.0, 9.0, f64::NAN].map(|chance| spread(2000.0, chance)), [1400, 2600, 2000]);
    }

    #[test]
    fn the_app_log_sees_id_status_reason_and_time() {
        let missing_permissions = vec!["names_stay_out".to_owned()];
        let miss =
            Miss { reason: StatusReason::MissingPermission, status: Some(403), missing_permissions, may_pass: false, wait_ms: 0, cause: None, ahead_ms: None };
        assert_eq!(log_line("supabase.organization", &miss, 120), "supabase.organization: 403, MissingPermission, 120 ms");
        assert_eq!(log_line("a", &Miss { status: None, cause: Some(Cause::Tls), ..miss }, 1), "a: no answer (tls), MissingPermission, 1 ms");
    }
}
