//! Time comes in from outside, so that tests can jump in it.

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

use time::OffsetDateTime;

/// One moment on both clocks
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// UTC milliseconds. People and time servers can move this clock.
    pub wall_ms: i64,
    /// Milliseconds on a clock that never goes back. Everything inside one run is measured with it.
    pub mono_ms: i64,
}

pub trait Clock: Send + Sync {
    fn now(&self) -> Moment;
    fn sleep(&self, ms: i64) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

/// The clock of this PC, and the only place in `budget` and `net` that reads one.
///
/// On macOS the monotonic clock stands still while the PC sleeps. Requests then count longer than they have to, never shorter.
/// Whatever has to grow old in time looks at both clocks, as `net/internet.rs` does.
pub struct SystemClock {
    started: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        Self { started: Instant::now() }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Moment {
        let wall_ms = i64::try_from(OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX);
        Moment { wall_ms, mono_ms: i64::try_from(self.started.elapsed().as_millis()).unwrap_or(i64::MAX) }
    }

    fn sleep(&self, ms: i64) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep(Duration::from_millis(u64::try_from(ms).unwrap_or(0))))
    }
}
