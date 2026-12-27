//! Keeping, swapping and removing a key. The vault always goes first, so that no key stays behind without an owner.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::timeout;

use super::projects::List;
use super::{Connections, locked};
use crate::contracts::common::IsoTime;
use crate::contracts::ipc::{AppError, Connection, ConnectionStatus, ErrorCode, ExpirySource};
use crate::errors;
use crate::secrets::{SecretError, Taken, Vault};
use crate::store::{Store, StoredConnection, iso, millis};

/// When a removed key is looked for once more. By then a vault that hung has answered or has stopped for good.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

type Expires = (Option<i64>, ExpirySource);

impl Connections {
    pub async fn save(&self, store: &Store, check_id: &str, chosen: Option<IsoTime>, now_ms: i64) -> Result<Connection, AppError> {
        let _turn = self.changing.lock().await;
        let taken = self.held.take(check_id, now_ms).map_err(while_saving)?;
        let checked = locked(&self.checked).get(check_id).cloned().ok_or_else(errors::not_found)?;
        let (expires_ms, expiry_source) = expires(checked.expires_ms, chosen, now_ms)?;
        let watched = watched(store)?;
        let same: Vec<StoredConnection> = store.connections()?.into_iter().filter(|one| one.provider == taken.provider()).collect();
        if same.iter().any(|one| watched.iter().any(|(connection, _)| *connection == one.id)) {
            return Err(errors::say(ErrorCode::InvalidInput, "connect.already_connected", false));
        }
        let vault = self.vault()?;
        // The last moment at which an empty vault shows that nothing in it is from another file
        if let Err(error) = self.belongs(store, &vault).await {
            log::warn!("whether the vault belongs to this file is not known: {error}");
        }
        let secret_ref = self.put(&vault, &taken).await?;
        let new = StoredConnection {
            id: checked.connection_id,
            provider: taken.provider(),
            secret_ref,
            status: ConnectionStatus::Ok,
            expires_ms,
            expiry_source,
            created_ms: now_ms,
        };
        if let Err(error) = store.add_connection(&new, &visible(&checked.list)) {
            self.take_back(&vault, &new.secret_ref).await;
            return Err(error.into());
        }
        taken.saved();
        locked(&self.checked).remove(check_id);
        locked(&self.lists).insert(new.id.clone(), checked.list);
        self.note_permissions(store, &new.id, new.provider, now_ms);
        // Somebody began anew. The key that no project uses would only lie there.
        for old in same {
            if let Err(error) = self.forget(store, &old).await {
                log::warn!("a connection that nobody uses stays for now: {}", error.message.key);
            }
        }
        shown(store, &new.id, now_ms)
    }

    /// Everything else stays as it is. If anything goes wrong, the old key stays in use.
    pub async fn replace(&self, store: &Store, id: &str, check_id: &str, chosen: Option<IsoTime>, now_ms: i64) -> Result<Connection, AppError> {
        let _turn = self.changing.lock().await;
        let old = connection(store, id)?;
        let taken = self.held.take(check_id, now_ms).map_err(while_saving)?;
        if taken.provider() != old.provider {
            return Err(errors::say(ErrorCode::WrongProvider, "error.wrong_provider", false));
        }
        let checked = locked(&self.checked).get(check_id).cloned().ok_or_else(errors::not_found)?;
        let sees = |provider_id: &str| checked.list.projects.iter().any(|project| project.provider_id == provider_id);
        if watched(store)?.iter().any(|(connection, provider_id)| connection == id && !sees(provider_id)) {
            // With half a list nobody knows whether the project is there.
            let (code, key) = if checked.list.is_complete {
                (ErrorCode::ProjectNotVisible, "error.project_not_visible")
            } else {
                (ErrorCode::ReadFailed, "connect.list_not_whole")
            };
            return Err(errors::say(code, key, false));
        }
        let expires = expires(checked.expires_ms, chosen, now_ms)?;
        let vault = self.vault()?;
        let secret_ref = self.put(&vault, &taken).await?;
        let changed = store.change_secret(id, &secret_ref, expires, &visible(&checked.list), now_ms).map_err(AppError::from);
        if let Err(error) = changed.and_then(|is_there| if is_there { Ok(()) } else { Err(errors::not_found()) }) {
            self.take_back(&vault, &secret_ref).await;
            return Err(error);
        }
        taken.saved();
        locked(&self.checked).remove(check_id);
        locked(&self.lists).insert(id.to_owned(), checked.list);
        self.note_permissions(store, id, old.provider, now_ms);
        self.take_back(&vault, &old.secret_ref).await;
        shown(store, id, now_ms)
    }

    pub async fn remove(&self, store: &Store, id: &str) -> Result<(), AppError> {
        let _turn = self.changing.lock().await;
        let connection = connection(store, id)?;
        self.forget(store, &connection).await
    }

