//! Request limits. The app never asks more often than `docs/stage1/registry/budgets.json` allows.
//!
//! `Limits` holds the rules and knows nothing about waiting or clocks. `Gate` lets requests stand in line for them.

mod clock;
mod gate;
mod limits;
mod rest;
mod snapshot;
mod table;

#[cfg(test)]
mod simulation;
#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;

pub use clock::{Clock, Moment, SystemClock};
pub use gate::{Gate, Heard, Keep, NoPass, Pass};
pub use limits::{Answer, Limits, Owner, Pace, Place, Share, Ticket, UnknownBudget};
pub use snapshot::{BucketSnapshot, SavedRequest, SavedSlowdown, Snapshot};
pub use table::{STATUS_PAGES, Table, TableError};
