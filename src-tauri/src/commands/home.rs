//! The home screen and the card of one place on it

use tauri::State;
use tauri::ipc::Channel;

use crate::contracts::common::TargetId;
use crate::contracts::ipc::AppError;
use crate::contracts::screen::{HomeSnapshot, TargetDetail};
use crate::errors;
use crate::home::Feed;

/// Not async on purpose: Tauri then runs it in the order the calls arrive. The last window to subscribe wins, so two
/// quick calls (React's StrictMode, switching services) must not overtake each other.
#[tauri::command]
pub fn home_subscribe(feed: State<'_, Feed>, service_id: String, updates: Channel<HomeSnapshot>) -> Result<(), AppError> {
    if feed.subscribe(&service_id, updates) { Ok(()) } else { Err(errors::not_found()) }
}

#[tauri::command]
pub async fn target_detail(service_id: String, target: TargetId) -> Result<TargetDetail, AppError> {
    let _ = (service_id, target);
    Err(errors::not_built("target_detail"))
}
