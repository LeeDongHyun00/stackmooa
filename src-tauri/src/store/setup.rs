//! What a person connected: the service, its connections and their projects.

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use super::convert::{from_json, from_name, json_of, name_of};
use super::{Store, StoreError};
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{ConnectionStatus, ExpirySource, ServiceSettings, ServiceSummary};

/// One token. Its value is in the vault under the name `secret_ref`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredConnection {
    pub id: String,
    pub provider: Provider,
    pub secret_ref: String,
    pub status: ConnectionStatus,
    pub expires_ms: Option<i64>,
    pub expiry_source: ExpirySource,
    pub created_ms: i64,
}

/// A project of a provider before it has its alias
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProject {
    pub id: String,
    pub connection_id: String,
    pub provider: Provider,
    pub provider_id: String,
    pub name: String,
    pub region: Option<String>,
    pub organization: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredProject {
    pub id: String,
    /// None since the connection was removed. Nothing can be read then, but its history stays.
    pub connection_id: Option<String>,
    pub provider: Provider,
    pub alias: String,
    pub provider_id: String,
    pub organization: Option<String>,
}

impl Store {
    pub fn connections(&self) -> Result<Vec<StoredConnection>, StoreError> {
        self.with(|connection| {
            let mut query =
                connection.prepare("SELECT id, provider, secret_ref, status, expires_ms, expiry_source, created_ms FROM connection ORDER BY created_ms, id")?;
            let mut rows = query.query([])?;
            let mut all = Vec::new();
            while let Some(row) = rows.next()? {
                all.push(connection_of(row)?);
            }
            Ok(all)
        })
    }

    /// `visible` are the provider's ids of the projects this token sees. A project whose connection was removed goes on with this one.
    pub fn add_connection(&self, new: &StoredConnection, visible: &[&str]) -> Result<(), StoreError> {
        let (provider, status, source) = (name_of(&new.provider)?, name_of(&new.status)?, name_of(&new.expiry_source)?);
        self.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO connection (id, provider, auth_kind, secret_ref, status, expires_ms, expiry_source, created_ms, checked_ms)
                 VALUES (?1, ?2, 'token', ?3, ?4, ?5, ?6, ?7, ?7)",
                params![new.id, provider, new.secret_ref, status, new.expires_ms, source, new.created_ms],
            )?;
            for id in visible {
                transaction.execute(
                    "UPDATE resource SET connection_id = ?1 WHERE connection_id IS NULL AND provider = ?2 AND provider_id = ?3",
                    params![new.id, provider, id],
                )?;
            }
            Ok(transaction.commit()?)
        })
    }

    /// Another token for the same connection. False if there is no such connection any more.
    pub fn change_secret(&self, id: &str, secret_ref: &str, expires: (Option<i64>, ExpirySource), now: i64) -> Result<bool, StoreError> {
        let source = name_of(&expires.1)?;
        self.with(|connection| {
            const CHANGE: &str = "UPDATE connection SET secret_ref = ?2, status = 'ok', expires_ms = ?3, expiry_source = ?4, checked_ms = ?5 WHERE id = ?1";
            Ok(connection.execute(CHANGE, params![id, secret_ref, expires.0, source, now])? > 0)
        })
    }

    /// The service. This version watches one.
    pub fn service(&self) -> Result<Option<ServiceSummary>, StoreError> {
        const FIRST: &str = "SELECT id, name FROM service ORDER BY created_ms, id LIMIT 1";
        self.with(|connection| Ok(connection.query_row(FIRST, [], |row| Ok(ServiceSummary { id: row.get(0)?, name: row.get(1)? })).optional()?))
    }

    /// The service with its projects, or nothing at all. False if there is one already.
    pub fn create_service(&self, service: &ServiceSummary, projects: &[NewProject], now: i64) -> Result<bool, StoreError> {
        self.with(|connection| {
            let transaction = connection.transaction()?;
            const INSERT: &str = "INSERT INTO service (id, name, created_ms) SELECT ?1, ?2, ?3 WHERE NOT EXISTS (SELECT 1 FROM service)";
            if transaction.execute(INSERT, params![service.id, service.name, now])? == 0 {
                return Ok(false);
            }
            projects.iter().try_for_each(|project| add_project(&transaction, &service.id, project))?;
            transaction.commit()?;
            Ok(true)
        })
    }

    /// False if the service watches a project of this provider already.
    pub fn add_project(&self, service_id: &str, project: &NewProject) -> Result<bool, StoreError> {
        let provider = name_of(&project.provider)?;
        self.with(|connection| {
            let transaction = connection.transaction()?;
            const WATCHED: &str = "SELECT EXISTS (SELECT 1 FROM resource WHERE service_id = ?1 AND provider = ?2 AND connection_id IS NOT NULL)";
            if transaction.query_row(WATCHED, [service_id, &provider], |row| row.get(0))? {
                return Ok(false);
            }
            add_project(&transaction, service_id, project)?;
            transaction.commit()?;
            Ok(true)
        })
    }

    /// All projects a service ever watched, by their alias
    pub fn projects(&self, service_id: &str) -> Result<Vec<StoredProject>, StoreError> {
        self.with(|connection| {
            let mut query = connection
                .prepare("SELECT id, connection_id, provider, alias, provider_id, organization FROM resource WHERE service_id = ?1 ORDER BY alias")?;
            let mut rows = query.query([service_id])?;
            let mut all = Vec::new();
            while let Some(row) = rows.next()? {
                all.push(StoredProject {
                    id: row.get(0)?,
                    connection_id: row.get(1)?,
                    provider: from_name(row.get(2)?)?,
                    alias: row.get(3)?,
                    provider_id: row.get(4)?,
                    organization: row.get(5)?,
                });
            }
            Ok(all)
        })
    }

    /// None if there is no such service.
    pub fn service_settings(&self, id: &str) -> Result<Option<ServiceSettings>, StoreError> {
        const FIND: &str = "SELECT settings_json FROM service WHERE id = ?1";
        let text: Option<String> = self.with(|connection| Ok(connection.query_row(FIND, [id], |row| row.get(0)).optional()?))?;
        // A new service has `{}`: every missing field counts as not set.
        text.map(|text| from_json(&text)).transpose()
    }

    pub fn save_service_settings(&self, id: &str, settings: &ServiceSettings) -> Result<bool, StoreError> {
        let text = json_of(settings)?;
        self.with(|connection| Ok(connection.execute("UPDATE service SET settings_json = ?2 WHERE id = ?1", [id, &text])? > 0))
    }
}

