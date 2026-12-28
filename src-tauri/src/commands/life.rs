//! What people did with the service today

use tauri::State;

use crate::collect::life;
use crate::contracts::ipc::{AppError, SignsOfLife};
use crate::state::{AppState, now_ms};

#[tauri::command]
pub async fn life_today(state: State<'_, AppState>, service_id: String) -> Result<Option<SignsOfLife>, AppError> {
    let now = now_ms();
    life::today(&*state.store()?, &service_id, now, life::day_start(now))
}
