//! Which secrets the rows still need, and the row half of removing a service or a connection.

use rusqlite::{OptionalExtension, params};

use super::condense::CONDENSED;
use super::{Store, StoreError, locked};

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
        if self.setting::<bool>(SECRETS_LOST)?.unwrap_or(false) {
            return Ok(SecretRefs::NotKnown);
        }
        self.with(|connection| {
            let mut query = connection
                .prepare("SELECT secret_ref FROM connection UNION SELECT secret_ref FROM channel WHERE secret_ref IS NOT NULL ORDER BY secret_ref")?;
            let names = query.query_map([], |row| row.get(0))?;
            Ok(SecretRefs::Known(names.collect::<Result<_, _>>()?))
        })
    }

    /// Removes a service and everything that was recorded for it. Its connections stay: other services can use them.
    ///
    /// The history of a whole service takes seconds, so it goes one series at a time and others get their turn in between.
    /// If the app is stopped meanwhile the service is still there and can be removed again.
    pub fn remove_service(&self, id: &str) -> Result<bool, StoreError> {
        let _turn = locked(&self.writing);
        let series = self.with(|connection| {
            let mut query = connection.prepare("SELECT id FROM metric_series WHERE service_id = ?1")?;
            let ids = query.query_map([id], |row| row.get(0))?;
            Ok(ids.collect::<Result<Vec<i64>, _>>()?)
        })?;
        for one in series {
            self.with(|connection| {
                let transaction = connection.transaction()?;
                // The next series can get the same number.
                transaction.execute("DELETE FROM setting WHERE name = ?1 || ?2", params![CONDENSED, one])?;
                transaction.execute("DELETE FROM metric_series WHERE id = ?1", [one])?;
                Ok(transaction.commit()?)
            })?;
        }
        const DELETE: &str = "DELETE FROM service WHERE id = ?1";
        let removed = self.with(|connection| Ok(connection.execute(DELETE, [id])?))?;
        // Batches that still wait for it are thrown away when their turn comes.
        if let Some(held) = &*locked(&self.held) {
            held.memory().execute(DELETE, [id])?;
        }
        Ok(removed > 0)
    }

    /// Removes a connection and its projects. Returns the name of its secret, which the caller deletes; None if there was no such connection.
    pub fn remove_connection(&self, id: &str) -> Result<Option<String>, StoreError> {
        self.with(|connection| Ok(connection.query_row("DELETE FROM connection WHERE id = ?1 RETURNING secret_ref", [id], |row| row.get(0)).optional()?))
    }
}
