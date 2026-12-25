//! Reading from the providers. Nothing here can send anything but GET.
//!
//! `ProviderClient` sends a token to the one host that belongs to it. `StatusPages` reads the two public status pages
//! and can't take a token. Both return results and store nothing.

mod address;
mod http;
mod internet;
mod meaning;
mod provider;
mod run;
mod status_pages;

#[cfg(test)]
mod fake;
#[cfg(test)]
mod only_get;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use crate::budget::Gate;

use address::Bases;
use http::Http;
use internet::Internet;
use run::{REPEATS, Runner};

pub use address::{Refusal, Span, Values};
pub use provider::{Caller, ProviderClient, Token};
pub use run::{Answer, Call, Chance, Failed, Failure, Online};
pub use status_pages::StatusPages;

#[derive(Debug, thiserror::Error)]
#[error("the HTTP client can't be built")]
pub struct NoClient;

/// The clients of the whole app. They share the limits and what is known about the internet.
pub struct Net {
    pub provider: ProviderClient,
    pub status_pages: StatusPages,
}

impl Net {
    /// `chance` gives numbers from 0 to 1. They spread the repeats, so that not everybody asks in the same moment.
    pub fn new(gate: Arc<Gate>, chance: Chance) -> Result<Self, NoClient> {
        Ok(Self::build(gate, chance, Bases::real()?, [Http::new()?, Http::new()?, Http::new()?]))
    }

    /// The only way to other hosts, and only tests have it.
    #[cfg(test)]
    fn for_tests(gate: Arc<Gate>, chance: Chance, bases: Bases) -> Self {
        Self::build(gate, chance, bases, [Http::for_tests(), Http::for_tests(), Http::for_tests()])
    }

    /// The clients get a connection pool each, so nothing of a request with a token is shared with one without.
    fn build(gate: Arc<Gate>, chance: Chance, bases: Bases, [with_token, public, control]: [Http; 3]) -> Self {
        let bases = Arc::new(bases);
        let internet = Arc::new(Internet::new(control, Arc::clone(&gate), Arc::clone(&bases)));
        let runner = |http, repeats| Runner::new(http, repeats, Arc::clone(&gate), Arc::clone(&internet), Arc::clone(&chance), Arc::clone(&bases));
        // The status pages have one place a minute for all their collectors, so a second repeat would only hold up the others.
        Self { provider: ProviderClient::new(runner(with_token, &REPEATS)), status_pages: StatusPages::new(runner(public, &REPEATS[..1])) }
    }
}
