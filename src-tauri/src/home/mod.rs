//! What the home screen shows. Whoever makes the screen (the demo now, the rule engine from stage 4) hands it to the feed.

mod feed;
// Only the small window asks so far, and it is there on Windows only.
#[cfg(windows)]
pub mod now;

pub use feed::Feed;
