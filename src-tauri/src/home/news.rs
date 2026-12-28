//! Good news for a few minutes: a problem that is over, and a deployment after which things go on as before. Neither is said while a
//! problem is open or a place can't be read. The model is scripts/stage1/lib/news.ts.

use super::Home;
use super::glance::is_counted;
use super::say::{lasting, with};
use super::seen::{HOUR, MINUTE};
use crate::contracts::common::{MessageParam, Nature, Severity};
use crate::contracts::ingest::Presence;
use crate::contracts::rules::{Aggregation, SplitSide};
use crate::contracts::screen::{Finding, FindingStatus, Headline, HeadlineLink, Tone};
use crate::rules::{query, seconds, share};
use crate::store::{Answer, Labels, MIN_KNOWN_RATIO, Span, StoreError, time};

/// So long is something news.
pub const NEWS: i64 = 10 * MINUTE;
/// Sooner after a deployment nothing can be said.
const SOONEST: i64 = 3 * MINUTE;
/// A log may be this late. If more of the time since the deployment was not read, nobody knows how it goes on.
const LATEST: i64 = 4 * MINUTE;
/// So many requests should have come since the deployment at the rate before it. With fewer, one failure in twenty would not show.
const ENOUGH: f64 = 20.0;
/// More or fewer requests than this, or answers this much slower, are not "as before".
const TIMES_REQUESTS: f64 = 2.0;
const TIMES_SLOWER: f64 = 1.5;
/// Refused requests are ordinary answers, and their share moves a little by itself.
const MORE_REFUSED: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Compared {
    Same,
    Different,
    NotCounted,
}

/// The problem that ended last, if that was seen and is still news. Without a sentence that it is over nobody saw it end.
pub fn just_over(findings: &[Finding], now: i64) -> Result<Option<&Finding>, StoreError> {
    let mut last: Option<(i64, &Finding)> = None;
    for finding in findings {
        let is_told = finding.status == FindingStatus::Resolved && finding.recovery.is_some();
        let Some(end) = finding.resolved_at.as_ref().filter(|_| is_told && (finding.nature == Nature::Incident || finding.severity == Severity::Critical))
        else {
            continue;
        };
        let end = time(end)?;
        if now - end < NEWS && last.is_none_or(|(before, _)| end > before) {
            last = Some((end, finding));
        }
    }
    Ok(last.map(|(_, finding)| finding))
}

pub fn over_headline(finding: &Finding) -> Result<Headline, StoreError> {
    let began = time(finding.began_at.as_ref().unwrap_or(&finding.started_at))?;
    let end = finding.resolved_at.as_ref().map(time).transpose()?.unwrap_or(began);
    let what = finding.recovery.clone().map(|recovery| with("headline.over_what", [("what", MessageParam::Message(Box::new(recovery)))]));
    Ok(Headline {
        tone: Tone::Change,
        message: with("headline.over", [("duration", lasting(end - began))]),
        detail: what,
        link: Some(HeadlineLink::Finding { id: finding.id.clone(), opened_at: finding.started_at.clone() }),
    })
}

impl Home<'_> {
    /// Was this place counted before and after the deployment, and does it go on as before?
    fn compare(&self, target: &str, at: i64) -> Result<Compared, StoreError> {
        let (view, service, now) = (self.world.view, self.world.service, self.world.now);
        let p95 = Labels::from([("stat".to_owned(), "p95".to_owned())]);
        let read = |metric: &str, side: SplitSide, agg: Aggregation, dims: Option<&Labels>| -> Result<Option<f64>, StoreError> {
            let span = Span { agg, window: HOUR, offset: 0, now, min_known: MIN_KNOWN_RATIO, split: Some((at, side)) };
            Ok(match view.metric(service, &query(metric, target, dims), &span)? {
                Answer::Known(number) => Some(number),
                Answer::Unknown(_) => None,
            })
        };
        let sums = |metric: &str| -> Result<(Option<f64>, Option<f64>), StoreError> {
            Ok((read(metric, SplitSide::Before, Aggregation::Sum, None)?, read(metric, SplitSide::After, Aggregation::Sum, None)?))
        };
        let (before, after) = sums("http.requests")?;
        let (failed_before, failed) = sums("http.server_errors")?;
        let is_above_zero = |one: &f64| *one > 0.0;
        if let Some(failed) = failed.filter(is_above_zero) {
            let shares = failed_before.zip(before.filter(is_above_zero)).zip(after.filter(is_above_zero));
            if !shares.is_some_and(|((failed_before, before), after)| share(failed, after) <= share(failed_before, before)) {
                return Ok(Compared::Different);
            }
        }
        // Hardly anything came here before, so there is nothing to compare with.
        let read_to = view.read_until(service, &query("http.requests", target, None), now)?;
        let since = read_to - at;
        let expected = before.unwrap_or(0.0) / seconds(HOUR) * seconds(since);
        let Some(before) = before.filter(|_| expected >= ENOUGH) else { return Ok(Compared::NotCounted) };
        let Some(after) = after.filter(|_| failed.is_some() && since >= SOONEST && now - read_to < LATEST) else { return Ok(Compared::Different) };
        if after > expected * TIMES_REQUESTS || after * TIMES_REQUESTS < expected {
            return Ok(Compared::Different);
        }
        if let (Some(refused_before), Some(refused)) = sums("http.client_errors")?
            && share(refused, after) > share(refused_before, before) + MORE_REFUSED
        {
            return Ok(Compared::Different);
        }
        let slow_before = read("http.latency_ms", SplitSide::Before, Aggregation::Avg, Some(&p95))?;
        let slow = read("http.latency_ms", SplitSide::After, Aggregation::Avg, Some(&p95))?;
        let is_slower = slow.zip(slow_before).is_some_and(|(slow, before)| slow > before * TIMES_SLOWER);
        Ok(if is_slower { Compared::Different } else { Compared::Same })
    }

    /// At how many places requests are counted that go on as before the deployment. 0 if that can't be said of all of them.
    pub fn same_as_before(&self, at: i64) -> Result<usize, StoreError> {
        let mut same = 0;
        for node in self.world.map.nodes.iter().filter(|node| node.presence == Presence::Present && is_counted(node.kind)) {
            match self.compare(&node.id.0, at)? {
                Compared::Different => return Ok(0),
                Compared::Same => same += 1,
                Compared::NotCounted => {}
            }
        }
        Ok(same)
    }
}
