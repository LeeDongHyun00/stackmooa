//! What a problem about lost reads is about, and what became of it. That it is read again is said only with proof.

use std::collections::BTreeMap;

use super::conditions::Value;
use super::values::seconds;
use super::world::World;
use crate::contracts::common::{Capability, Reading, StatusReason};
use crate::contracts::rules::{CoverageRead, Rule, ValueDef};
use crate::store::{CoverageNow, Lost};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    Read,
    Unread,
    /// The rule has nothing more to say of it, though it was not read: the connection was taken away, nothing reads it any more, or another rule tells it.
    Left,
    /// There is nothing to read any more.
    Gone,
}

/// The reasons of all values of the rule together, and those that another rule tells.
fn reasons_of(rule: &Rule) -> (Vec<StatusReason>, Vec<StatusReason>) {
    let lists = rule.values.values().filter_map(|value| match value {
        ValueDef::Coverage { coverage, elsewhere, .. } => Some((coverage.clone(), elsewhere.clone().unwrap_or_default())),
        _ => None,
    });
    let (mine, elsewhere): (Vec<_>, Vec<_>) = lists.unzip();
    (mine.concat(), elsewhere.concat())
}

/// Being read again needs proof: a try after the last failed one that got through. Whatever is no such proof leaves it unread.
fn fate_of(row: Option<&CoverageNow>, lost: &Lost, elsewhere: &[StatusReason]) -> Fate {
    let Some(row) = row.filter(|row| row.capability != Capability::NotApplicable) else { return Fate::Gone };
    let is_left = |reason: StatusReason| reason == StatusReason::NotConnected || elsewhere.contains(&reason);
    if row.capability == Capability::Unsupported || row.reason.is_some_and(is_left) {
        return Fate::Left;
    }
    let is_ok = row.capability == Capability::On && row.reading == Some(Reading::Ok);
    match row.attempt_ms {
        Some(tried) if is_ok && lost.failed_at.is_none_or(|failed| tried > failed) => Fate::Read,
        _ => Fate::Unread,
    }
}

/// A permission that is missing from the start is something to set up. One that was there and is gone is a loss, though both are written the same way.
fn was_lost(row: &CoverageNow) -> bool {
    match row.capability {
        Capability::On => row.reading == Some(Reading::Unavailable),
        Capability::NeedsSetup => row.reason == Some(StatusReason::MissingPermission) && row.success_ms.is_some(),
        _ => false,
    }
}

fn row_of<'w>(world: &'w World<'_>, lost: &Lost) -> Option<&'w CoverageNow> {
    world.coverage.iter().find(|row| row.item_id == lost.item_id && row.target == lost.target)
}

/// What the rule can't read now, and what its open problem was about `before`. It is about those items until it ends, whatever they say meanwhile.
pub fn about_of(world: &World<'_>, rule: &Rule, target: &str, before: &[Lost]) -> Vec<Lost> {
    let (mine, elsewhere) = reasons_of(rule);
    if mine.is_empty() {
        return Vec::new();
    }
    let is_mine = |place: &str| world.is_related(place, target);
    let is_lost = |row: &&CoverageNow| was_lost(row) && row.reason.is_some_and(|reason| mine.contains(&reason)) && is_mine(&row.target.0);
    let now = world.coverage.iter().filter(is_lost);
    let now = now.map(|row| Lost { item_id: row.item_id, target: row.target.clone(), since: row.since_ms, failed_at: row.attempt_ms });
    let known = |lost: Lost| ((lost.item_id, lost.target.0.clone()), lost);
    let all: BTreeMap<_, _> = now.chain(before.iter().cloned()).map(known).collect();
    let tried_again = |lost: Lost| {
        let row = row_of(world, &lost).filter(|row| is_mine(&row.target.0));
        let failed = row.filter(|row| fate_of(Some(row), &lost, &elsewhere) == Fate::Unread).and_then(|row| row.attempt_ms);
        Lost { failed_at: failed.or(lost.failed_at), ..lost }
    };
    all.into_values().map(tried_again).collect()
}

/// A value a rule reads of the items its problem is about.
pub fn value_of(world: &World<'_>, rule: &Rule, about: &[Lost], read: CoverageRead) -> Value {
    let (_, elsewhere) = reasons_of(rule);
    let all: Vec<(&Lost, Fate)> = about.iter().map(|lost| (lost, fate_of(row_of(world, lost), lost, &elsewhere))).collect();
    let having = |fate: Fate| all.iter().filter(move |(_, its)| *its == fate).map(|(lost, _)| *lost);
    let since = |at: i64| seconds(world.now - at.max(world.running_since.unwrap_or(i64::MIN)));
    #[expect(clippy::cast_precision_loss, reason = "far less than 2^53 items")]
    match read {
        CoverageRead::Count => Value::from(having(Fate::Unread).count() as f64),
        CoverageRead::AgeSec => having(Fate::Unread).filter_map(|lost| lost.since).map(since).reduce(f64::max).into(),
        CoverageRead::ReadAgain if having(Fate::Left).next().is_some() => Value::from(0.0),
        CoverageRead::ReadAgain => Value::from(having(Fate::Read).count() as f64),
    }
}
