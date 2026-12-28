//! An opened place: its charts, states and lists, and what is watched there. The model is scripts/stage1/lib/card.ts, and for the items
//! that are watched the second half of monitor.ts. Which items show what stands in registry/items.json.

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::Home;
use super::judge::{JudgeError, Moment, registry};
use super::roads::Roads;
use super::say::{count, how_many, plain, with};
use super::seen::HOUR;
use super::states::is_open;
use super::steps::{at_its_worst, remember};
use super::trend::Asked;
use crate::contracts::common::{Capability, Label, Message, MessageParam, Nature, Reading, StatusReason, TargetId, Verdict};
use crate::contracts::ingest::{FlowNode, InventoryObject, NodeKind, ObjectLevel, Presence, Provider, Scalar};
use crate::contracts::registry::{ItemEntry, Vocabulary};
use crate::contracts::rules::{GroupKind, Rule, RuleSource, SourceId, TargetKind, TargetRef, ValueDef};
use crate::contracts::screen::{CardFact, CardGroup, CardList, CoverageRow, Evidence, Finding, TargetDetail, Trend};
use crate::rules::{Input, World, target_of, text_of, visible};
use crate::store::{CoverageNow, Entry, States, Steps, Store, StoreError, iso, name_of, parts_of};
use crate::texts;

const VOCABULARY: &str = include_str!("../../../docs/stage1/registry/vocabulary.json");
/// The plan only decides whether a rule runs. "There are no backups" is not the answer to "a free project may be paused".
const PLAN: &str = "supabase.plan";
/// Of the answers of several rules the first of these is said. "No problem" comes only if none is less sure.
const DOUBTFUL_FIRST: [Verdict; 5] = [Verdict::Unavailable, Verdict::Learning, Verdict::Insufficient, Verdict::Clear, Verdict::NotApplicable];
/// Whoever connects to the database directly is not in any log.
const DIRECT: [NodeKind; 3] = [NodeKind::VercelFunctions, NodeKind::SupabaseEdgeFunctions, NodeKind::SupabaseDatabase];

type Answered = (Verdict, Option<StatusReason>);

fn vocabulary() -> Result<&'static Vocabulary, StoreError> {
    static READ: OnceLock<Option<Vocabulary>> = OnceLock::new();
    let read = || serde_json::from_str(VOCABULARY).map_err(|error| log::error!("the register of names can't be read: {error}")).ok();
    READ.get_or_init(read).as_ref().ok_or_else(|| StoreError::Other("the register of names can't be read".to_owned()))
}

/// The opened places at one moment. `states` were worked out for this moment, `steps` are those remembered before it.
pub fn details(input: &Input<'_>, states: &States, steps: &Steps, moment: Moment, targets: &[&str]) -> Result<Vec<TargetDetail>, StoreError> {
    let home = Home {
        input,
        world: input.world,
        registry: registry()?,
        roads: Roads::of(&input.world.map.nodes)?,
        states,
        day_start: moment.day_start,
        starting: moment.starting,
        seen_before: RefCell::new(BTreeMap::new()),
        is_offline: OnceCell::new(),
        unread: OnceCell::new(),
    };
    let steps = remember(steps, states)?;
    let shown = visible(input, states)?;
    let findings = shown.iter().cloned().map(|finding| at_its_worst(finding, &steps)).collect::<Result<Vec<_>, _>>()?;
    let places = home.states_of(&findings)?;
    let mut all = Vec::new();
    for state in places.into_iter().filter(|state| targets.contains(&state.target.0.as_str())) {
        let target = state.target.0.clone();
        let Some((kind, label)) = home.kind_and_label(&target) else { continue };
        all.push(TargetDetail {
            label,
            trends: home.trends_at(&target, kind, &shown)?,
            facts: home.facts_at(&target, kind)?,
            lists: home.lists_at(&target, kind)?,
            findings: findings.iter().filter(|finding| state.finding_ids.contains(&finding.id)).cloned().collect(),
            coverage: home.coverage_at(&target, kind, &shown)?,
            console_url: None,
            notes: home.notes_at(&target)?,
            target: state.target.clone(),
            state,
        });
    }
    Ok(all)
}

