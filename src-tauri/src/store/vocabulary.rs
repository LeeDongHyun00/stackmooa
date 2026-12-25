//! What a metric is, from the register that the rules and the model use too.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use super::StoreError;
use crate::contracts::registry::{MetricEntry, MetricKind, Vocabulary};

const REGISTER: &str = include_str!("../../../docs/stage1/registry/vocabulary.json");

pub struct Kind {
    pub is_count: bool,
    /// The labels it can have.
    pub dims: Vec<String>,
    /// A value with one of these labels doesn't stand for the whole, for example a second domain.
    pub splits: Vec<String>,
}

struct Names {
    metrics: HashMap<String, Kind>,
    facts: HashSet<String>,
}

fn names() -> Result<&'static Names, StoreError> {
    static NAMES: OnceLock<Option<Names>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let register: Vocabulary = serde_json::from_str(REGISTER).ok()?;
        Some(Names { metrics: register.metrics.into_iter().map(entry).collect(), facts: register.facts.into_iter().map(|fact| fact.name).collect() })
    });
    names.as_ref().ok_or_else(|| StoreError::Other("the register of names can't be read".to_owned()))
}

/// None if the name is not registered.
pub fn kind_of(metric: &str) -> Result<Option<&'static Kind>, StoreError> {
    Ok(names()?.metrics.get(metric))
}

pub fn is_fact(name: &str) -> Result<bool, StoreError> {
    Ok(names()?.facts.contains(name))
}

fn entry(metric: MetricEntry) -> (String, Kind) {
    (metric.name, Kind { is_count: metric.kind == MetricKind::Count, dims: metric.dims, splits: metric.splits.unwrap_or_default() })
}
