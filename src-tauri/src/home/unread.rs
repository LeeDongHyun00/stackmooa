//! Time nobody was watching. A sum over an hour that was only partly read must not speak for the whole hour, and the timeline
//! must show when a place could not be read. The model is scripts/stage1/lib/unread.ts.

use super::Home;
use super::say::{how_many, lasting, node, plain, with};
use super::seen::{DAY, HOUR, MINUTE};
use crate::contracts::common::{Message, MessageParam, NodeId, Severity, TargetId};
use crate::contracts::ingest::{EventKind, FlowNode, MonitorEvent, NodeKind, Presence};
use crate::contracts::rules::TargetKind;
use crate::contracts::screen::{TimelineEntry, TimelineKind};
use crate::rules::query;
use crate::store::{StoreError, Unread, Why, iso, time};

/// Shorter holes are one late or missed reading, not a time worth telling about.
const LEAST: i64 = 3 * MINUTE;
/// Places that stopped and came back this close together belong to the same outage.
const SAME_TIME: i64 = 2 * MINUTE;
/// At the edge of the hour a cell up to this long may be cut: a few minutes of a sum are not worth telling about.
const CUT: i64 = 5 * MINUTE;

type Stretch = (i64, i64);

/// The one metric that shows whether a place was being watched.
const fn watched(kind: NodeKind) -> Option<&'static str> {
    match kind {
        NodeKind::VercelSite => Some("probe.ok"),
        NodeKind::VercelFunctions | NodeKind::SupabaseDataApi | NodeKind::SupabaseAuth | NodeKind::SupabaseStorage | NodeKind::SupabaseEdgeFunctions => {
            Some("http.requests")
        }
        NodeKind::SupabaseDatabase => Some("db.connection_ratio"),
        NodeKind::Client | NodeKind::SupabaseRealtime => None,
    }
}

fn length_in(stretches: &[Stretch], (from, to): Stretch) -> i64 {
    stretches.iter().map(|one| (one.1.min(to) - one.0.max(from)).max(0)).sum()
}

fn is_near(one: i64, other: i64) -> bool {
    (one - other).abs() <= SAME_TIME
}

fn is_same(one: &Unread, other: &Unread) -> bool {
    is_near(one.from, other.from)
        && match (one.to, other.to) {
            (Some(one), Some(other)) => is_near(one, other),
            (None, None) => true,
            _ => false,
        }
}

/// Whether a hole in the data is about the same time as an outage that ended
fn overlaps(hole: &Unread, ended: &Unread, now: i64) -> bool {
    hole.target == ended.target && ended.to.is_some_and(|to| hole.from < to) && hole.to.unwrap_or(now) > ended.from
}

/// Those that stopped and came back together stand together.
fn by_outage(all: impl IntoIterator<Item = Unread>) -> Vec<Vec<Unread>> {
    all.into_iter().fold(Vec::new(), |mut groups: Vec<Vec<Unread>>, one| {
        match groups.iter_mut().find(|places| places.first().is_some_and(|first| is_same(first, &one))) {
            Some(places) => places.push(one),
            None => groups.push(vec![one]),
        }
        groups
    })
}

/// How much of the last hour was read.
pub struct LastHour {
    pub read: i64,
    /// Too little to say "in the last hour".
    pub is_part: bool,
}

