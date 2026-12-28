//! The rows behind the map: what was seen of each project and when it was read. The map itself is worked out anew at every reading.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, params};

use super::StoreError;
use super::convert::{MINUTE, from_json, from_name, iso, json_of, name_of};
use super::map::{FlowMap, Group, Memory, Moment, Named, Place, Reads, Seen, map_of, places_of, provider_of, roads};
use super::snapshot::Snapshot;
use super::take_in::{TakeInError, write_event};
use crate::contracts::common::{Confidence, Message, MessageParam, NodeId, Severity, TargetId};
use crate::contracts::ingest::{EventKind, EventTag, MonitorEvent, Presence, TopologyUpdate};
use crate::contracts::registry::DecidedBy;

/// A request may show up in the log this much later than it came.
const LOG_LAG: i64 = 10 * MINUTE;

/// Everything seen of a service.
fn read_memory(connection: &Connection, service: &str) -> Result<Memory, StoreError> {
    let mut memory = Memory::new();
    let mut query = connection.prepare_cached("SELECT group_id, kind, caller, first_seen_ms, last_seen_ms FROM topology_seen WHERE service_id = ?1")?;
    let mut rows = query.query([service])?;
    while let Some(row) = rows.next()? {
        let group = group_in(&mut memory, &row.get::<_, String>(0)?)?;
        let kind = from_name(row.get(1)?)?;
        let caller: String = row.get(2)?;
        let seen = Seen { first: row.get(3)?, last: row.get(4)? };
        if caller.is_empty() {
            group.places.insert(kind, seen);
        } else {
            group.calls.insert((kind, from_name(caller)?), seen);
        }
    }
    let mut query = connection.prepare_cached("SELECT group_id, collector_id, newest_ms, before_ms FROM topology_read WHERE service_id = ?1")?;
    let mut rows = query.query([service])?;
    while let Some(row) = rows.next()? {
        let reads = Reads { newest: row.get(2)?, before: row.get(3)? };
        group_in(&mut memory, &row.get::<_, String>(0)?)?.reads.insert(row.get(1)?, reads);
    }
    let mut query = connection.prepare_cached("SELECT group_id, named_ms, label_json, region FROM topology_group WHERE service_id = ?1")?;
    let mut rows = query.query([service])?;
    while let Some(row) = rows.next()? {
        let named = Named { as_of: row.get(1)?, label: from_json(&row.get::<_, String>(2)?)?, region: row.get(3)? };
        group_in(&mut memory, &row.get::<_, String>(0)?)?.named = Some(named);
    }
    Ok(memory)
}

fn group_in<'a>(memory: &'a mut Memory, id: &str) -> Result<&'a mut Group, StoreError> {
    let provider = provider_of(id).ok_or_else(|| StoreError::Other("a stored project belongs to no provider".to_owned()))?;
    Ok(memory.entry(id.to_owned()).or_insert_with(|| Group::new(provider)))
}

fn write_group(connection: &Connection, service: &str, id: &str, group: &Group) -> Result<(), StoreError> {
    let mut insert = connection.prepare_cached(
        "INSERT INTO topology_seen (service_id, group_id, kind, caller, first_seen_ms, last_seen_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (service_id, group_id, kind, caller) DO UPDATE SET first_seen_ms = excluded.first_seen_ms, last_seen_ms = excluded.last_seen_ms",
    )?;
    for (kind, seen) in &group.places {
        insert.execute(params![service, id, name_of(kind)?, "", seen.first, seen.last])?;
    }
    for ((kind, caller), seen) in &group.calls {
        insert.execute(params![service, id, name_of(kind)?, name_of(caller)?, seen.first, seen.last])?;
    }
    let mut insert = connection.prepare_cached(
        "INSERT INTO topology_read (service_id, group_id, collector_id, newest_ms, before_ms) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (service_id, group_id, collector_id) DO UPDATE SET newest_ms = excluded.newest_ms, before_ms = excluded.before_ms",
    )?;
    for (collector, reads) in &group.reads {
        insert.execute(params![service, id, collector, reads.newest, reads.before])?;
    }
    if let Some(Named { as_of, label, region }) = &group.named {
        connection
            .prepare_cached(
                "INSERT INTO topology_group (service_id, group_id, named_ms, label_json, region) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (service_id, group_id) DO UPDATE SET named_ms = excluded.named_ms, label_json = excluded.label_json, region = excluded.region",
            )?
            .execute(params![service, id, as_of, json_of(label)?, region])?;
    }
    Ok(())
}

/// Takes in all messages of one batch about the map as one step, and notes which places showed up or went away with it.
pub(super) fn write_topology(connection: &Connection, service: &str, messages: &[&TopologyUpdate]) -> Result<(), TakeInError> {
    if messages.is_empty() {
        return Ok(());
    }
    let before = read_memory(connection, service)?;
    let mut after = before.clone();
    for message in messages {
        let id = &message.group.id.0;
        if provider_of(id) != Some(message.group.provider) {
            return Err(TakeInError::Invalid("the provider of a project"));
        }
        let known = after.remove(id).unwrap_or_else(|| Group::new(message.group.provider));
        after.insert(id.clone(), known.with(message)?.ok_or(TakeInError::Invalid("a time"))?);
    }
    let touched: BTreeSet<&String> = messages.iter().map(|message| &message.group.id.0).collect();
    for (id, group) in after.iter().filter(|(id, _)| touched.contains(id)) {
        write_group(connection, service, id, group)?;
    }
    place_events(&before, &after)?.iter().try_for_each(|event| write_event(connection, service, event))
}