/// One opened place of the service as the last picture shows it, which was judged by these rules. None if there is no such place.
/// It writes nothing.
pub fn open(store: &Store, service: &str, rules: &[&Rule], moment: Moment, target: &str) -> Result<Option<TargetDetail>, JudgeError> {
    if store.service()?.is_none_or(|one| one.id != service) {
        return Err(JudgeError::UnknownService);
    }
    let found = store.read(|view| {
        let before = view.remembered(service)?;
        let world = World::read(view, service, moment.now, view.running_since(moment.now)?)?;
        let input = Input { world: &world, rules, rules_off: &before.rules_off, answers: &before.answers, acks: &before.acks };
        details(&input, &before.states, &before.steps, moment, &[target])
    })?;
    Ok(found.into_iter().next())
}

/// The set of the list a rule is about.
pub fn set_of(rule: &Rule) -> Option<&str> {
    rule.values.values().find_map(|value| if let ValueDef::Objects { objects, .. } = value { Some(objects.as_str()) } else { None })
}

/// Words of the provider that we know are translated. The others are shown as they are.
fn word(value: &Scalar) -> Option<MessageParam> {
    let text = match value {
        Scalar::Number(_) => return None,
        Scalar::Text(_) | Scalar::Bool(_) => text_of(value),
    };
    Some(if texts::has(&format!("term.{text}")) { MessageParam::Term(text) } else { MessageParam::Text(text) })
}

fn title_of(set: &str, group: &str, number: usize) -> Message {
    let known = format!("advisor.{group}.title");
    let key = if texts::has(&known) {
        known
    } else if set.starts_with("advisor.") {
        "advisor.unknown.title".to_owned()
    } else {
        format!("set.{set}.group")
    };
    with(&key, [("count", how_many(number))])
}

const fn rank(level: ObjectLevel) -> u8 {
    match level {
        ObjectLevel::Info => 1,
        ObjectLevel::Warn => 2,
        ObjectLevel::Error => 3,
    }
}

/// One line for each kind of thing on the list, the most serious first.
fn groups_of(set: &str, objects: &[InventoryObject]) -> Vec<CardGroup> {
    let mut groups: BTreeMap<&str, Vec<&InventoryObject>> = BTreeMap::new();
    for object in objects {
        groups.entry(&object.group_key).or_default().push(object);
    }
    let line = |(key, mine): (&str, Vec<&InventoryObject>)| CardGroup {
        group_key: key.to_owned(),
        title: title_of(set, key, mine.len()),
        level: mine.iter().map(|one| one.level).max_by_key(|level| rank(*level)).unwrap_or(ObjectLevel::Info),
        subjects: mine.iter().map(|one| one.label.clone()).collect(),
    };
    let mut lines: Vec<CardGroup> = groups.into_iter().map(line).collect();
    lines.sort_by_key(|line| std::cmp::Reverse(rank(line.level)));
    lines
}

/// Is this the name of a value that such a place can have? The plan is not counted.
fn is_had_by<'n>(on: TargetKind, name: &str, mut all: impl Iterator<Item = (&'n String, &'n Vec<TargetKind>)>) -> bool {
    name != PLAN && all.any(|(one, kinds)| one == name && kinds.contains(&on))
}

/// Does the rule judge by a value of the place this item looks at? What it only takes note of, like the time of a deployment, is none.
fn uses_value_of(names: &Vocabulary, rule: &Rule, on: TargetKind) -> bool {
    rule.values.values().any(|value| match value {
        ValueDef::Metric { metric, .. } => is_had_by(on, metric, names.metrics.iter().map(|one| (&one.name, &one.on))),
        ValueDef::Fact { fact, .. } => is_had_by(on, fact, names.facts.iter().map(|one| (&one.name, &one.on))),
        ValueDef::Objects { objects, .. } => is_had_by(on, objects, names.object_sets.iter().map(|one| (&one.name, &one.on))),
        _ => false,
    })
}

/// Is the answer of this rule also the answer of this item?
fn judges(names: &Vocabulary, rule: &Rule, item: &ItemEntry) -> bool {
    let is_it = |source: &SourceId| *source == SourceId::Item(item.id);
    let is_source = match &rule.source {
        RuleSource::One(source) => is_it(source),
        RuleSource::PerKind(kinds) => kinds.values().any(is_it),
    };
    is_source || (rule.requires.contains(&item.id) && uses_value_of(names, rule, item.coverage_on))
}

/// The answer that stands for all. The rule that decides about a place comes before those that only add something.
fn worst(judged: &[(&Rule, Answered)]) -> Option<Answered> {
    let first = |verdict: Verdict| judged.iter().find(|(_, one)| one.0 == verdict);
    let decided = || judged.iter().find(|(rule, _)| rule.decides.is_some());
    let found = first(Verdict::Firing).or_else(|| first(Verdict::Unavailable)).or_else(decided);
    found.or_else(|| DOUBTFUL_FIRST.into_iter().find_map(first)).map(|(_, answered)| *answered)
}

