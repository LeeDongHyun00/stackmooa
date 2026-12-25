//! Which secrets the rows still need, and the row half of removing a service or a connection.

use rusqlite::{Connection, OptionalExtension, params};

use super::condense::CONDENSED;
use super::{Store, StoreError, Stored, locked};

/// Set when rows with names of secrets may have been lost. It is never taken back.
pub(super) const SECRETS_LOST: &str = "records.secrets_lost";

/// The names of all secrets that rows point to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretRefs {
    /// Any other secret of the app belongs to nothing any more.
    Known(Vec<String>),
    /// Rows were lost with a broken file. No secret may be deleted for being absent here.
    NotKnown,
}

impl Store {
    pub fn secret_refs(&self) -> Result<SecretRefs, StoreError> {
        // A mark that can't be understood counts as set: a token too many is harmless, one too few isn't.
        if !matches!(self.stored(SECRETS_LOST)?, Stored::Never | Stored::Value(false)) {
            return Ok(SecretRefs::NotKnown);
        }
        self.with(|connection| {
            let mut query = connection.prepare(
                "SELECT secret_ref FROM connection UNION SELECT secret_ref FROM channel WHERE secret_ref IS NOT NULL
                 UNION SELECT secret_ref FROM ai_setup WHERE secret_ref IS NOT NULL ORDER BY secret_ref",
            )?;
            let names = query.query_map([], |row| row.get(0))?;
            Ok(SecretRefs::Known(names.collect::<Result<_, _>>()?))
        })
    }

    /// Removes a service and everything that was recorded for it. Its connections stay: other services can use them.
    ///
    /// The history of a whole service takes seconds, so it goes one series at a time and others get their turn in between.
    /// If the app is stopped meanwhile the service is still there and can be removed again.
    pub fn remove_service(&self, id: &str) -> Result<bool, StoreError> {
        while self.remove_next_series(id)? {}
        let _turn = locked(&self.writing);
        const DELETE: &str = "DELETE FROM service WHERE id = ?1";
        let removed = self.with(|connection| {
            let transaction = connection.transaction()?;
            // A batch can have brought a series after the last one went.
            const NOTES: &str = "DELETE FROM setting WHERE name IN (SELECT ?1 || id FROM metric_series WHERE service_id = ?2)";
            transaction.execute(NOTES, params![CONDENSED, id])?;
            let removed = transaction.execute(DELETE, [id])?;
            transaction.commit()?;
            Ok(removed)
        })?;
        // Batches that still wait for it are thrown away when their turn comes.
        if let Some(held) = &*locked(&self.held) {
            held.memory().execute(DELETE, [id])?;
        }
        Ok(removed > 0)
    }

    /// False if none is left.
    ///
    /// The series without labels say what was read, so they go first: if they stayed alone, every label would count as zero. A batch that
    /// comes in between can bring one back. That is why the order is looked up again for every single one.
    pub(super) fn remove_next_series(&self, id: &str) -> Result<bool, StoreError> {
        const NEXT: &str = "SELECT id, dims_json <> '{}' FROM metric_series WHERE service_id = ?1 ORDER BY 2, 1 LIMIT 1";
        let _turn = locked(&self.writing);
        let next: Option<(i64, bool)> = self.with(|connection| Ok(connection.query_row(NEXT, [id], |row| Ok((row.get(0)?, row.get(1)?))).optional()?))?;
        let Some((series, has_labels)) = next else { return Ok(false) };
        // What waits in memory says what was read too. Its batches are not touched.
        if let Some(held) = locked(&self.held).as_ref().filter(|_| has_labels) {
            let mut query = held.memory().prepare("SELECT id FROM metric_series WHERE service_id = ?1 AND dims_json = '{}'")?;
            let wholes = query.query_map([id], |row| row.get(0))?.collect::<Result<Vec<i64>, _>>()?;
            wholes.into_iter().try_for_each(|series| remove_series(held.memory(), series))?;
        }
        self.with(|connection| {
            let transaction = connection.transaction()?;
            remove_series(&transaction, series)?;
            Ok(transaction.commit()?)
        })?;
        Ok(true)
    }

    /// The name of the secret of a connection. None if there is no such connection.
    pub fn connection_secret(&self, id: &str) -> Result<Option<String>, StoreError> {
        self.with(|connection| Ok(connection.query_row("SELECT secret_ref FROM connection WHERE id = ?1", [id], |row| row.get(0)).optional()?))
    }

    /// Removes a connection and its projects. Delete its secret first (`connection_secret`), so that none is left without an owner.
    ///
    /// What was recorded stays with the service: a project that is connected again goes on from there. So the alias of a project must
    /// not be given to another one of the same service.
    pub fn remove_connection(&self, id: &str) -> Result<bool, StoreError> {
        self.with(|connection| Ok(connection.execute("DELETE FROM connection WHERE id = ?1", [id])? > 0))
    }
}

/// With the note how far it was condensed: the next series can get the same number.
fn remove_series(connection: &Connection, series: i64) -> Result<(), StoreError> {
    connection.execute("DELETE FROM metric_series WHERE id = ?1", [series])?;
    connection.execute("DELETE FROM setting WHERE name = ?1 || ?2", params![CONDENSED, series])?;
    Ok(())
}
