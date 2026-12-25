//! Which secrets the rows still need, and the row half of removing a service or a connection.

use rusqlite::{OptionalExtension, params};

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
        let series = self.with(|connection| {
            let mut query = connection.prepare("SELECT id FROM metric_series WHERE service_id = ?1 ORDER BY dims_json <> '{}'")?;
            let ids = query.query_map([id], |row| row.get(0))?;
            Ok(ids.collect::<Result<Vec<i64>, _>>()?)
        })?;
        // Those without labels go first: they say what was read. If they stayed alone, every label would count as zero.
        for one in series {
            let _turn = locked(&self.writing);
            self.with(|connection| {
                let transaction = connection.transaction()?;
                // Another removal could have been faster, and the number belong to another service by now.
                if transaction.execute("DELETE FROM metric_series WHERE id = ?1 AND service_id = ?2", params![one, id])? > 0 {
                    // The next series can get the same number.
                    transaction.execute("DELETE FROM setting WHERE name = ?1 || ?2", params![CONDENSED, one])?;
                }
                Ok(transaction.commit()?)
            })?;
        }
        let _turn = locked(&self.writing);
        const DELETE: &str = "DELETE FROM service WHERE id = ?1";
        let removed = self.with(|connection| Ok(connection.execute(DELETE, [id])?))?;
        // Batches that still wait for it are thrown away when their turn comes.
        if let Some(held) = &*locked(&self.held) {
            held.memory().execute(DELETE, [id])?;
        }
        Ok(removed > 0)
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
