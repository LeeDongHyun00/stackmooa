//! The regular work: condensing, and once a day after midnight UTC removing what is too old and working out the usual values.

use std::time::Duration;

use rusqlite::{Connection, params};

use super::cells::USUAL_STEP;
use super::condense::Condensing;
use super::convert::{DAY, MINUTE};
use super::metrics::usual_of;
use super::vocabulary::kind_of;
use super::{Store, StoreError};

const KEEP: i64 = 90 * DAY;
const KEEP_HALF_HOURS: i64 = 35 * DAY;
const DAYS_OF_A_WEEK: i64 = 7;
/// The UTC day whose tidying is finished.
const TIDIED: &str = "records.tidied_day";
/// A lock goes to whoever asks first. Without a pause that would always be the tidying itself.
const PAUSE: Duration = Duration::from_millis(1);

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
            let mut query = connection.prepare("SELECT id, metric FROM metric_series ORDER BY id")?;
            let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok(rows.collect::<Result<Vec<(i64, String)>, _>>()?)
        })?;
        let mut series = Vec::new();
        for (id, metric) in all {
            // A name that a later version no longer knows can't be condensed, but it still grows too old.
            series.push((id, kind_of(&metric)?.map(|kind| kind.is_count)));
        }
        for (id, is_count) in &series {
            let Some(is_count) = *is_count else { continue };
            while self.piece(|connection| Condensing { connection, series: *id, is_count }.go_on(now))? {}
        }
        let day = now.div_euclid(DAY);
        if self.setting::<i64>(TIDIED)?.is_some_and(|tidied| tidied >= day) {
            return Ok(());
        }
        for (id, is_count) in &series {
            self.piece(|connection| {
                remove_old_points(connection, *id, now)?;
                if let Some(is_count) = is_count { write_usual(connection, *id, *is_count, now) } else { Ok(()) }
            })?;
        }
        self.piece(|connection| remove_old_records(connection, now))?;
        self.save_setting(TIDIED, &day)
    }

    /// One short transaction, then a chance for others.
    fn piece<T>(&self, work: impl FnOnce(&Connection) -> Result<T, StoreError>) -> Result<T, StoreError> {
        let result = self.with(|connection| {
            let transaction = connection.transaction()?;
            let result = work(&transaction)?;
            transaction.commit()?;
            Ok(result)
        });
        std::thread::sleep(PAUSE);
        result
    }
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
    for (table, end) in [("event", "end_ms"), ("inventory_object", "gone_ms"), ("monitor_run", "alive_ms")] {
        connection.execute(&format!("DELETE FROM {table} WHERE {end} < ?1"), [now - KEEP])?;
    }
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
    use rusqlite::OptionalExtension;
    let read = |connection: &mut Connection| {
        Ok(connection.query_row("SELECT CAST(value_json AS INTEGER) FROM setting WHERE name = ?1", [TIDIED], |row| row.get(0)).optional()?)
    };
    store.with(read).unwrap()
}

const _: () = assert!(USUAL_STEP == 30 * MINUTE);
