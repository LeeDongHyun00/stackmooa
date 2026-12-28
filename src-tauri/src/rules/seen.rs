//! Requests and failures as the numbers show them, whether there is a rule for them or not.

use super::values::{query, seconds};
use super::world::World;
use crate::store::StoreError;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const RECENT_SPANS: [i64; 2] = [5 * MINUTE, 10 * MINUTE];
const ENDED_SPANS: [i64; 4] = [10 * MINUTE, 20 * MINUTE, 30 * MINUTE, 40 * MINUTE];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub requests: f64,
    pub server_errors: f64,
    pub client_errors: f64,
}

/// Failed: the server broke (500-599). Refused: the place said no (400-499), which is an ordinary answer unless there are many.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trouble {
    Refused,
    Failed,
}

pub fn share(part: f64, whole: f64) -> f64 {
    if whole > 0.0 { part / whole } else { 0.0 }
}

/// Do the server errors stand out? One or two among many requests do not.
pub fn looks_bad(requests: f64, server_errors: f64) -> bool {
    let ratio = share(server_errors, requests);
    ratio >= 0.02 && (server_errors >= 3.0 || ratio >= 0.2)
}

impl Seen {
    fn is_failed(self) -> bool {
        looks_bad(self.requests, self.server_errors)
    }

    fn is_refused(self) -> bool {
        self.client_errors >= 5.0 && share(self.client_errors, self.requests) >= 0.2
    }

    pub fn trouble(self) -> Option<Trouble> {
        if self.is_failed() { Some(Trouble::Failed) } else { self.is_refused().then_some(Trouble::Refused) }
    }
}

impl World<'_> {
    /// Counted back from what was read, not from now. Where a provider gives one value an hour, five minutes would hold none of it,
    /// and nothing would look like "no failures".
    pub fn span_of(&self, target: &str, window: i64, now: i64) -> Result<(i64, i64), StoreError> {
        let requests = query("http.requests", target, None);
        let end = self.view.read_until(self.service, &requests, now)?;
        Ok((end - window.max(self.view.step_of(self.service, &requests, now)?.unwrap_or_default()), end))
    }

    pub fn seen(&self, target: &str, window: i64, now: i64) -> Result<Seen, StoreError> {
        let (from, end) = self.span_of(target, window, now)?;
        let sum = |metric: &str| Ok::<_, StoreError>(self.view.known_sum(self.service, &query(metric, target, None), from, end)?.sum);
        Ok(Seen { requests: sum("http.requests")?, server_errors: sum("http.server_errors")?, client_errors: sum("http.client_errors")? })
    }

    /// Have the failures of an hour ended? Compared is what the last 10 to 40 minutes showed with what they would have shown at the rate before (λ):
    /// 3√λ fewer, or 2√λ if there was none at all. Asking only for ten minutes without a failure would call it over again and again where few requests come.
    fn has_ended(&self, target: &str, hour: Seen, now: i64, count: fn(Seen) -> f64) -> Result<bool, StoreError> {
        for window in ENDED_SPANS {
            let recent = self.seen(target, window, now)?;
            let expected = share(count(hour) - count(recent), hour.requests - recent.requests) * recent.requests;
            let found = count(recent);
            let spare = if found == 0.0 { 2.0 } else { 3.0 };
            if expected > 0.0 && found <= expected - spare * expected.sqrt() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Does it fail now: it shows in the last five or ten minutes, or the failures of the last hour have not ended yet.
    pub fn trouble_now(&self, target: &str, now: i64) -> Result<Option<Trouble>, StoreError> {
        let mut found = Vec::new();
        for window in RECENT_SPANS {
            found.extend(self.seen(target, window, now)?.trouble());
        }
        let hour = self.seen(target, HOUR, now)?;
        if hour.is_failed() && !self.has_ended(target, hour, now, |seen| seen.server_errors)? {
            found.push(Trouble::Failed);
        }
        if hour.is_refused() && !self.has_ended(target, hour, now, |seen| seen.client_errors)? {
            found.push(Trouble::Refused);
        }
        Ok(found.into_iter().max())
    }

    /// After the condition ended: were there enough requests that succeeded? Only that shows that it is over. Refused requests are no success.
    pub fn has_succeeded(&self, target: &str, since: i64) -> Result<bool, StoreError> {
        const ENOUGH: f64 = 3.0;
        let sum = |metric: &str| Ok::<_, StoreError>(self.view.known_sum(self.service, &query(metric, target, None), since, self.now)?.sum);
        let server_errors = sum("http.server_errors")?;
        let successes = sum("http.requests")? - server_errors - sum("http.client_errors")?;
        Ok(successes >= ENOUGH && successes >= server_errors)
    }
}

/// Longer spans than this are still true for a while after the trouble has ended.
pub fn is_long(window_sec: u32) -> bool {
    f64::from(window_sec) > seconds(10 * MINUTE)
}