    /// Every key first, then everything that was recorded. Stopped halfway, it can be done again.
    pub async fn remove_service(&self, store: &Arc<Store>, service_id: &str) -> Result<(), AppError> {
        let _turn = self.changing.lock().await;
        if store.service()?.is_none_or(|service| service.id != service_id) {
            return Err(errors::not_found());
        }
        for connection in store.connections()? {
            self.forget(store, &connection).await?;
        }
        let (store, id) = (Arc::clone(store), service_id.to_owned());
        let removed = tauri::async_runtime::spawn_blocking(move || store.remove_service(&id)).await;
        removed.map_err(super::broken)??;
        Ok(())
    }

    /// The caller holds `changing`. If the vault can't be used, the row stays, and with it the way to try again.
    async fn forget(&self, store: &Store, connection: &StoredConnection) -> Result<(), AppError> {
        let vault = self.vault()?;
        self.within_time(vault.remove(&connection.secret_ref)).await?;
        look_again(vault, connection.secret_ref.clone());
        store.remove_connection(&connection.id)?;
        locked(&self.lists).remove(&connection.id);
        Ok(())
    }

    async fn put(&self, vault: &Vault, taken: &Taken<'_>) -> Result<String, AppError> {
        // Whoever stops waiting gets no entry: the vault takes one back whose name nobody heard.
        Ok(self.within_time(vault.save(taken.provider().into(), taken.secret())).await?)
    }

    /// An entry without a row. What can't be removed now goes at the next start.
    async fn take_back(&self, vault: &Arc<Vault>, name: &str) {
        if let Err(error) = self.within_time(vault.remove(name)).await {
            log::warn!("a key that is no longer used stays until the next start: {error}");
        }
        look_again(Arc::clone(vault), name.to_owned());
    }

    pub(super) async fn within_time<T>(&self, work: impl Future<Output = Result<T, SecretError>>) -> Result<T, SecretError> {
        let slow = || SecretError::Unavailable("it did not answer in time".to_owned());
        timeout(self.times.vault, work).await.unwrap_or_else(|_| Err(slow()))
    }
}

/// Windows can report a success and forget it. A second look costs nothing: an entry that is gone is no error.
fn look_again(vault: Arc<Vault>, name: String) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(LOOK_AGAIN).await;
        if let Err(error) = vault.remove(&name).await {
            log::error!("a removed key may still be in the vault: {error}");
        }
    });
}

/// Two presses are no fault of the app, so they get words of their own.
fn while_saving(error: SecretError) -> AppError {
    match error {
        SecretError::BeingSaved => errors::say(ErrorCode::InvalidInput, "connect.being_saved", true),
        SecretError::Saved => errors::say(ErrorCode::InvalidInput, "connect.saved_already", false),
        other => other.into(),
    }
}

/// What the provider said counts more than what a person remembers.
fn expires(told_ms: Option<i64>, chosen: Option<IsoTime>, now_ms: i64) -> Result<Expires, AppError> {
    if told_ms.is_some() {
        return Ok((told_ms, ExpirySource::Provider));
    }
    let Some(chosen) = chosen else { return Ok((None, ExpirySource::Unknown)) };
    let chosen_ms = millis(&chosen).filter(|at| *at > now_ms).ok_or_else(errors::invalid_input)?;
    Ok((Some(chosen_ms), ExpirySource::User))
}

fn connection(store: &Store, id: &str) -> Result<StoredConnection, AppError> {
    store.connections()?.into_iter().find(|one| one.id == id).ok_or_else(errors::not_found)
}

fn visible(list: &List) -> Vec<&str> {
    list.projects.iter().map(|project| project.provider_id.as_str()).collect()
}

/// The connection and the provider's id of every project that is watched now
fn watched(store: &Store) -> Result<Vec<(String, String)>, AppError> {
    let Some(service) = store.service()? else { return Ok(Vec::new()) };
    Ok(store.projects(&service.id)?.into_iter().filter_map(|project| Some((project.connection_id?, project.provider_id))).collect())
}

pub fn list(store: &Store, now_ms: i64) -> Result<Vec<Connection>, AppError> {
    let watched = watched(store)?;
    let show = |one: StoredConnection| {
        let is_over = one.status == ConnectionStatus::Ok && one.expires_ms.is_some_and(|at| at <= now_ms);
        Ok(Connection {
            project_count: u32::try_from(watched.iter().filter(|(connection, _)| *connection == one.id).count()).unwrap_or(u32::MAX),
            id: one.id,
            provider: one.provider,
            status: if is_over { ConnectionStatus::Expired } else { one.status },
            created_at: iso(one.created_ms)?,
            expires_at: one.expires_ms.map(iso).transpose()?,
            expiry_source: one.expiry_source,
        })
    };
    store.connections()?.into_iter().map(show).collect()
}

fn shown(store: &Store, id: &str, now_ms: i64) -> Result<Connection, AppError> {
    list(store, now_ms)?.into_iter().find(|one| one.id == id).ok_or_else(errors::not_found)
}
