//! The user's site, seen from outside: does it open, how fast, is its certificate good, does its name lead to Vercel, and does it
//! hand out files nobody should see. It is asked like any visitor asks it, without a key.
//!
//! `wire` sends one GET, `prober` carries the looks out, `site` and `files` say what an answer means, `told` puts it into the
//! messages of the contract, and `round` knows what is due and stores what came. Nothing here judges how the service is doing.

mod certificate;
mod control;
mod domains;
mod files;
mod prober;
mod public;
mod round;
mod site;
mod tally;
#[cfg(test)]
mod tests;
mod told;
mod wire;

pub use round::Sites;

/// The budget of everything that is asked from the user's own site
const SITE: &str = "own_site";

#[derive(Debug, thiserror::Error)]
#[error("nothing can be asked: the certificates of the system can't be used")]
pub struct NoProbe;
