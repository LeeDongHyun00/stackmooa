//! The regular work: condensing, and once a day after midnight UTC removing what is too old and working out the usual values.

use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::cells::USUAL_STEP;
use super::condense::Condensing;
use super::convert::{DAY, MINUTE, json_of, name_of};
use super::map::roads;
use super::metrics::usual_of;
use super::vocabulary::kind_of;
use super::{Store, StoreError, locked};

const KEEP: i64 = 90 * DAY;
const KEEP_HALF_HOURS: i64 = 35 * DAY;
const KEEP_LOG_SAMPLES: i64 = 7 * DAY;
const DAYS_OF_A_WEEK: i64 = 7;
/// The UTC day whose tidying is finished.
const TIDIED: &str = "records.tidied_day";
const CLOCK: &str = "records.tidied_clock";
/// More than this since the last tidying is a break.
const BREAK: i64 = 2 * DAY;
/// After a longer break even the time before it only counts if the clock had run for a day by then.
const LONG_BREAK: i64 = 35 * DAY;
/// A lock goes to whoever asks first. Without a pause that would always be the tidying itself.
const PAUSE: Duration = Duration::from_millis(1);

/// What the clock said at the daily tidyings. After a break it can be wrong, and what is deleted stays deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Clock {
    /// A time before the last break. None if there was no tidying before it.
    before: Option<i64>,
    /// Since when it has run without a break.
    since: i64,
    last: i64,
}

impl Clock {
    fn new(now: i64) -> Self {
        Self { before: None, since: now, last: now }
    }

    fn at(self, now: i64) -> Self {
        if now < self.last {
            return Self { before: self.before.map(|before| before.min(now)), ..Self::new(now) };
        }
        let step = now - self.last;
        if step <= BREAK {
            return Self { last: now, ..self };
        }
        // Two wrong clocks one after the other must not vouch for each other.
        let is_sure = self.has_run_for_a_day() || step <= LONG_BREAK;
        Self { before: if is_sure { Some(self.last) } else { self.before }, ..Self::new(now) }
    }

    fn has_run_for_a_day(self) -> bool {
        self.last - self.since >= DAY
    }

    /// The time by which something is too old. None if nothing may be deleted yet.
    fn sure(self) -> Option<i64> {
        if self.has_run_for_a_day() { Some(self.last) } else { self.before }
    }
}

impl Store {
    /// To be called about every hour, also right after the start. It works in short pieces, so others can read and write meanwhile.
    ///
    /// It can be stopped at any point and called as often as one likes. While the disk is full it does nothing and returns false.
    pub fn tidy(&self, now: i64) -> Result<bool, StoreError> {
        if self.waiting_since().is_some() {
            return Ok(false);
        }
        match self.tidy_all(now) {
            Err(StoreError::Full) => Ok(false),
            result => result.map(|()| true),
        }
    }

    fn tidy_all(&self, now: i64) -> Result<(), StoreError> {
        let all = self.with(|connection| {
            let mut query = connection.prepare("SELECT id FROM metric_series ORDER BY id")?;
            Ok(query.query_map([], |row| row.get(0))?.collect::<Result<Vec<i64>, _>>()?)
        })?;
        for series in &all {
            while self.piece(|connection| match is_count(connection, *series)? {
                Some(is_count) => Condensing { connection, series: *series, is_count }.go_on(now),
                None => Ok(false),
            })? {}
        }
        // Not "or later": if the clock was ahead, its day must not keep the right one from being tidied.
        let day = now.div_euclid(DAY);
        if self.setting::<i64>(TIDIED)? == Some(day) {
            return Ok(());
        }
        let clock = self.setting::<Clock>(CLOCK)?.map_or_else(|| Clock::new(now), |clock| clock.at(now));
        self.save_setting(CLOCK, &clock)?;
        let sure = clock.sure();
        for series in &all {
            self.piece(|connection| {
                if let Some(sure) = sure {
                    remove_old_points(connection, *series, sure)?;
                }
                let is_count = is_count(connection, *series)?;
                is_count.map_or(Ok(()), |is_count| write_usual(connection, *series, is_count, now))
            })?;
        }
        if let Some(sure) = sure {
            self.piece(|connection| remove_old_records(connection, sure))?;
        }
        self.save_setting(TIDIED, &day)
    }

    /// One short transaction, then a chance for others. It takes turns with the batches: once one of them has to wait, nothing more is tidied.
    pub(super) fn piece<T>(&self, work: impl FnOnce(&Connection) -> Result<T, StoreError>) -> Result<T, StoreError> {
        let turn = locked(&self.writing);
        if self.waiting_since().is_some() {
            return Err(StoreError::Full);
        }
        let result = self.with(|connection| {
            let transaction = connection.transaction()?;
            let result = work(&transaction)?;
            transaction.commit()?;
            Ok(result)
        });
        drop(turn);
        std::thread::sleep(PAUSE);
        result
    }
}

