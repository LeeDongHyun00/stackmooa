//! "No internet" and "the provider doesn't answer" are different reasons. The two public status pages tell them apart (A-11).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::budget::{Gate, Moment, Owner, Place, STATUS_PAGES, Share};

use super::address::{Address, Bases, Host};
use super::http::Http;

/// The time of `probe.control` in `external.json`. A test compares them.
pub const TIME: Duration = Duration::from_secs(5);
const COUNTS_FOR_MS: i64 = 60_000;
/// Longer than any page has to wait for its next look
const AT_MOST_MS: i64 = 2 * COUNTS_FOR_MS;
const PAGES: [Host; 2] = [Host::SupabaseStatus, Host::VercelStatus];

/// Has a GET of its own that can't take a token. One place of the budget of the status pages is kept for it. The other may go to
/// a collector of these pages, so it also learns from the requests of the others.
pub struct Internet {
    http: Http,
    gate: Arc<Gate>,
    bases: Arc<Bases>,
    asking: tokio::sync::Mutex<()>,
    known: Mutex<Known>,
}

#[derive(Default)]
struct Known {
    page_answered: Option<Moment>,
    /// The Supabase and the Vercel page, since any host last answered
    silent: [Option<Moment>; 2],
    /// How many answers came, from any host
    answers: u64,
}

impl Internet {
    pub fn new(http: Http, gate: Arc<Gate>, bases: Arc<Bases>) -> Self {
        Self { http, gate, bases, asking: tokio::sync::Mutex::default(), known: Mutex::default() }
    }

    /// Every request tells whether an answer came.
    pub fn learn(&self, host: Host, answered: bool) {
        let now = self.gate.clock().now();
        let page = PAGES.iter().position(|page| *page == host);
        let mut known = self.known();
        if answered {
            known.answers += 1;
            known.silent = [None; 2];
            // Only a page counts for a while. A provider answers so often that a lost connection would show late.
            if page.is_some() {
                known.page_answered = Some(now);
            }
        } else if let Some(page) = page {
            known.silent[page] = Some(now);
        }
    }

    pub fn answers(&self) -> u64 {
        self.known().answers
    }

    /// `answers`: how many there were when the last try went out. One more since then, from whatever host, is proof enough.
    /// `None`: nobody knows, because the budget didn't allow asking both pages.
    pub async fn works(&self, answers: u64) -> Option<bool> {
        // Whoever comes while somebody asks waits for the same result.
        let _asking = self.asking.lock().await;
        for (number, host) in PAGES.into_iter().enumerate() {
            if let Some(works) = self.recently(answers) {
                return Some(works);
            }
            let silent = self.known().silent[number];
            if !self.is_younger(silent, COUNTS_FOR_MS) {
                self.ask(host).await;
            }
        }
        // A page that couldn't be asked again was silent a moment ago, and nobody has answered since.
        self.recently(answers).or_else(|| self.both_silent(AT_MOST_MS).then_some(false))
    }

    fn recently(&self, answers: u64) -> Option<bool> {
        if self.answers() != answers {
            return Some(true);
        }
        if self.both_silent(COUNTS_FOR_MS) {
            return Some(false);
        }
        let page_answered = self.known().page_answered;
        self.is_younger(page_answered, COUNTS_FOR_MS).then_some(true)
    }

    fn both_silent(&self, most_ms: i64) -> bool {
        let silent = self.known().silent;
        silent.iter().all(|silent| self.is_younger(*silent, most_ms))
    }

    /// On both clocks. The monotonic one stands still while a Mac sleeps, and the wall clock can be moved.
    fn is_younger(&self, at: Option<Moment>, most_ms: i64) -> bool {
        let now = self.gate.clock().now();
        at.is_some_and(|at| now.mono_ms.saturating_sub(at.mono_ms) < most_ms && (0..most_ms).contains(&now.wall_ms.saturating_sub(at.wall_ms)))
    }

    async fn ask(&self, host: Host) {
        let Ok(address) = Address::status_page(&self.bases, host) else { return };
        let place = Place { budget: STATUS_PAGES.to_owned(), owner: Owner::App };
        let Ok(pass) = self.gate.try_pass(&place, Share::Look) else { return };
        let heard = match self.http.get(&address, None, TIME, |_| false).await {
            Ok(reply) => Some(reply.heard),
            Err(broken) => broken.heard,
        };
        if let Some(heard) = &heard {
            self.gate.heard(&place, pass, heard);
        }
        self.learn(host, heard.is_some());
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
