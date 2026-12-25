//! Tools only tests use

use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};

use super::{Clock, Moment};

/// 2026-12-24T00:00:00Z
pub const START_MS: i64 = 1_798_070_400_000;

/// A clock that only moves when somebody sleeps on it or a test moves it
pub struct FakeClock {
    now: Mutex<Moment>,
    slept: Mutex<Vec<i64>>,
    when_slept: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl FakeClock {
    pub fn new() -> Self {
        Self { now: Mutex::new(Moment { wall_ms: START_MS, mono_ms: 0 }), slept: Mutex::new(Vec::new()), when_slept: Mutex::default() }
    }

    pub fn advance(&self, ms: i64) {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        now.wall_ms += ms;
        now.mono_ms += ms;
    }

    /// Somebody sets the clock of the PC, or a Mac slept.
    pub fn move_wall(&self, ms: i64) {
        self.now.lock().unwrap().wall_ms += ms;
    }

    /// Happens once, at the end of the next sleep and before the sleeper goes on.
    pub fn when_slept(&self, then: impl FnOnce() + Send + 'static) {
        *self.when_slept.lock().unwrap() = Some(Box::new(then));
    }

    pub fn slept(&self) -> Vec<i64> {
        self.slept.lock().unwrap().clone()
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Moment {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sleep(&self, ms: i64) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            self.slept.lock().unwrap().push(ms);
            self.advance(ms);
            let then = self.when_slept.lock().unwrap().take();
            if let Some(then) = then {
                then();
            }
            // Lets the others in line move, as a real sleep would.
            tokio::task::yield_now().await;
        })
    }
}
