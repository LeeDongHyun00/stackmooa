//! What people did with the service today

use tauri::State;

use crate::collect::{RightNow, life};
use crate::contracts::ipc::{AppError, SignsOfLife};
use crate::state::AppState;

#[tauri::command]
pub async fn life_today(state: State<'_, AppState>, right_now: State<'_, RightNow>, service_id: String) -> Result<Option<SignsOfLife>, AppError> {
    let (now_ms, day_start) = right_now.today();
    life::today(&*state.store()?, &service_id, now_ms, day_start)
}
