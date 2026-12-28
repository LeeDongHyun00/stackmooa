//! Judges what was stored: runs the rules of docs/stage1/rules once a minute and opens, changes and closes findings.
//!
//! The model is scripts/stage1/lib/engine.ts with conditions.ts and seen.ts. `model.rs` compares the two after every single step.

mod about;
mod acks;
mod conditions;
mod engine;
mod finding;
#[cfg(test)]
mod measure;
#[cfg(test)]
mod model;
mod seen;
mod values;
mod visible;
mod world;

use std::sync::OnceLock;

pub use acks::keep;
pub use conditions::{Value, evaluate};
pub use engine::{Input, fold, is_off, tick};
pub use seen::{Seen, Trouble, looks_bad, share};
pub use values::{Context, query, seconds};
pub use visible::{target_of, visible};
pub use world::World;

use crate::contracts::rules::{Rule, RuleFile};
use crate::store::StoreError;

const FILES: [&str; 7] = [
    include_str!("../../../docs/stage1/rules/traffic.json"),
    include_str!("../../../docs/stage1/rules/external.json"),
    include_str!("../../../docs/stage1/rules/vercel.json"),
    include_str!("../../../docs/stage1/rules/supabase.json"),
    include_str!("../../../docs/stage1/rules/database.json"),
    include_str!("../../../docs/stage1/rules/checks.json"),
    include_str!("../../../docs/stage1/rules/system.json"),
];

/// Failures, reachability, deployments, keys, the state of the project, and a database that refuses. The others follow in stage 5 (docs/gap-plan.md):
/// until then the app has to say that it does not look at them.
const IN_USE: [&str; 16] = [
    "a-10.errors-up",
    "a-10.failing-now",
    "in-1.site-down",
    "in-1.health-failing",
    "in-1.site-flapping",
    "in-1.health-flapping",
    "op-1.deploy-failed",
    "a-6.reconnect",
    "a-6.no-data",
    "a-6.permission-lost",
    "a-6.token-expiring",
    "sb-1.project-stopped",
    "sb-1.project-unhealthy",
    "sb-1.service-down",
    "db-5.connections-refused",
    "db-6.read-only",
];

/// Every rule there is.
pub fn all() -> Result<&'static [Rule], StoreError> {
    static ALL: OnceLock<Option<Vec<Rule>>> = OnceLock::new();
    let read = || FILES.iter().map(|text| serde_json::from_str::<RuleFile>(text).ok().map(|file| file.rules)).collect::<Option<Vec<_>>>();
    let found = ALL.get_or_init(|| Some(read()?.into_iter().flatten().collect()));
    found.as_deref().ok_or_else(|| StoreError::Other("the rules can't be read".to_owned()))
}

/// Does the app judge by this rule already?
pub fn is_in_use(rule: &Rule) -> bool {
    IN_USE.contains(&rule.id.as_str())
}

/// The rules the app judges by.
pub fn in_use() -> Result<Vec<&'static Rule>, StoreError> {
    Ok(all()?.iter().filter(|rule| is_in_use(rule)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::registry::ItemRegistry;

    #[test]
    fn every_rule_in_use_is_a_rule_there_is() {
        let known: Vec<&str> = in_use().unwrap().iter().map(|rule| rule.id.as_str()).collect();
        for id in IN_USE {
            assert_eq!(known.iter().filter(|one| **one == id).count(), 1, "{id}");
        }
    }

    /// A rule that is switched on leaves its line, and a new one that is off needs one.
    #[test]
    fn what_a_rule_that_is_off_would_see_is_told_as_not_seen() {
        let items: ItemRegistry = serde_json::from_str(include_str!("../../../docs/stage1/registry/items.json")).unwrap();
        let mut listed: Vec<&str> = items.blind_spots.iter().flat_map(|spot| &spot.rules).map(String::as_str).collect();
        let mut off: Vec<&str> = all().unwrap().iter().filter(|rule| !is_in_use(rule)).map(|rule| rule.id.as_str()).collect();
        off.sort_unstable();
        listed.sort_unstable();
        assert_eq!(listed, off);
    }
}