impl Home<'_> {
    fn kind_and_label(&self, target: &str) -> Option<(TargetKind, Label)> {
        if let Some(node) = self.roads.node(target) {
            return Some((TargetKind::Node(node.kind), node.label.clone()));
        }
        let group = self.world.map.groups.iter().find(|group| group.id.0 == target)?;
        let kind = match group.provider {
            Provider::Vercel => GroupKind::Vercel,
            Provider::Supabase => GroupKind::Supabase,
        };
        Some((TargetKind::Group(kind), group.label.clone()))
    }

    fn names_for(&self, kind: TargetKind) -> impl Iterator<Item = &'static str> {
        self.registry.items.iter().filter(move |item| item.show_on.contains(&kind)).flat_map(|item| item.card.iter().map(String::as_str))
    }

    /// Where the value is: at the place itself if it can have one, or else at the nearest that can.
    fn source_of(&self, on: &[TargetKind], target: &str) -> Option<String> {
        let places: Vec<&str> = on.iter().flat_map(|kind| self.world.targets_of(*kind)).collect();
        if places.contains(&target) {
            return Some(target.to_owned());
        }
        self.world.nearest(target, places).first().map(|place| (*place).to_owned())
    }

    /// Is the item that gives this value being read now? If not, the value of before must not look like the one of now.
    fn is_read_now(&self, name: &str, source: &str) -> bool {
        let gives = |row: &&CoverageNow| self.registry.items.iter().any(|item| item.id == row.item_id && item.card.iter().any(|one| one == name));
        let rows: Vec<&CoverageNow> = self.world.coverage.iter().filter(|row| row.capability != Capability::NotApplicable).filter(gives).collect();
        let near = self.world.nearest(source, rows.iter().map(|row| row.target.0.as_str()).collect());
        let is_here = rows.iter().any(|row| row.target.0 == source);
        let mut mine = rows.iter().filter(|row| if is_here { row.target.0 == source } else { near.contains(&row.target.0.as_str()) }).peekable();
        mine.peek().is_none() || mine.any(|row| row.capability == Capability::On && row.reading == Some(Reading::Ok))
    }

    fn facts_at(&self, target: &str, kind: TargetKind) -> Result<Vec<CardFact>, StoreError> {
        let mut facts = Vec::new();
        for name in self.names_for(kind) {
            let Some(entry) = vocabulary()?.facts.iter().find(|one| one.name == name) else { continue };
            let source = self.source_of(&entry.on, target);
            let found = source.as_ref().map(|source| self.world.view.fact(self.world.service, name, source, self.world.now)).transpose()?.flatten();
            // Known to be nothing, like the last backup of a plan without backups. That must not look like "unknown", so it gets no line.
            if found.as_ref().is_some_and(|fact| fact.value.is_none()) {
                continue;
            }
            let is_read = source.is_some_and(|source| self.is_read_now(name, &source));
            facts.push(CardFact {
                fact: name.to_owned(),
                label: plain(&format!("fact.{name}")),
                value: found.as_ref().filter(|_| is_read).and_then(|fact| fact.value.as_ref()).and_then(word),
                at: found.map(|fact| iso(fact.seen_ms)).transpose()?,
            });
        }
        Ok(facts)
    }

    fn lists_at(&self, target: &str, kind: TargetKind) -> Result<Vec<CardList>, StoreError> {
        let mut lists = Vec::new();
        for name in self.names_for(kind) {
            let Some(entry) = vocabulary()?.object_sets.iter().find(|one| one.name == name) else { continue };
            let source = self.source_of(&entry.on, target);
            let found = source.as_ref().map(|source| self.world.view.objects(self.world.service, name, source, self.world.now)).transpose()?.flatten();
            let is_read = source.is_some_and(|source| self.is_read_now(name, &source));
            let at = found.as_ref().map(|list| iso(list.read_ms)).transpose()?;
            // An empty list that was only read in part doesn't say that there is nothing.
            let known = found.filter(|list| is_read && (list.is_complete || !list.objects.is_empty()));
            let objects = known.map(|list| list.objects.into_iter().map(|one| one.object).collect::<Vec<_>>());
            lists.push(CardList { set: name.to_owned(), label: plain(&format!("set.{name}")), groups: objects.map(|objects| groups_of(name, &objects)), at });
        }
        Ok(lists)
    }

    fn trends_at(&self, target: &str, kind: TargetKind, shown: &[Finding]) -> Result<Vec<Trend>, StoreError> {
        // The first problem that is going on here. Its numbers are the ones the answer and the road say.
        let is_it = |finding: &&Finding| is_loud(finding) && target_of(finding) == target;
        let problem = shown.iter().find(is_it);
        let mut names: Vec<&str> = Vec::new();
        for name in self.names_for(kind) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let mut trends = Vec::new();
        for name in names {
            let Some(entry) = vocabulary()?.metrics.iter().find(|one| one.name == name) else { continue };
            let Some(source) = self.source_of(&entry.on, target) else { continue };
            let is_told =
                |one: &&Evidence| one.metric.as_deref() == Some(name) && one.target.as_ref().is_some_and(|place| place.0 == source) && one.window_sec.is_some();
            let told = problem.and_then(|finding| finding.evidence.iter().find(is_told));
            trends.extend(self.trend_of(&Asked { entry, source: &source, is_read: self.is_read_now(name, &source), told })?);
        }
        Ok(trends)
    }

    /// Why the app can't tell whether the place exists.
    fn why_unknown(&self, node: &FlowNode) -> Result<Message, StoreError> {
        let reason = self.why_unknown_place(&node.id.0, TargetKind::Node(node.kind));
        Ok(match (node.kind, reason) {
            (NodeKind::VercelFunctions, reason) if reason != StatusReason::NotCheckedYet => plain("note.functions_unknown"),
            (NodeKind::SupabaseEdgeFunctions, StatusReason::MissingPermission) => plain("note.edge_functions_unknown"),
            _ => plain(&format!("reason.{}", name_of(&reason)?)),
        })
    }

    /// What the map leaves out: connections nobody can see, why a place is unknown, and how often realtime was opened.
    fn notes_at(&self, target: &str) -> Result<Vec<Message>, StoreError> {
        let Some(node) = self.roads.node(target) else { return Ok(Vec::new()) };
        if node.presence == Presence::Unknown {
            return Ok(vec![self.why_unknown(node)?]);
        }
        let mut notes = Vec::new();
        if node.kind == NodeKind::SupabaseRealtime && self.is_read_now("http.requests", target) {
            let seen = self.seen(target, HOUR)?;
            // A connection that was turned away was not opened.
            let opened = seen.requests - seen.server_errors - seen.client_errors;
            if opened > 0.0 {
                notes.push(with("note.realtime_openings", [("count", count(opened))]));
            }
        }
        if DIRECT.contains(&node.kind) {
            notes.push(plain("note.direct_database"));
        }
        Ok(notes)
    }
}

