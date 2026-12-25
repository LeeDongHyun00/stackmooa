//! Lists of things a provider names, for example security warnings: what is on them now, since when, and what has gone.

use rusqlite::{Connection, OptionalExtension, Row, params};

use super::StoreError;
use super::convert::{DAY, from_json, from_name, json_of, millis, name_of};
use super::snapshot::Snapshot;
use super::take_in::TakeInError;
use crate::contracts::ingest::{InventoryObject, ObjectSet};

/// A list that was not read again for this long says nothing about now.
const STALE: i64 = 2 * DAY;

/// A list as it was read last.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectsNow {
    pub read_ms: i64,
    /// False if it was not read to its end for two days: then something that is missing here may still exist.
    pub is_complete: bool,
    pub objects: Vec<ObjectNow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectNow {
    pub object: InventoryObject,
    pub first_seen_ms: i64,
    pub last_seen_ms: i64,
}

/// Lists go by their own time. A complete one says of everything it doesn't name that it is gone; a partial one says nothing about the rest.
pub(super) fn write_objects(connection: &Connection, service_id: &str, list: &ObjectSet) -> Result<(), TakeInError> {
    let at = millis(&list.as_of).ok_or(TakeInError::Invalid("a time"))?;
    let place = (service_id, list.set.as_str(), list.target.0.as_str());
    // If a newer complete list doesn't name an object of this one, it is gone since then.
    let complete: Option<i64> = connection
        .prepare_cached("SELECT complete_ms FROM object_set WHERE service_id = ?1 AND set_name = ?2 AND target_id = ?3")?
        .query_row(place, |row| row.get(0))
        .optional()?
        .flatten();
    let gone_since = complete.filter(|complete| at < *complete);
    for object in &list.objects {
        write_object(connection, place, object, at, gone_since)?;
    }
    if list.complete {
        let keys = json_of(&list.objects.iter().map(|object| object.key.as_str()).collect::<Vec<_>>())?;
        let (service, set, target) = place;
        connection
            .prepare_cached(
                "UPDATE inventory_object SET gone_ms = ?4 WHERE service_id = ?1 AND set_name = ?2 AND target_id = ?3
                 AND last_seen_ms <= ?4 AND (gone_ms IS NULL OR gone_ms > ?4) AND object_key NOT IN (SELECT value FROM json_each(?5))",
            )?
            .execute(params![service, set, target, at, keys])?;
    }
    let (service, set, target) = place;
    connection
        .prepare_cached(
            "INSERT INTO object_set (service_id, set_name, target_id, read_ms, complete_ms) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (service_id, set_name, target_id) DO UPDATE SET read_ms = max(read_ms, excluded.read_ms),
                 complete_ms = CASE WHEN complete_ms IS NULL OR excluded.complete_ms > complete_ms THEN coalesce(excluded.complete_ms, complete_ms) ELSE complete_ms END",
        )?
        .execute(params![service, set, target, at, list.complete.then_some(at)])?;
    Ok(())
}

fn write_object(
    connection: &Connection,
    (service, set, target): (&str, &str, &str),
    object: &InventoryObject,
    at: i64,
    gone_since: Option<i64>,
) -> Result<(), TakeInError> {
    // An older list only says that the object was there earlier. A newer one also says what it looks like and that it is there.
    connection
        .prepare_cached(
            "INSERT INTO inventory_object
                 (service_id, set_name, target_id, object_key, group_key, level, label, attrs_json, first_seen_ms, last_seen_ms, gone_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, ?10)
             ON CONFLICT (service_id, set_name, target_id, object_key) DO UPDATE SET
                 first_seen_ms = min(first_seen_ms, excluded.first_seen_ms),
                 group_key = CASE WHEN ?9 >= last_seen_ms THEN excluded.group_key ELSE group_key END,
                 level = CASE WHEN ?9 >= last_seen_ms THEN excluded.level ELSE level END,
                 label = CASE WHEN ?9 >= last_seen_ms THEN excluded.label ELSE label END,
                 attrs_json = CASE WHEN ?9 >= last_seen_ms THEN excluded.attrs_json ELSE attrs_json END,
                 gone_ms = CASE WHEN ?9 >= last_seen_ms AND (gone_ms IS NULL OR ?9 >= gone_ms) THEN excluded.gone_ms ELSE gone_ms END,
                 last_seen_ms = max(last_seen_ms, excluded.last_seen_ms)",
        )?
        .execute(params![
            service,
            set,
            target,
            object.key,
            object.group_key,
            name_of(&object.level)?,
            object.label,
            json_of(object.attrs.as_ref().unwrap_or(&Default::default()))?,
            at,
            gone_since
        ])?;
    Ok(())
}

impl Snapshot<'_> {
    /// None if the list was never read, not for two days, or only after `now`. An empty list means that nothing was found.
    pub fn objects(&self, service: &str, set: &str, target: &str, now: i64) -> Result<Option<ObjectsNow>, StoreError> {
        let mut query =
            self.small().prepare_cached("SELECT read_ms, complete_ms FROM object_set WHERE service_id = ?1 AND set_name = ?2 AND target_id = ?3")?;
        let read: Option<(i64, Option<i64>)> = query.query_row([service, set, target], |row| Ok((row.get(0)?, row.get(1)?))).optional()?;
        let is_recent = |time: i64| (0..=STALE).contains(&now.saturating_sub(time));
        let Some((read_ms, complete_ms)) = read.filter(|(read, _)| is_recent(*read)) else { return Ok(None) };
        let is_complete = complete_ms.is_some_and(is_recent);
        let mut query = self.small().prepare_cached(
            "SELECT object_key, group_key, level, label, attrs_json, first_seen_ms, last_seen_ms FROM inventory_object
             WHERE service_id = ?1 AND set_name = ?2 AND target_id = ?3 AND gone_ms IS NULL ORDER BY object_key",
        )?;
        let mut rows = query.query([service, set, target])?;
        let mut objects = Vec::new();
        while let Some(row) = rows.next()? {
            objects.push(object_of(row)?);
        }
        Ok(Some(ObjectsNow { read_ms, is_complete, objects }))
    }
}

fn object_of(row: &Row<'_>) -> Result<ObjectNow, StoreError> {
    let attrs: std::collections::BTreeMap<String, String> = from_json(&row.get::<_, String>(4)?)?;
    Ok(ObjectNow {
        object: InventoryObject {
            key: row.get(0)?,
            group_key: row.get(1)?,
            level: from_name(row.get(2)?)?,
            label: row.get(3)?,
            attrs: Some(attrs).filter(|attrs| !attrs.is_empty()),
        },
        first_seen_ms: row.get(5)?,
        last_seen_ms: row.get(6)?,
    })
}
