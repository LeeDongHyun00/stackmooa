//! The caps from `budgets.json`, built into the app

use std::collections::BTreeMap;

use crate::contracts::registry::{Budgets, ResetHeader};

use super::limits::Share;

/// The budget of the public status pages. One place of it is kept for the look whether the internet is there. Without that the
/// collectors of these pages use it up, and a lost connection looks like a failure of the provider.
pub const STATUS_PAGES: &str = "status_pages";

const BUILT_IN: &str = include_str!("../../../docs/stage1/registry/budgets.json");

#[derive(Debug, thiserror::Error)]
pub enum TableError {
    #[error("the budget file can't be read")]
    Unreadable(#[from] serde_json::Error),
    #[error("budget {0} appears twice")]
    Twice(String),
    #[error("budget {0} has a cap of zero or above the provider's limit")]
    BadCap(String),
    #[error("the shares of budget {0} are not the four known ones, or add up to more than its cap")]
    BadShares(String),
}

#[derive(Debug, Clone)]
pub(super) struct Rule {
    pub cap: usize,
    /// Places of the cap that only `Share::Look` may take, always fewer than the cap
    pub kept: usize,
    pub reset: ResetHeader,
    pub shares: Option<BTreeMap<Share, usize>>,
}

#[derive(Debug, Clone)]
pub struct Table(BTreeMap<String, Rule>);

impl Table {
    pub fn built_in() -> Result<Self, TableError> {
        Self::parse(BUILT_IN)
    }

    pub fn parse(text: &str) -> Result<Self, TableError> {
        let file: Budgets = serde_json::from_str(text)?;
        let mut rules = BTreeMap::new();
        for budget in file.budgets {
            let name = budget.name;
            if budget.cap_per_min == 0 || budget.limit_per_min.is_some_and(|limit| budget.cap_per_min > limit) {
                return Err(TableError::BadCap(name));
            }
            let cap = budget.cap_per_min as usize;
            let shares = match budget.shares {
                Some(shares) => Some(read_shares(&shares, cap).ok_or_else(|| TableError::BadShares(name.clone()))?),
                None => None,
            };
            let kept = usize::from(name == STATUS_PAGES && cap > 1);
            if rules.insert(name.clone(), Rule { cap, kept, reset: budget.reset_header, shares }).is_some() {
                return Err(TableError::Twice(name));
            }
        }
        Ok(Self(rules))
    }

    pub(super) fn rule(&self, budget: &str) -> Option<&Rule> {
        self.0.get(budget)
    }
}

fn read_shares(shares: &BTreeMap<String, u32>, cap: usize) -> Option<BTreeMap<Share, usize>> {
    let known = Share::ALL.iter().map(|share| Some((*share, *shares.get(share.name())? as usize))).collect::<Option<BTreeMap<_, _>>>()?;
    (shares.len() == known.len() && known.values().sum::<usize>() <= cap).then_some(known)
}
