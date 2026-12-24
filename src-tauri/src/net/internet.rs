//! "No internet" and "the provider doesn't answer" are different reasons. The two public status pages tell them apart (A-11).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::budget::{Gate, Owner, Place, Share};

use super::address::{Address, Bases, Host};
use super::http::Http;

/// The budget and the time of `probe.control` in `external.json`. A test compares them.
pub const BUDGET: &str = "status_pages";
pub const TIME: Duration = Duration::from_secs(5);
const COUNTS_FOR_MS: i64 = 60_000;
const PAGES: [Host; 2] = [Host::SupabaseStatus, Host::VercelStatus];

/// Has a GET of its own that can't take a token. It also learns from the requests of the others: the collectors of the status
/// pages share a small budget with it, and without internet they would use it up before anybody can ask.
pub struct Internet {
    http: Http,
    gate: Arc<Gate>,
    bases: Arc<Bases>,
    asking: tokio::sync::Mutex<()>,
    known: Mutex<Known>,
}

/// Monotonic times. Only the last 60 seconds count.
#[derive(Default)]
struct Known {
    page_answered_ms: Option<i64>,
    /// The Supabase and the Vercel page, since any host last answered
    silent_ms: [Option<i64>; 2],
}

impl Internet {
    pub fn new(http: Http, gate: Arc<Gate>, bases: Arc<Bases>) -> Self {
        Self { http, gate, bases, asking: tokio::sync::Mutex::default(), known: Mutex::default() }
    }

    /// Every request tells whether an answer came.
    pub fn learn(&self, host: Host, answered: bool) {
        let now_ms = self.now_ms();
        let page = PAGES.iter().position(|page| *page == host);
        let mut known = self.known();
        if answered {
            known.silent_ms = [None; 2];
            // Only a page counts for a while. A provider answers so often that a lost connection would show late.
            if page.is_some() {
                known.page_answered_ms = Some(now_ms);
            }
        } else if let Some(page) = page {
            known.silent_ms[page] = Some(now_ms);
        }
    }

    /// `None`: nobody knows, because the budget didn't allow asking both pages.
    pub async fn works(&self) -> Option<bool> {
        // Whoever comes while somebody asks waits for the same result.
        let _asking = self.asking.lock().await;
        for (number, host) in PAGES.into_iter().enumerate() {
            if let Some(works) = self.recently() {
                return Some(works);
            }
            if !self.counts(self.known().silent_ms[number]) {
                self.ask(host).await;
            }
        }
        self.recently()
    }

    fn recently(&self) -> Option<bool> {
        let known = self.known();
        if known.silent_ms.iter().all(|silent_ms| self.counts(*silent_ms)) {
            return Some(false);
        }
        self.counts(known.page_answered_ms).then_some(true)
    }

    fn counts(&self, at_ms: Option<i64>) -> bool {
        at_ms.is_some_and(|at_ms| self.now_ms().saturating_sub(at_ms) < COUNTS_FOR_MS)
    }

    async fn ask(&self, host: Host) {
        let Ok(address) = Address::status_page(&self.bases, host) else { return };
        let place = Place { budget: BUDGET.to_owned(), owner: Owner::App };
        let Ok(pass) = self.gate.try_pass(&place, Share::Demand) else { return };
        let heard = match self.http.get(&address, None, TIME, |_| false).await {
            Ok(reply) => Some(reply.heard),
            Err(broken) => broken.heard,
        };
        if let Some(heard) = &heard {
            self.gate.heard(&place, pass, heard);
        }
        self.learn(host, heard.is_some());
    }

    fn now_ms(&self) -> i64 {
        self.gate.clock().now().mono_ms
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
