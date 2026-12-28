//! What the numbers show at a place whether a rule speaks of it or not, and what the app saw when it opened the site itself.
//! The model is scripts/stage1/lib/seen.ts.

use super::Home;
use crate::contracts::ingest::{Caller, NodeKind};
use crate::contracts::rules::{Aggregation, TargetKind};
use crate::rules::{Seen, Trouble, looks_bad, query, share};
use crate::store::{Answer, Labels, MIN_KNOWN_RATIO, MetricQuery, Span, StoreError};

pub const MINUTE: i64 = 60_000;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;
/// Up to here a place with few requests is looked at to see whether its failures may go on.
pub const LONG: i64 = 12 * HOUR;
/// Where fewer come in an hour, one hour does not tell whether the failures have ended.
const FEW_AN_HOUR: f64 = 60.0;
/// So many failures should have been seen again at the rate before, until good requests mean that it is over.
const MISSED_TO_END: f64 = 4.0;
/// The same span as in the rule in-1.site-down.
const PROBE: i64 = 2 * MINUTE;
const CONTROL: i64 = 5 * MINUTE;
const FLAPPING: i64 = 10 * MINUTE;

/// The app opened an address itself, and it fails again and again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeTrouble {
    Site,
    Health,
}

pub fn caller_labels(caller: Caller) -> Labels {
    let name = match caller {
        Caller::Browser => "browser",
        Caller::Phone => "phone",
        Caller::ServerPage => "server_page",
        Caller::EdgeFunction => "edge_function",
        Caller::Unknown => "unknown",
    };
    Labels::from([("caller".to_owned(), name.to_owned())])
}

impl Seen {
    /// Were all requests refused, however few? One alone may have been a mistake of whoever sent it.
    pub fn is_all_refused(self) -> bool {
        self.requests >= 2.0 && self.client_errors == self.requests
    }
}

impl Home<'_> {
    pub fn seen(&self, target: &str, window: i64) -> Result<Seen, StoreError> {
        let key = (target.to_owned(), window);
        if let Some(known) = self.seen_before.borrow().get(&key) {
            return Ok(*known);
        }
        let seen = self.world.seen(target, window, self.world.now)?;
        self.seen_before.borrow_mut().insert(key, seen);
        Ok(seen)
    }

    pub fn known(&self, query: &MetricQuery, from: i64, to: i64) -> Result<f64, StoreError> {
        Ok(self.world.view.known_sum(self.world.service, query, from, to)?.sum)
    }

    /// Wrong passwords and the like in the last hour. Only the sign-in service has them.
    pub fn failed_sign_ins(&self, target: &str) -> Result<f64, StoreError> {
        let (from, end) = self.world.span_of(target, HOUR, self.world.now)?;
        self.known(&query("auth.login_failures", target, None), from, end)
    }

    /// One value of now. None if it is not known.
    pub fn metric(&self, asked: &MetricQuery, agg: Aggregation, window: i64) -> Result<Option<f64>, StoreError> {
        let span = Span { agg, window, offset: 0, now: self.world.now, min_known: MIN_KNOWN_RATIO, split: None };
        Ok(match self.world.view.metric(self.world.service, asked, &span)? {
            Answer::Known(number) => Some(number),
            Answer::Unknown(_) => None,
        })
    }

    /// Do the requests of one kind of caller fail? Among many good requests of the others this does not show in the place's own total.
    pub fn has_failing_caller(&self, target: &str, window: i64) -> Result<bool, StoreError> {
        let Some(node) = self.roads.node(target) else { return Ok(false) };
        let (from, end) = self.world.span_of(target, window, self.world.now)?;
        for callers in self.roads.caller_groups(node) {
            let sum = |metric: &str| {
                callers.iter().try_fold(0.0, |sum, caller| {
                    Ok::<_, StoreError>(sum + self.world.view.known_part(self.world.service, &query(metric, target, Some(&caller_labels(*caller))), from, end)?)
                })
            };
            if looks_bad(sum("http.requests")?, sum("http.server_errors")?) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// May the failures of a place with few requests still go on? It looks back twelve hours: at four requests an hour of which a fifth
    /// fails, almost every second hour shows none, and "all is fine" would come and go.
    pub fn may_still_fail(&self, target: &str) -> Result<bool, StoreError> {
        if self.seen(target, HOUR)?.requests >= FEW_AN_HOUR {
            return Ok(false);
        }
        let (requests, failures) = (query("http.requests", target, None), query("http.server_errors", target, None));
        let end = self.world.view.read_until(self.world.service, &requests, self.world.now)?;
        let Some((from, to)) = self.world.view.span_seen(self.world.service, &failures, end - LONG, end)? else { return Ok(false) };
        let failed = self.known(&failures, from, to)?;
        let ratio = share(failed, self.known(&requests, from, to)?);
        let is_plain = (failed >= 3.0 && ratio >= 0.05) || (failed >= 2.0 && ratio >= 0.2);
        Ok(is_plain && ratio * self.known(&requests, to, end)? < MISSED_TO_END)
    }

    fn probe(&self, metric: &str, target: &str, agg: Aggregation, window: i64) -> Result<Option<f64>, StoreError> {
        self.metric(&query(metric, target, None), agg, window)
    }

    /// Is the internet of this PC gone? Then the site is not to blame, and neither for the first two minutes after it came back.
    pub fn is_offline(&self) -> Result<bool, StoreError> {
        if let Some(known) = self.is_offline.get() {
            return Ok(*known);
        }
        let is_offline = self.look_for_internet()?;
        Ok(*self.is_offline.get_or_init(|| is_offline))
    }

    fn look_for_internet(&self) -> Result<bool, StoreError> {
        for client in self.world.targets_of(TargetKind::Node(NodeKind::Client)) {
            if self.probe("probe.control_ok", client, Aggregation::Last, CONTROL)? == Some(0.0) {
                return Ok(true);
            }
            // It is asked only while the site does not open. The values before count only beside one of the last two minutes.
            let is_back = self.probe("probe.control_ok", client, Aggregation::Last, PROBE)? == Some(1.0);
            if is_back && self.probe("probe.control_ok", client, Aggregation::Min, PROBE)? == Some(0.0) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Asked also where the rule for it is switched off: nothing is called fine then.
    pub fn probe_trouble(&self, target: &str) -> Result<Option<ProbeTrouble>, StoreError> {
        if self.is_offline()? {
            return Ok(None);
        }
        if self.keeps_failing("probe.ok", target)? {
            return Ok(Some(ProbeTrouble::Site));
        }
        Ok(self.keeps_failing("probe.health_ok", target)?.then_some(ProbeTrouble::Health))
    }

    /// Every try failed, or three of ten within ten minutes. Working on and off is not fine either.
    fn keeps_failing(&self, metric: &str, target: &str) -> Result<bool, StoreError> {
        if self.probe(metric, target, Aggregation::Max, PROBE)? == Some(0.0) {
            return Ok(true);
        }
        Ok(self.probe(metric, target, Aggregation::Avg, FLAPPING)?.is_some_and(|opened| opened <= 0.7))
    }

    /// Would "no problems" contradict the numbers, or the colour of a road that leads here?
    pub fn trouble_of(&self, target: &str) -> Result<Option<Trouble>, StoreError> {
        if self.has_failing_caller(target, 5 * MINUTE)? {
            return Ok(Some(Trouble::Failed));
        }
        let hour = self.seen(target, HOUR)?;
        let all_refused = hour.is_all_refused().then_some(Trouble::Refused);
        Ok(all_refused.max(hour.trouble()).max(self.seen(target, 5 * MINUTE)?.trouble()))
    }
}
