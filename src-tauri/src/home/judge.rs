//! One judgement of a service: runs the rules on what was stored, and makes the home screen out of it.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use super::Home;
use super::flow::Decided;
use super::roads::Roads;
use super::steps::{at_its_worst, key_of, remember};
use super::timeline::timeline_of;
use crate::contracts::ingest::SourceKind;
use crate::contracts::registry::ItemRegistry;
use crate::contracts::screen::HomeSnapshot;
use crate::rules::{Input, World, in_use, keep, tick, visible};
use crate::store::{GivenUp, Judged, NotUnderstood, Remembered, States, Store, StoreError, iso};

const ITEMS: &str = include_str!("../../../docs/stage1/registry/items.json");
/// The home screen carries this much of the timeline. The rest is asked for when somebody scrolls.
const TIMELINE: i64 = 7 * super::seen::DAY;
/// As far back as there is anything.
#[cfg(test)]
pub const ALL_OF_IT: i64 = i64::MAX;

/// When it is judged, and what only the app knows about that moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// By the clock of the providers, in UTC milliseconds.
    pub now: i64,
    /// When the user's day began.
    pub day_start: i64,
    /// Not everything the first screen needs has answered yet.
    pub starting: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum JudgeError {
    #[error("there is no such service")]
    UnknownService,
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Judgement {
    pub home: HomeSnapshot,
    /// What the store had to throw away because the disk stayed full. Said once.
    pub given_up: Vec<GivenUp>,
    /// What was remembered or answered and can't be read any more. It was left out, and everything else was judged. Has to be told as long as it is not empty.
    pub not_understood: NotUnderstood,
}

pub(super) fn registry() -> Result<&'static ItemRegistry, StoreError> {
    static READ: OnceLock<Option<ItemRegistry>> = OnceLock::new();
    let read = || serde_json::from_str(ITEMS).map_err(|error| log::error!("the list of items can't be read: {error}")).ok();
    READ.get_or_init(read).as_ref().ok_or_else(|| StoreError::Other("the list of items can't be read".to_owned()))
}

/// Makes the screen for states that were just worked out. Also returns what has to be remembered of it. `back`: how far the timeline goes.
pub fn look(input: &Input<'_>, states: &States, before: &Remembered, moment: Moment, back: i64) -> Result<(HomeSnapshot, Judged), StoreError> {
    let (world, now) = (input.world, moment.now);
    let home = Home {
        input,
        world,
        registry: registry()?,
        roads: Roads::of(&world.map.nodes)?,
        states,
        day_start: moment.day_start,
        starting: moment.starting,
        seen_before: RefCell::new(BTreeMap::new()),
        is_offline: OnceCell::new(),
        unread: OnceCell::new(),
    };
    let steps = remember(&before.steps, states)?;
    let unread = home.remember_unread(&before.unread)?;
    let findings = visible(input, states)?.into_iter().map(|finding| at_its_worst(finding, &steps)).collect::<Result<Vec<_>, _>>()?;
    let shown = findings.iter().map(key_of).collect::<Result<BTreeSet<_>, _>>()?;
    let from = now.saturating_sub(back);
    let (past, not_understood) = world.view.past_findings(world.service, from, |key| steps.contains_key(key))?;
    let places = home.states_of(&findings)?;
    let decided = Decided { states: &places, findings: &findings };
    let events = world.view.events_between(world.service, i64::MIN, now)?;
    let entries = home.unread_entries(&events, &unread)?;
    let headline = home.headline_of(&findings, &places)?;
    let snapshot = HomeSnapshot {
        schema_version: Default::default(),
        mode: SourceKind::Live,
        as_of: iso(now)?,
        groups: world.map.groups.clone(),
        nodes: world.map.nodes.clone(),
        edges: world.map.edges.clone(),
        flows: world.map.edges.iter().map(|edge| home.flow_of(edge, decided)).collect::<Result<_, _>>()?,
        glance: home.glance_of(decided, &headline)?,
        headline,
        timeline: timeline_of(events, entries, &findings, &steps, &past, from)?,
        monitor: home.monitor_of()?,
        states: places,
        findings,
    };
    let acks = keep(&before.acks, states, now, &world.map)?;
    Ok((snapshot, Judged { states: states.clone(), acks, steps, shown, unread, not_understood }))
}

/// To be called once a minute, and after something new was stored. If it fails, nothing is known of now: the picture before it must not stay on the screen
/// as if it were still true.
pub fn judge(store: &Store, service: &str, moment: Moment) -> Result<Judgement, JudgeError> {
    if store.service()?.is_none_or(|one| one.id != service) {
        return Err(JudgeError::UnknownService);
    }
    let rules = in_use()?;
    let ((home, not_understood), given_up) = store.judge(service, moment.now, |view, before| {
        let world = World::read(view, service, moment.now, view.running_since(moment.now)?)?;
        let input = Input { world: &world, rules: &rules, rules_off: &before.rules_off, answers: &before.answers, acks: &before.acks };
        let states = tick(&input, &before.states)?;
        let (home, judged) = look(&input, &states, before, moment, TIMELINE)?;
        let not_understood = before.not_understood.union(&judged.not_understood).cloned().collect();
        Ok((judged, (home, not_understood)))
    })?;
    Ok(Judgement { home, given_up, not_understood })
}
