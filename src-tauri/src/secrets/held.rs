use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::name::random_id;
use super::{Secret, SecretError};
use crate::contracts::ingest::Provider;

const KEEP_MS: i64 = 10 * 60 * 1000;

/// Checked tokens that wait to be saved. The window gets only the `checkId`; the token never goes back to it.
///
/// All times are UTC milliseconds. Whoever owns this calls [`Held::drop_expired`] every minute, so that a
/// token also goes when nobody asks for it again.
#[derive(Debug, Default)]
pub struct Held(Mutex<HashMap<String, Slot>>);

#[derive(Debug)]
enum Slot {
    Waiting(Arc<Waiting>),
    /// Taken, saved or too old. Only the id is remembered, so that the answer can be "check again".
    Over,
}

#[derive(Debug)]
struct Waiting {
    provider: Provider,
    secret: Secret,
    since_ms: i64,
}

impl Waiting {
    /// If the clock went backwards nobody knows how long it has been. Then the time counts as over.
    fn is_over(&self, now_ms: i64) -> bool {
        !(0..KEEP_MS).contains(&now_ms.saturating_sub(self.since_ms))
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

    /// `Expired` if its time is over or someone took it before, `NotFound` if there never was such a check.
    pub fn take(&self, check_id: &str, now_ms: i64) -> Result<Taken<'_>, SecretError> {
        self.drop_expired(now_ms);
        let mut slots = self.slots();
        let slot = slots.get_mut(check_id).ok_or(SecretError::NotFound)?;
        match std::mem::replace(slot, Slot::Over) {
            Slot::Waiting(waiting) => Ok(Taken { held: self, check_id: check_id.to_owned(), waiting, is_saved: false }),
            Slot::Over => Err(SecretError::Expired),
        }
    }

    pub fn drop_expired(&self, now_ms: i64) {
        for slot in self.slots().values_mut() {
            if matches!(slot, Slot::Waiting(waiting) if waiting.is_over(now_ms)) {
                *slot = Slot::Over;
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
        if !self.is_saved {
            self.held.slots().insert(self.check_id.clone(), Slot::Waiting(Arc::clone(&self.waiting)));
        }
    }
}
