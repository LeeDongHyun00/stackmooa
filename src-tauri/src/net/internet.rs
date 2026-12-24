//! "No internet" and "the provider doesn't answer" are different reasons. The two public status pages tell them apart (A-11).

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;

use crate::budget::{Gate, Owner, Place, Share};

use super::address::{Address, Bases, Host};
use super::http::Http;

/// The budget and the time of `probe.control` in `external.json`. A test compares them.
pub const BUDGET: &str = "status_pages";
pub const TIME: Duration = Duration::from_secs(5);
const COUNTS_FOR_MS: i64 = 60_000;

/// Has a GET of its own that can't take a token.
pub struct Internet {
    http: Http,
    gate: Arc<Gate>,
    bases: Arc<Bases>,
    last: Mutex<Option<Known>>,
}

#[derive(Clone, Copy)]
struct Known {
    works: bool,
    at_ms: i64,
}

impl Internet {
    pub fn new(http: Http, gate: Arc<Gate>, bases: Arc<Bases>) -> Self {
        Self { http, gate, bases, last: Mutex::new(None) }
    }

    /// `None`: nobody knows, because the budget didn't allow asking both pages.
    pub async fn works(&self) -> Option<bool> {
        // Whoever comes while somebody asks waits for the same result.
        let mut last = self.last.lock().await;
        let now_ms = self.gate.clock().now().mono_ms;
        if let Some(known) = last.filter(|known| now_ms.saturating_sub(known.at_ms) < COUNTS_FOR_MS) {
            return Some(known.works);
        }
        let works = self.ask().await?;
        *last = Some(Known { works, at_ms: self.gate.clock().now().mono_ms });
        Some(works)
    }

    async fn ask(&self) -> Option<bool> {
        let mut asked_all = true;
        for host in [Host::SupabaseStatus, Host::VercelStatus] {
            match self.answers(host).await {
                Some(true) => return Some(true),
                Some(false) => {}
                None => asked_all = false,
            }
        }
        asked_all.then_some(false)
    }

    /// `None`: could not be asked
    async fn answers(&self, host: Host) -> Option<bool> {
        let address = Address::status_page(&self.bases, host).ok()?;
        let place = Place { budget: BUDGET.to_owned(), owner: Owner::App };
        let pass = self.gate.try_pass(&place, Share::Demand).ok()?;
        let heard = match self.http.get(&address, None, TIME, |_| false).await {
            Ok(reply) => Some(reply.heard),
            Err(broken) => broken.heard,
        };
        if let Some(heard) = &heard {
            self.gate.heard(&place, pass, heard);
        }
        Some(heard.is_some())
    }
}