/// A place is new only if the app knew before that it was not there. While the app looks back for the first time it does not know yet,
/// so everything it finds then was there all along and is not news.
fn place_events(before: &Memory, after: &Memory) -> Result<Vec<MonitorEvent>, StoreError> {
    let old: BTreeMap<String, Presence> = places_of(before, None)?.into_iter().map(|place| (place.id, place.presence)).collect();
    let mut events = Vec::new();
    for place in places_of(after, None)? {
        match (old.get(&place.id), place.presence) {
            (Some(Presence::Absent), Presence::Present) => events.extend(arrival(before, &place)?),
            (Some(Presence::Present), Presence::Absent) => events.extend(departure(&place)?),
            _ => {}
        }
    }
    Ok(events)
}

/// Gone since the newest list that misses it, whatever order the lists came in and whatever else came with them.
fn departure(place: &Place<'_>) -> Result<Option<MonitorEvent>, StoreError> {
    let Some((_, group)) = place.group else { return Ok(None) };
    let Some(entry) = roads()?.places.iter().find(|entry| entry.kind == place.kind) else { return Ok(None) };
    let newest = entry.collectors.iter().filter_map(|collector| group.reads.get(collector)).map(|read| read.newest).max();
    newest.map(|at| event(EventKind::PlaceGone, "event.place.gone", &place.id, at)).transpose()
}

fn arrival(before: &Memory, place: &Place<'_>) -> Result<Option<MonitorEvent>, StoreError> {
    let (Some(seen), Some((group, _))) = (place.seen, place.group) else { return Ok(None) };
    let Some(entry) = roads()?.places.iter().find(|entry| entry.kind == place.kind) else { return Ok(None) };
    let (at, message) = match entry.decided_by {
        DecidedBy::Request => (seen.first, "event.place.first_seen"),
        _ => (seen.last, "event.place.added"),
    };
    // An old part of the look-back that arrives late is not news: what was read as "none" had only missed it.
    let known = before.get(group).into_iter().flat_map(|group| entry.collectors.iter().filter_map(|collector| group.reads.get(collector)));
    let is_news = known.map(|read| read.newest).min().is_some_and(|read| at >= read - LOG_LAG);
    is_news.then(|| event(EventKind::PlaceFirstSeen, message, &place.id, at)).transpose()
}

fn event(kind: EventKind, message: &str, place: &str, at: i64) -> Result<MonitorEvent, StoreError> {
    #[expect(clippy::cast_precision_loss, reason = "a time in milliseconds is far below 2^53")]
    let source_id = format!("{place}@{}", at as f64 / 1000.0);
    let params = BTreeMap::from([("node".to_owned(), MessageParam::Node(NodeId(place.to_owned())))]);
    Ok(MonitorEvent {
        tag: EventTag,
        id: format!("{}:{source_id}", name_of(&kind)?),
        kind,
        source_id,
        at: iso(at)?,
        end_at: Some(iso(at)?),
        target: TargetId(place.to_owned()),
        item_id: None,
        severity: Severity::Info,
        confidence: Confidence::Confirmed,
        message: Message { key: message.to_owned(), params: Some(params) },
    })
}

/// A project that the user connected is on the map before anybody has read it. Otherwise nobody would miss it. What the user connected is
/// only written to the disk.
fn add_connected(disk: &Connection, service: &str, memory: &mut Memory) -> Result<(), StoreError> {
    let mut query = disk.prepare_cached("SELECT provider, alias FROM resource WHERE service_id = ?1 AND connection_id IS NOT NULL")?;
    let ids = query.query_map([service], |row| Ok(format!("{}@{}", row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
    ids.collect::<Result<Vec<_>, _>>()?.iter().try_for_each(|id| group_in(memory, id).map(|_| ()))
}

impl Snapshot<'_> {
    /// The places and roads as far as they are known at `now`. Without any project there are only the users.
    pub fn map(&self, service: &str, now: i64) -> Result<FlowMap, StoreError> {
        let mut memory = read_memory(self.small(), service)?;
        add_connected(self.disk(), service, &mut memory)?;
        let mut changes = Vec::new();
        for kind in roads()?.places.iter().filter_map(|place| place.absent_until) {
            let mut query = self.small().prepare_cached("SELECT target_id, at_ms FROM event WHERE service_id = ?1 AND kind = ?2 AND at_ms <= ?3")?;
            let rows = query.query_map(params![service, name_of(&kind)?, now], |row| Ok((kind, row.get(0)?, row.get(1)?)))?;
            changes.extend(rows.collect::<Result<Vec<_>, _>>()?);
        }
        map_of(&memory, &Moment { now, changes })
    }
}
