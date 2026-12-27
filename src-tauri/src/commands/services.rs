//! The service: which projects belong to it, and what the person set for it

use tauri::State;

use crate::connect::{Connections, get_settings, set_settings};
use crate::contracts::ipc::{AppError, ServiceCandidates, ServiceSettings, ServiceSettingsChange, ServiceSummary};
use crate::home::Feed;
use crate::state::{AppState, now_ms};

#[tauri::command]
pub async fn service_candidates(state: State<'_, AppState>, connections: State<'_, Connections>) -> Result<ServiceCandidates, AppError> {
    connections.candidates(&state.store()?, now_ms()).await
}

#[tauri::command]
pub async fn service_create(
    state: State<'_, AppState>,
    connections: State<'_, Connections>,
    name: String,
    vercel: Option<String>,
    supabase: Option<String>,
) -> Result<ServiceSummary, AppError> {
    connections.create(&*state.store()?, &name, vercel.as_deref(), supabase.as_deref(), now_ms()).await
}

#[tauri::command]
pub async fn service_add(
    state: State<'_, AppState>,
    connections: State<'_, Connections>,
    service_id: String,
    choice_id: String,
) -> Result<ServiceSummary, AppError> {
    connections.add(&*state.store()?, &service_id, &choice_id, now_ms()).await
}

/// The window asks the person before. Here nothing asks again.
#[tauri::command]
pub async fn service_remove(
    state: State<'_, AppState>,
    connections: State<'_, Connections>,
    feed: State<'_, Feed>,
    service_id: String,
) -> Result<(), AppError> {
    connections.remove_service(&state.store()?, &service_id).await?;
    feed.forget(&service_id);
    Ok(())
}

#[tauri::command]
pub async fn service_settings_get(state: State<'_, AppState>, service_id: String) -> Result<ServiceSettings, AppError> {
    get_settings(&*state.store()?, &service_id)
}

#[tauri::command]
pub async fn service_settings_set(state: State<'_, AppState>, service_id: String, change: ServiceSettingsChange) -> Result<ServiceSettings, AppError> {
    set_settings(&*state.store()?, &service_id, change)
}