impl Home<'_> {
    /// The time a sum over a span was made of. A longer cell that sticks out is not in the sum, so it was not read either.
    pub(super) fn read_in(&self, metric: &str, target: &str, (from, to): Stretch) -> Result<i64, StoreError> {
        let (view, service, asked) = (self.world.view, self.world.service, query(metric, target, None));
        let in_the_sum = view.known_sum(service, &asked, from, to)?.known_ms;
        Ok(in_the_sum.max(length_in(&view.read_spans(service, &asked, CUT, from, to)?, (from, to))))
    }

    /// Counted back from the newest value.
    pub fn last_hour(&self, target: &str) -> Result<LastHour, StoreError> {
        let to = self.world.view.read_until(self.world.service, &query("http.requests", target, None), self.world.now)?;
        let read = self.read_in("http.requests", target, (to - HOUR, to))?;
        Ok(LastHour { read: (read + MINUTE / 2).div_euclid(MINUTE) * MINUTE, is_part: HOUR - read >= LEAST })
    }

    /// The requests of the last hour were read but not their failures, for example because those come as one value an hour.
    /// No failure to be seen then means nothing.
    pub fn misses_failures(&self, target: &str) -> Result<bool, StoreError> {
        let (view, service, now) = (self.world.view, self.world.service, self.world.now);
        if view.why_no_metric(service, &query("http.server_errors", target, None), now)? == Some(Why::NotCheckedYet) {
            return Ok(false);
        }
        let to = view.read_until(service, &query("http.requests", target, None), now)?;
        let span = (to - HOUR, to);
        Ok(self.read_in("http.requests", target, span)? - self.read_in("http.server_errors", target, span)? >= LEAST)
    }

    /// Holes between two readings. Time before the first reading is not a hole: the app was not watching yet.
    fn holes_of(&self, node: &FlowNode, metric: &str) -> Result<Vec<Unread>, StoreError> {
        let now = self.world.now;
        let target = node.id.0.as_str();
        let (view, service, asked) = (self.world.view, self.world.service, query(metric, target, None));
        // An hour that is not over yet was not read, even if its value is stored: the clock may have been set back into it.
        let Some(end) = view.last_end(service, &asked, now)? else { return Ok(Vec::new()) };
        let spans = view.read_spans(service, &asked, i64::MAX, now - DAY, now)?;
        let spans: Vec<Stretch> = spans.into_iter().filter(|span| span.0 < end).map(|span| (span.0, span.1.min(end))).collect();
        let hole = |from: i64, to: Option<i64>| Unread { target: target.to_owned(), from, to };
        let between = spans.windows(2).filter_map(|pair| if let [one, next] = pair { Some(hole(one.1, Some(next.0))) } else { None });
        // A late log is not an outage. Only an item that says it can't be read leaves an open end.
        let is_unreadable = self.unreadable(target, TargetKind::Node(node.kind)).is_some();
        let open = spans.last().filter(|last| last.1 < now && is_unreadable).map(|last| hole(last.1, None));
        Ok(between.chain(open).filter(|one| one.to.unwrap_or(now) - one.from >= LEAST && one.to.unwrap_or(now) > now - DAY).collect())
    }

    /// Worked out once: the headline, the timeline and what is remembered all ask for it.
    pub fn unread_times(&self) -> Result<&[Unread], StoreError> {
        if let Some(known) = self.unread.get() {
            return Ok(known);
        }
        let mut found = Vec::new();
        for node in self.roads.nodes.iter().filter(|node| node.presence == Presence::Present) {
            if let Some(metric) = watched(node.kind) {
                found.extend(self.holes_of(node, metric)?);
            }
        }
        Ok(self.unread.get_or_init(|| found))
    }

    /// Logs can be read again later, and then the data no longer shows that anything was missing. The app keeps what it said at the
    /// time, so the timeline can tell what was filled in afterwards. That includes an outage first seen when it was over.
    ///
    /// With a clock that was set back, an outage can begin later than now. It stays as it is until the clock gets there: nothing ends
    /// before it begins.
    pub fn remember_unread(&self, before: &[Unread]) -> Result<Vec<Unread>, StoreError> {
        let now = self.world.now;
        let found = self.unread_times()?;
        let goes_on = |one: &Unread| found.iter().any(|new| new.to.is_none() && new.target == one.target && (one.to.is_none() || new.from == one.from));
        let past = before.iter().filter(|one| one.to.unwrap_or(now) > now - DAY && !goes_on(one));
        let ended = past.map(|one| if one.from < now { Unread { to: Some(one.to.unwrap_or(now)), ..one.clone() } } else { one.clone() });
        let kept: Vec<Unread> = ended.filter(|one| one.to.is_none_or(|to| to - one.from >= LEAST)).collect();
        let is_known = |hole: &Unread| kept.iter().any(|one| overlaps(hole, one, now));
        let new: Vec<Unread> = found.iter().filter(|one| one.to.is_none() || !is_known(one)).cloned().collect();
        Ok(kept.into_iter().chain(new).collect())
    }

    /// The time the place could not be read has values now.
    fn is_read_back(&self, one: &Unread) -> Result<bool, StoreError> {
        let metric = self.roads.node(&one.target).and_then(|node| watched(node.kind));
        let (Some(metric), Some(to)) = (metric, one.to) else { return Ok(false) };
        let spans = self.world.view.read_spans(self.world.service, &query(metric, &one.target, None), i64::MAX, one.from, to)?;
        Ok(to - one.from - length_in(&spans, (one.from, to)) < LEAST)
    }

    /// The second line of the headline: some place was not watched for part of the last hour.
    pub fn partly_unread(&self) -> Result<Option<Message>, StoreError> {
        let now = self.world.now;
        let mut spans: Vec<Stretch> =
            self.unread_times()?.iter().map(|one| (one.from.max(now - HOUR), one.to.unwrap_or(now))).filter(|one| one.0 < one.1).collect();
        spans.sort_unstable();
        let (mut length, mut end) = (0, i64::MIN);
        for (from, to) in spans {
            length += (to - from.max(end)).max(0);
            end = end.max(to);
        }
        Ok((length >= LEAST).then(|| with("headline.part_unread", [("duration", lasting(length))])))
    }

    /// Two entries can count places at the same time. Where all of them belong to one project the entry names it, so nobody has to
    /// guess which ones.
    fn places_in(&self, places: &[Unread]) -> (&'static str, Vec<(&'static str, MessageParam)>) {
        if let [only] = places {
            return ("", vec![node(&only.target)]);
        }
        let count = ("count", how_many(places.len()));
        let mut groups = places.iter().map(|one| self.world.group_of(&one.target));
        match groups.next().flatten().filter(|first| groups.all(|group| group == Some(*first))) {
            Some(group) => ("_many_in", vec![("group", MessageParam::Node(NodeId(group.to_owned()))), count]),
            None => ("_many", vec![count]),
        }
    }

    fn message_for(&self, places: &[Unread], length: i64, is_over: bool, filled: usize) -> Message {
        let (ending, mut params) = self.places_in(places);
        if !is_over {
            return with(&format!("event.unread_now{ending}"), params);
        }
        params.push(("duration", lasting(length)));
        if filled == 0 {
            return with(&format!("event.unread{ending}"), params);
        }
        params.push(("filled", how_many(filled)));
        with(&format!("event.unread{ending}_rest_filled"), params)
    }

    /// One line per outage. Time already told by a gap event (app closed, log connection lost) is left out.
    pub fn unread_entries(&self, events: &[MonitorEvent], before: &[Unread]) -> Result<Vec<TimelineEntry>, StoreError> {
        let now = self.world.now;
        let mut told = Vec::new();
        for event in events.iter().filter(|event| matches!(event.kind, EventKind::MonitorGap | EventKind::StreamGap)) {
            let is_everywhere = event.kind == EventKind::MonitorGap;
            told.push((is_everywhere, event.target.0.as_str(), time(&event.at)?, event.end_at.as_ref().map(time).transpose()?));
        }
        let is_told = |one: &Unread| {
            told.iter().any(|(is_everywhere, target, from, to)| {
                let is_covered = to.is_none_or(|end| one.to.is_some_and(|to| to <= end + SAME_TIME));
                (*is_everywhere || *target == one.target) && *from <= one.from + SAME_TIME && is_covered
            })
        };
        let found = self.unread_times()?;
        let is_on_map = |target: &str| self.roads.node(target).is_some_and(|node| node.presence == Presence::Present);
        let (mut filled, mut open) = (Vec::new(), found.to_vec());
        for one in before.iter().filter(|one| one.to.is_some() && one.from < now && is_on_map(&one.target) && !is_told(one)) {
            if found.iter().any(|hole| overlaps(hole, one, now)) {
                continue;
            }
            // It may answer again before a value has come. Then the data shows no hole between two readings yet.
            if self.is_read_back(one)? { filled.push(one.clone()) } else { open.push(one.clone()) }
        }
        let groups = by_outage(open.into_iter().filter(|one| !is_told(one)));
        // The app notices the end later than the data shows it, so the start decides what belongs together. Each filled place is told once.
        let starts_with = |one: &Unread, places: &[Unread]| places.first().is_some_and(|first| first.to.is_some() && is_near(first.from, one.from));
        let (mut filled_with, mut alone) = (vec![0; groups.len()], Vec::new());
        for one in filled {
            match groups.iter().position(|places| starts_with(&one, places)).and_then(|index| filled_with.get_mut(index)) {
                Some(count) => *count += 1,
                None => alone.push(one),
            }
        }
        let mut entries = Vec::new();
        for (places, filled) in groups.iter().zip(filled_with) {
            entries.push(entry(places, |from, to| self.message_for(places, to.unwrap_or(now) - from, to.is_some(), filled))?);
        }
        // Places that were all filled in keep a line too. A line that was shown does not vanish.
        for places in by_outage(alone) {
            let (ending, params) = self.places_in(&places);
            entries.push(entry(&places, |_, _| with(&format!("event.unread_filled{ending}"), params))?);
        }
        Ok(entries.into_iter().flatten().collect())
    }
}

fn entry(places: &[Unread], message: impl FnOnce(i64, Option<i64>) -> Message) -> Result<Option<TimelineEntry>, StoreError> {
    let Some(first) = places.first() else { return Ok(None) };
    let from = places.iter().map(|one| one.from).min().unwrap_or(first.from);
    let to = first.to.and_then(|_| places.iter().filter_map(|one| one.to).max());
    let at = iso(from)?;
    Ok(Some(TimelineEntry {
        id: format!("unread:{}@{}", first.target, at.0),
        kind: TimelineKind::Event(EventKind::StreamGap),
        at,
        end_at: to.map(iso).transpose()?,
        target: TargetId(first.target.clone()),
        severity: Severity::Info,
        message: message(from, to),
        finding_id: None,
        opened_at: None,
    }))
}

/// "Can't be checked right now".
pub fn unavailable() -> Message {
    plain("summary.unavailable")
}
