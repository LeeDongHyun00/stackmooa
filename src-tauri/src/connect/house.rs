//! What has to happen without anybody asking: keys nobody saved go, and entries of the vault without a row go

use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};

use super::{Connections, locked};
use crate::secrets::{Cleanup, SecretError, Vault};
use crate::state::{AppState, now_ms};
use crate::store::{SecretRefs, Store, StoreError, Stored};

/// The limits want a look at the clock every few seconds.
const EVERY: Duration = Duration::from_secs(5);
/// Set once this data file and the vault belong together. Without it the names in the file say nothing about the vault: it may be
/// a new file after the old one was lost, and the old one may come back.
const BELONGS: &str = "secrets.belong_to_this_file";

/// Runs as long as the app.
pub async fn keep_house<R: Runtime>(app: AppHandle<R>) {
    let connections = app.state::<Connections>();
    match app.state::<AppState>().store() {
        Ok(store) => connections.clean(&store).await,
        Err(_) => log::warn!("the vault is not cleaned up: the data can't be opened"),
    }
    loop {
        tokio::time::sleep(EVERY).await;
        connections.tick(now_ms());
    }
}

impl Connections {
    pub(super) fn tick(&self, now_ms: i64) {
        self.held.drop_expired(now_ms);
        locked(&self.checked).retain(|check_id, _| self.held.is_waiting(check_id));
        if let Some(way) = &*locked(&self.way_out) {
            way.gate.check_clock();
        }
    }

    /// Removes what an earlier run left behind in the vault. Without a list that can be trusted nothing goes.
    pub(super) async fn clean(&self, store: &Arc<Store>) {
        let _turn = self.changing.lock().await;
        match self.try_to_clean(store).await {
            Ok(Cleanup::Done { removed: 0, failed: 0 } | Cleanup::ListUnknown) => {}
            Ok(Cleanup::Done { removed, failed }) => log::info!("keys without a connection: {removed} removed, {failed} still there"),
            Err(error) => log::warn!("the vault could not be cleaned up: {error}"),
        }
    }

    async fn try_to_clean(&self, store: &Store) -> Result<Cleanup, SecretError> {
        let vault = self.vault()?;
        let belongs = self.belongs(store, &vault).await?;
        let in_use = match store.secret_refs().map_err(unread)? {
            SecretRefs::Known(names) if belongs => Some(names),
            _ => None,
        };
        self.within_time(vault.remove_leftovers(in_use)).await
    }

    /// Whether everything in the vault was put there while this file was in use. An empty vault begins that.
    pub(super) async fn belongs(&self, store: &Store, vault: &Vault) -> Result<bool, SecretError> {
        if matches!(store.stored(BELONGS).map_err(unread)?, Stored::Value(true)) {
            return Ok(true);
        }
        let is_empty = self.within_time(vault.list()).await?.is_empty();
        if is_empty {
            store.save_setting(BELONGS, &true).map_err(unread)?;
        }
        Ok(is_empty)
    }
}

fn unread(error: StoreError) -> SecretError {
    log::warn!("{error}");
    SecretError::Internal("the names in use can't be read")
}
