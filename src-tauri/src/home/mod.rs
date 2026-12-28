//! What the home screen shows. Whoever makes the screen (the demo, or `judge` for a real service) hands it to the feed.
//!
//! The model of what is said is scripts/stage1/lib/home.ts and what it uses. `rules/model.rs` compares the two after every step.

mod feed;
mod flow;
mod glance;
mod headline;
mod judge;
mod monitor;
mod news;
// Only the small window asks so far, and it is there on Windows only.
#[cfg(windows)]
pub mod now;
mod roads;
mod say;
mod seen;
mod states;
mod steps;
#[cfg(test)]
mod tests;
mod timeline;
mod unread;
mod verdict;

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;

pub use feed::Feed;
#[cfg(test)]
pub use judge::ALL_OF_IT;
pub use judge::{JudgeError, Judgement, Moment, judge, look};

use crate::contracts::registry::ItemRegistry;
use crate::rules::{Input, Seen, World};
use crate::store::{States, Unread};
use roads::Roads;

/// One service at one moment, after its rules were run.
struct Home<'a> {
    input: &'a Input<'a>,
    world: &'a World<'a>,
    registry: &'static ItemRegistry,
    roads: Roads<'a>,
    states: &'a States,
    /// When the user's day began. "Today" means since then.
    day_start: i64,
    /// Not everything the first screen needs has answered yet.
    starting: bool,
    /// The same numbers are asked for by the headline, the places and the roads.
    seen_before: RefCell<BTreeMap<(String, i64), Seen>>,
    is_offline: OnceCell<bool>,
    unread: OnceCell<Vec<Unread>>,
}