/// The same project gets the alias it had before. No other one ever gets it: what was recorded goes by the alias.
fn add_project(transaction: &Transaction<'_>, service_id: &str, project: &NewProject) -> Result<(), StoreError> {
    let provider = name_of(&project.provider)?;
    const AGAIN: &str = "UPDATE resource SET connection_id = ?4, name = ?5 WHERE service_id = ?1 AND provider = ?2 AND provider_id = ?3";
    if transaction.execute(AGAIN, params![service_id, provider, project.provider_id, project.connection_id, project.name])? > 0 {
        return Ok(());
    }
    transaction.execute(
        "INSERT INTO resource (id, service_id, connection_id, provider, alias, provider_id, name, region, organization)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            project.id,
            service_id,
            project.connection_id,
            provider,
            next_alias(transaction, service_id)?,
            project.provider_id,
            project.name,
            project.region,
            project.organization
        ],
    )?;
    Ok(())
}

fn next_alias(connection: &Connection, service_id: &str) -> Result<String, StoreError> {
    const HIGHEST: &str = "SELECT coalesce(max(CAST(substr(alias, 2) AS INTEGER)), 0) FROM resource WHERE service_id = ?1";
    let highest: i64 = connection.query_row(HIGHEST, [service_id], |row| row.get(0))?;
    Ok(format!("r{}", highest + 1))
}

fn connection_of(row: &Row<'_>) -> Result<StoredConnection, StoreError> {
    Ok(StoredConnection {
        id: row.get(0)?,
        provider: from_name(row.get(1)?)?,
        secret_ref: row.get(2)?,
        status: from_name(row.get(3)?)?,
        expires_ms: row.get(4)?,
        expiry_source: from_name(row.get(5)?)?,
        created_ms: row.get(6)?,
    })
}
