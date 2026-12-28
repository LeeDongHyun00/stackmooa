//! "The site is down" and "this PC has no internet" look alike from here. Two public status pages, asked in exactly the way the
//! site is asked, tell them apart (A-11).
//!
//! `net::Internet` answers the same question for the providers, but it goes through the proxy of the system. A site is asked
//! directly, so a PC that only gets out through a proxy would have "internet" there and see every site down here.

use std::time::Duration;

use super::wire::{Stop, Target, Wire};
use crate::budget::{Gate, Moment, Owner, Place, STATUS_PAGES, Share};

const LIMIT: Duration = Duration::from_secs(5);
const PATH: &str = "/api/v2/status.json";
/// One place of the budget is kept for a look like this one. The other may be free or not.
const PAGES: [(&str, Share); 2] = [("status.supabase.com", Share::Look), ("www.vercel-status.com", Share::Detail)];

#[derive(Default)]
pub struct Control {
    /// When it was asked last, and what came of it. Whoever comes while somebody asks waits for the same result.
    last: tokio::sync::Mutex<Option<(i64, Option<bool>)>>,
}

impl Control {
    /// `since`: what was found out before is too old, however young it is. The connection may have gone in between.
    pub async fn works(&self, wire: &Wire, gate: &Gate, since: Moment, now_ms: i64) -> Option<bool> {
        let mut last = self.last.lock().await;
        if let Some((at_ms, works)) = *last
            && at_ms >= since.mono_ms
        {
            return works;
        }
        let at_ms = gate.clock().now().mono_ms;
        let works = ask(wire, gate, now_ms).await;
        *last = Some((at_ms, works));
        works
    }
}

/// Any answer over a safe connection is enough. No internet is only said if both pages were asked and neither answered.
async fn ask(wire: &Wire, gate: &Gate, now_ms: i64) -> Option<bool> {
    let place = Place { budget: STATUS_PAGES.to_owned(), owner: Owner::App };
    let mut silent = 0;
    for (host, share) in PAGES {
        let Ok(pass) = gate.try_pass(&place, share) else { continue };
        match wire.get(&Target { host, path: PATH }, 0, LIMIT, now_ms).await.end {
            Ok(reply) => {
                gate.heard(&place, pass, &reply.heard());
                return Some(true);
            }
            // Something answered, a filter or a page to sign in to a network. That says nothing about the internet behind it.
            Err(Stop::Fenced | Stop::Tls | Stop::Garbled) => {}
            Err(_) => silent += 1,
        }
    }
    (silent == PAGES.len()).then_some(false)
}
