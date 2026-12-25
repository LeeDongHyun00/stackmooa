//! What has to survive a restart. The caller keeps it. All times are wall-clock times.

use serde::{Deserialize, Serialize};

use super::limits::{Place, Share};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub buckets: Vec<BucketSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BucketSnapshot {
    pub place: Place,
    /// The requests of the last 60 seconds
    pub sent: Vec<SavedRequest>,
    pub rest_until_ms: Option<i64>,
    pub slowdown: Option<SavedSlowdown>,
    pub hourly: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRequest {
    pub at_ms: i64,
    pub share: Share,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSlowdown {
    /// How often the interval was doubled, at the time of the last 429
    pub steps: u8,
    pub last_refusal_ms: i64,
}
