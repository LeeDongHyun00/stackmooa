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
pub(crate) mod fake;
#[cfg(test)]
mod only_get;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use crate::budget::Gate;

use address::Bases;
use http::Http;
use internet::Internet;
use run::Runner;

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

    /// Both providers at one address, and the status pages at another
    #[cfg(test)]
    pub fn on_this_pc(gate: Arc<Gate>, provider: &str, pages: &str) -> Self {
        Self::for_tests(gate, Arc::new(|| 0.5), Bases::for_tests([provider, provider, pages, pages]))
    }

    /// The clients get a connection pool each, so nothing of a request with a token is shared with one without.
    fn build(gate: Arc<Gate>, chance: Chance, bases: Bases, [with_token, public, control]: [Http; 3]) -> Self {
        let bases = Arc::new(bases);
        let internet = Arc::new(Internet::new(control, Arc::clone(&gate), Arc::clone(&bases)));
        let runner = |http| Runner::new(http, Arc::clone(&gate), Arc::clone(&internet), Arc::clone(&chance), Arc::clone(&bases));
        Self { provider: ProviderClient::new(runner(with_token)), status_pages: StatusPages::new(runner(public)) }
    }
}
