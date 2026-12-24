//! What a metric is, from the register that the rules and the model use too.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::StoreError;
use crate::contracts::registry::{MetricEntry, MetricKind, Vocabulary};

const REGISTER: &str = include_str!("../../../docs/stage1/registry/vocabulary.json");

pub struct Kind {
    pub is_count: bool,
    /// A value with one of these labels doesn't stand for the whole, for example a second domain.
    pub splits: Vec<String>,
}

/// None if the name is not registered.
pub fn kind_of(metric: &str) -> Result<Option<&'static Kind>, StoreError> {
    static KINDS: OnceLock<Option<HashMap<String, Kind>>> = OnceLock::new();
    let kinds = KINDS.get_or_init(|| {
        let register: Vocabulary = serde_json::from_str(REGISTER).ok()?;
        Some(register.metrics.into_iter().map(entry).collect())
    });
    kinds.as_ref().map(|kinds| kinds.get(metric)).ok_or_else(|| StoreError::Other("the register of metrics can't be read".to_owned()))
}

fn entry(metric: MetricEntry) -> (String, Kind) {
    (metric.name, Kind { is_count: metric.kind == MetricKind::Count, splits: metric.splits.unwrap_or_default() })
}
