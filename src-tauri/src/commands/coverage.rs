//! What the app can watch with these keys, and what it does not watch at all

use tauri::State;

use crate::connect::{Connections, blind_spots, coverage_rows};
use crate::contracts::common::ItemId;
use crate::contracts::ipc::{AppError, BlindSpot};
use crate::contracts::screen::CoverageRow;
use crate::state::{AppState, now_ms};

#[tauri::command]
pub async fn coverage_list(state: State<'_, AppState>, service_id: String) -> Result<Vec<CoverageRow>, AppError> {
    coverage_rows(&*state.store()?, &service_id, now_ms())
}

#[tauri::command]
pub async fn coverage_recheck(
    state: State<'_, AppState>,
    connections: State<'_, Connections>,
    service_id: String,
    item_ids: Vec<ItemId>,
) -> Result<Vec<CoverageRow>, AppError> {
    connections.recheck(&state.store()?, &service_id, &item_ids, now_ms()).await
}

#[tauri::command]
pub async fn blind_spot_list() -> Result<Vec<BlindSpot>, AppError> {
    blind_spots()
}
