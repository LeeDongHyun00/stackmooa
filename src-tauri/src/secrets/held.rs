use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::name::random_id;
use super::{Secret, SecretError};
use crate::contracts::ingest::Provider;

const KEEP_MS: i64 = 10 * 60 * 1000;
/// Clocks are set right by a moment now and then, and two calls can read the time in one order and arrive in the other.
const CLOCK_STEP_MS: i64 = 5_000;

/// Checked tokens that wait to be saved. The window gets only the `checkId`; the token never goes back to it.
///
/// All times are UTC milliseconds. Whoever owns this calls [`Held::drop_expired`] every minute, so that a
/// token also goes when nobody asks for it again.
#[derive(Debug, Default)]
pub struct Held(Mutex<HashMap<String, Slot>>);

#[derive(Debug)]
enum Slot {
    Waiting(Arc<Waiting>),
    /// Of the rest only the id is remembered, for the right answer.
    Taken,
    Saved,
    Expired,
}

#[derive(Debug)]
struct Waiting {
    provider: Provider,
    secret: Secret,
    since_ms: i64,
}

impl Waiting {
    /// If the clock went far back nobody knows how long it has been. Then the time counts as over.
    fn is_over(&self, now_ms: i64) -> bool {
        !(-CLOCK_STEP_MS..KEEP_MS).contains(&now_ms.saturating_sub(self.since_ms))
    }
}

impl Held {
    /// Returns the `checkId`.
    pub fn hold(&self, provider: Provider, secret: Secret, now_ms: i64) -> Result<String, SecretError> {
        self.drop_expired(now_ms);
        let check_id = random_id()?;
        self.slots().insert(check_id.clone(), Slot::Waiting(Arc::new(Waiting { provider, secret, since_ms: now_ms })));
        Ok(check_id)
    }

    /// `Expired` if its time is over, `BeingSaved` or `Saved` if someone took it before, `NotFound` if there never
    /// was such a check.
    pub fn take(&self, check_id: &str, now_ms: i64) -> Result<Taken<'_>, SecretError> {
        self.drop_expired(now_ms);
        let mut slots = self.slots();
        let slot = slots.get_mut(check_id).ok_or(SecretError::NotFound)?;
        let waiting = match slot {
            Slot::Waiting(waiting) => Arc::clone(waiting),
            Slot::Taken => return Err(SecretError::BeingSaved),
            Slot::Saved => return Err(SecretError::Saved),
            Slot::Expired => return Err(SecretError::Expired),
        };
        *slot = Slot::Taken;
        Ok(Taken { held: self, check_id: check_id.to_owned(), waiting, is_saved: false })
    }

    /// Whether this check can still be saved, or is being saved
    pub fn is_waiting(&self, check_id: &str) -> bool {
        matches!(self.slots().get(check_id), Some(Slot::Waiting(_) | Slot::Taken))
    }

    pub fn drop_expired(&self, now_ms: i64) {
        for slot in self.slots().values_mut() {
            if matches!(slot, Slot::Waiting(waiting) if waiting.is_over(now_ms)) {
                *slot = Slot::Expired;
            }
        }
    }

    fn slots(&self) -> MutexGuard<'_, HashMap<String, Slot>> {
        // Every change is a single step, so a panic elsewhere can't leave half a slot.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A token on its way into the vault. Dropped without [`Taken::saved`], it goes back and can be tried again
/// until its time is over.
#[derive(Debug)]
pub struct Taken<'a> {
    held: &'a Held,
    check_id: String,
    waiting: Arc<Waiting>,
    is_saved: bool,
}

impl Taken<'_> {
    pub fn provider(&self) -> Provider {
        self.waiting.provider
    }

    pub fn secret(&self) -> &Secret {
        &self.waiting.secret
    }

    /// Call it when both the entry and its row are written.
    pub fn saved(mut self) {
        self.is_saved = true;
    }
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        let slot = if self.is_saved { Slot::Saved } else { Slot::Waiting(Arc::clone(&self.waiting)) };
        self.held.slots().insert(self.check_id.clone(), slot);
    }
}
