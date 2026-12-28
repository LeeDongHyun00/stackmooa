//! What the app can watch with these keys, and what it does not watch at all

use tauri::{AppHandle, Runtime, State};

use crate::collect::RightNow;
use crate::connect::{Connections, blind_spots, coverage_rows};
use crate::contracts::common::{ItemId, StatusReason};
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{AppError, BlindSpot, ConnectionChanged, ConnectionStatus};
use crate::contracts::screen::CoverageRow;
use crate::events;
use crate::state::AppState;

#[tauri::command]
pub async fn coverage_list(state: State<'_, AppState>, right_now: State<'_, RightNow>, service_id: String) -> Result<Vec<CoverageRow>, AppError> {
    coverage_rows(&*state.store()?, &service_id, right_now.time_ms())
}

#[tauri::command]
pub async fn coverage_recheck<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    connections: State<'_, Connections>,
    right_now: State<'_, RightNow>,
    service_id: String,
    item_ids: Vec<ItemId>,
) -> Result<Vec<CoverageRow>, AppError> {
    let rows = connections.recheck(&state.store()?, &service_id, &item_ids, right_now.time_ms()).await;
    if rows.as_ref().is_err_and(|error| error.reason == Some(StatusReason::TokenInvalid)) {
        events::send(&app, &ConnectionChanged { provider: Provider::Supabase, status: ConnectionStatus::Invalid });
    }
    rows
}

#[tauri::command]
pub async fn blind_spot_list() -> Result<Vec<BlindSpot>, AppError> {
    blind_spots()
}