/// Open, confirmed and happening now
fn is_loud(finding: &Finding) -> bool {
    is_open(finding) && finding.unconfirmed_since.is_none() && finding.nature == Nature::Incident
}

/// The items that are watched at a place, each with one answer.
impl Home<'_> {
    /// Of a list that is judged group by group nothing is noted while it is empty. If all of it was read, that means "no problem".
    fn verdict_of_empty_list(&self, rule: &Rule, place: &str) -> Result<Option<Answered>, StoreError> {
        let Some(set) = set_of(rule).filter(|_| rule.group_by.is_some()) else { return Ok(None) };
        let groups = self.world.map.groups.iter().map(|group| group.id.0.as_str());
        for target in groups.chain(self.world.map.nodes.iter().map(|node| node.id.0.as_str())).filter(|target| self.world.is_related(target, place)) {
            if self.world.view.objects(self.world.service, set, target, self.world.now)?.is_some_and(|list| list.is_complete) {
                return Ok(Some((Verdict::Clear, None)));
            }
        }
        Ok(Some((Verdict::Unavailable, Some(StatusReason::NotCheckedYet))))
    }

    /// Is what a rule found at `place` also said of `target`? They are the same or belong together, or the rule points at it too.
    fn speaks_of(&self, rule: &Rule, place: &str, target: &str) -> bool {
        self.world.is_related(place, target)
            || rule.highlight.iter().any(|on| match on {
                TargetRef::Itself(_) => false,
                TargetRef::Kind { kind } => {
                    let places = self.world.targets_of(*kind);
                    places.contains(&target) && self.world.nearest(place, places).contains(&target)
                }
            })
    }

    fn judged_on<'r>(&self, rules: &[&'r Rule], place: &str) -> Result<Vec<(&'r Rule, Answered)>, StoreError> {
        let mut all = Vec::new();
        for rule in rules {
            let ran = self.states.iter().filter(|(id, _)| parts_of(id).is_some_and(|(name, at, _)| name == rule.id && self.speaks_of(rule, at, place)));
            // While a problem is ending its rule finds nothing any more. As long as it is open the item must not say "no problem" beside it.
            let is_ending = |entry: &Entry| entry.verdict == Verdict::Clear && entry.finding.as_ref().is_some_and(is_open);
            let told = |entry: &Entry| if is_ending(entry) { (Verdict::Firing, None) } else { (entry.verdict, entry.reason) };
            let mut found: Vec<Answered> = ran.map(|(_, entry)| told(entry)).collect();
            if found.is_empty() {
                found.extend(self.verdict_of_empty_list(rule, place)?);
            }
            all.extend(found.into_iter().map(|answered| (*rule, answered)));
        }
        Ok(all)
    }

    fn verdict_at(&self, item: &ItemEntry, row: &CoverageNow, target: &str) -> Result<Answered, StoreError> {
        let why = Some(row.reason.unwrap_or(StatusReason::NotCheckedYet));
        if row.capability == Capability::NotApplicable {
            return Ok((Verdict::NotApplicable, why));
        }
        if row.capability != Capability::On || row.reading != Some(Reading::Ok) {
            return Ok((Verdict::Unavailable, why));
        }
        let names = vocabulary()?;
        let mine: Vec<&Rule> = self.input.rules.iter().copied().filter(|rule| judges(names, rule, item)).collect();
        if mine.is_empty() {
            return Ok((Verdict::NotApplicable, Some(StatusReason::NoRule)));
        }
        let near = self.judged_on(&mine, target)?;
        let judged = if near.is_empty() { self.judged_on(&mine, &row.target.0)? } else { near };
        Ok(worst(&judged).unwrap_or((Verdict::Unavailable, Some(StatusReason::NotCheckedYet))))
    }

    fn row_for(&self, item: &ItemEntry, target: &str) -> Result<Option<CoverageRow>, StoreError> {
        let Some(row) = self.world.rows_near(item.id, target).into_iter().next() else { return Ok(None) };
        let (verdict, verdict_reason) = self.verdict_at(item, row, target)?;
        Ok(Some(CoverageRow {
            item_id: item.id,
            target: TargetId(row.target.0.clone()),
            capability: row.capability,
            reading: row.reading,
            reason: row.reason,
            missing_permissions: row.missing_permissions.clone(),
            last_success_at: row.success_ms.map(iso).transpose()?,
            verdict,
            verdict_reason,
        }))
    }

    /// The item that saw the problem that colours this place, where none of its own items can see it.
    fn row_behind(&self, target: &str, shown: &[Finding]) -> Result<Option<CoverageRow>, StoreError> {
        let names = vocabulary()?;
        let touches = |finding: &&Finding| finding.targets.iter().any(|place| place.0 == target || self.world.group_of(&place.0) == Some(target));
        let mut found: Vec<CoverageRow> = Vec::new();
        for finding in shown.iter().filter(|finding| is_loud(finding)).filter(touches) {
            let place = target_of(finding);
            let rule = self.input.rules.iter().find(|rule| rule.id == finding.rule_id);
            // A check that names no item speaks through the main item of its place.
            let kind = self.roads.node(place).map(|node| TargetKind::Node(node.kind));
            let judging = self.registry.items.iter().filter(|item| rule.is_some_and(|rule| judges(names, rule, item)));
            for item in judging.chain(self.registry.items.iter().filter(|item| kind.is_some_and(|kind| item.main_for.contains(&kind)))) {
                found.extend(self.row_for(item, place)?.filter(|row| row.verdict == Verdict::Firing));
            }
        }
        let near = found.iter().position(|row| self.world.is_related(&row.target.0, target)).unwrap_or(0);
        Ok(found.into_iter().nth(near))
    }

    /// If something is wrong here at least one line says so.
    fn coverage_at(&self, target: &str, kind: TargetKind, shown: &[Finding]) -> Result<Vec<CoverageRow>, StoreError> {
        let mut own = Vec::new();
        for item in self.registry.items.iter().filter(|item| item.show_on.contains(&kind)) {
            own.extend(self.row_for(item, target)?);
        }
        if !own.iter().any(|row| row.verdict == Verdict::Firing) {
            own.extend(self.row_behind(target, shown)?);
        }
        Ok(own)
    }
}
