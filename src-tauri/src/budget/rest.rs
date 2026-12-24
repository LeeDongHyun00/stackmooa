//! How long to rest after a 429

use time::OffsetDateTime;
use time::format_description::well_known::Rfc2822;

use crate::contracts::registry::ResetHeader;

/// The answer doesn't say how long, or says something useless.
const UNKNOWN_REST_MS: i64 = 60_000;
const LONGEST_REST_MS: i64 = 3_600_000;

/// `Retry-After` counts before the reset header. A value that can't be read or lies in the past is passed over.
pub fn rest_ms(retry_after: Option<&str>, reset: Option<&str>, kind: ResetHeader, wall_ms: i64) -> i64 {
    let after = retry_after.and_then(|text| told_ms(text, wall_ms));
    let reset = || match kind {
        ResetHeader::SecondsLeft => reset.and_then(seconds),
        ResetHeader::UnixSeconds => reset.and_then(seconds).map(|at_ms| at_ms.saturating_sub(wall_ms)),
        ResetHeader::None => None,
    };
    let useful = |ms: &i64| *ms > 0;
    longest(after.filter(useful).or_else(|| reset().filter(useful)).unwrap_or(UNKNOWN_REST_MS))
}

/// What `Retry-After` says: seconds, or a date such as "Wed, 21 Oct 2026 07:28:00 GMT"
pub fn told_ms(retry_after: &str, wall_ms: i64) -> Option<i64> {
    seconds(retry_after).or_else(|| Some(date_ms(retry_after)?.saturating_sub(wall_ms)))
}

/// A date of HTTP in UTC milliseconds
pub fn date_ms(text: &str) -> Option<i64> {
    let at = OffsetDateTime::parse(text.trim(), &Rfc2822).ok()?;
    Some(at.unix_timestamp().saturating_mul(1000))
}

/// Never negative, never more than an hour
pub fn longest(ms: i64) -> i64 {
    ms.clamp(0, LONGEST_REST_MS)
}

/// Whole seconds as milliseconds
fn seconds(text: &str) -> Option<i64> {
    let text = text.trim();
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    // Too large for i64 is still a number: far in the future, not unreadable.
    digits.then(|| text.parse::<i64>().unwrap_or(i64::MAX).saturating_mul(1000))
}