/// Asked anew in every piece: in between a service can be removed and its number go to a series of another kind.
///
/// None if there is no such series, or for a name that a later version no longer knows. That one can't be condensed, but it still grows too old.
fn is_count(connection: &Connection, series: i64) -> Result<Option<bool>, StoreError> {
    let mut query = connection.prepare_cached("SELECT metric FROM metric_series WHERE id = ?1")?;
    let metric: Option<String> = query.query_row([series], |row| row.get(0)).optional()?;
    Ok(metric.map(|metric| kind_of(&metric)).transpose()?.flatten().map(|kind| kind.is_count))
}

fn remove_old_points(connection: &Connection, series: i64, now: i64) -> Result<(), StoreError> {
    let mut delete = connection.prepare_cached("DELETE FROM metric_point WHERE series_id = ?1 AND step_sec = ?2 AND at_ms < ?3")?;
    for (step, keep) in [(60, KEEP), (300, KEEP), (1800, KEEP_HALF_HOURS), (3600, KEEP), (86400, KEEP)] {
        delete.execute([series, step, now - keep])?;
    }
    Ok(())
}

/// What is still going on or still there has no end and stays.
fn remove_old_records(connection: &Connection, now: i64) -> Result<(), StoreError> {
    for (table, end, keep) in [("inventory_object", "gone_ms", KEEP), ("monitor_run", "alive_ms", KEEP), ("log_sample", "at_ms", KEEP_LOG_SAMPLES)] {
        connection.execute(&format!("DELETE FROM {table} WHERE {end} < ?1"), [now - keep])?;
    }
    // The newest deployment of a project stays however old it is: what was read of the one before says nothing about it.
    let lasting = roads()?.places.iter().filter_map(|place| place.absent_until).map(|kind| name_of(&kind)).collect::<Result<Vec<_>, _>>()?;
    const OLD: &str = "DELETE FROM event WHERE end_ms < ?1 AND NOT (kind IN (SELECT value FROM json_each(?2))
        AND at_ms = (SELECT max(one.at_ms) FROM event one WHERE one.service_id = event.service_id AND one.kind = event.kind AND one.target_id = event.target_id))";
    connection.execute(OLD, params![now - KEEP, json_of(&lasting)?])?;
    Ok(())
}

/// The answers of `Snapshot::usual` for every half hour, as they are on this day.
fn write_usual(connection: &Connection, series: i64, is_count: bool, now: i64) -> Result<(), StoreError> {
    let halves = connection
        .prepare_cached("SELECT at_ms, value FROM metric_point WHERE series_id = ?1 AND step_sec = 1800 AND at_ms <= ?2 ORDER BY at_ms")?
        .query_map([series, now], |row| Ok((row.get::<_, i64>(0)? - if is_count { 0 } else { USUAL_STEP }, row.get(1)?)))?
        .collect::<Result<Vec<(i64, f64)>, _>>()?;
    connection.prepare_cached("DELETE FROM usual WHERE series_id = ?1")?.execute([series])?;
    let mut insert = connection.prepare_cached("INSERT INTO usual (series_id, slot, median, days, computed_ms) VALUES (?1, ?2, ?3, ?4, ?5)")?;
    let today = now.div_euclid(DAY) * DAY;
    for half in 0..DAY / USUAL_STEP {
        for ahead in 0..DAYS_OF_A_WEEK {
            let time = today + ahead * DAY + half * USUAL_STEP;
            // Only days that are over count, seen from today. So the other weekdays are worked out as if they were today.
            let Some(usual) = usual_of(halves.iter().copied().filter(|(from, _)| *from < today), time) else { continue };
            let slot = if usual.is_by_weekday { weekday(time) * (DAY / USUAL_STEP) + half } else { -1 - half };
            insert.execute(params![series, slot, usual.median, i64::try_from(usual.days).unwrap_or(i64::MAX), now])?;
            if !usual.is_by_weekday {
                break;
            }
        }
    }
    Ok(())
}

/// Sunday is 0. The first day of the count, 1970-01-01, was a Thursday.
fn weekday(time: i64) -> i64 {
    (time.div_euclid(DAY) + 4).rem_euclid(DAYS_OF_A_WEEK)
}

/// None if the store was never tidied.
#[cfg(test)]
pub(super) fn tidied_day(store: &Store) -> Option<i64> {
    let read = |connection: &mut Connection| {
        Ok(connection.query_row("SELECT CAST(value_json AS INTEGER) FROM setting WHERE name = ?1", [TIDIED], |row| row.get(0)).optional()?)
    };
    store.with(read).unwrap()
}

const _: () = assert!(USUAL_STEP == 30 * MINUTE);
