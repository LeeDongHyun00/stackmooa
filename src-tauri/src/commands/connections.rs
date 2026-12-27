//! Keys: trying one out, keeping it, swapping it and taking it away. A key comes in once and never goes back out.

use secrecy::SecretString;
use tauri::{AppHandle, Runtime, State};

use crate::connect::{Connections, connections};
use crate::contracts::common::IsoTime;
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{AppError, Connection, ConnectionChanged, ConnectionCheck};
use crate::events;
use crate::state::{AppState, now_ms};

#[tauri::command]
pub async fn connection_check(
    state: State<'_, AppState>,
    connections: State<'_, Connections>,
    provider: Provider,
    token: String,
) -> Result<ConnectionCheck, AppError> {
    let token = SecretString::from(token);
    connections.check(&state.store()?, provider, token, now_ms()).await
}

#[tauri::command]
pub async fn connection_save<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    connections: State<'_, Connections>,
    check_id: String,
    expires_at: Option<IsoTime>,
) -> Result<Connection, AppError> {
    let saved = connections.save(&*state.store()?, &check_id, expires_at, now_ms()).await?;
    events::send(&app, &ConnectionChanged { provider: saved.provider, status: saved.status });
    Ok(saved)
}

#[tauri::command]
pub async fn connection_replace<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    connections: State<'_, Connections>,
    connection_id: String,
    check_id: String,
    expires_at: Option<IsoTime>,
) -> Result<Connection, AppError> {
    let saved = connections.replace(&*state.store()?, &connection_id, &check_id, expires_at, now_ms()).await?;
    events::send(&app, &ConnectionChanged { provider: saved.provider, status: saved.status });
    Ok(saved)
}

#[tauri::command]
pub async fn connection_list(state: State<'_, AppState>) -> Result<Vec<Connection>, AppError> {
    connections(&*state.store()?, now_ms())
}

#[tauri::command]
pub async fn connection_remove(state: State<'_, AppState>, connections: State<'_, Connections>, connection_id: String) -> Result<(), AppError> {
    connections.remove(&*state.store()?, &connection_id).await
}
