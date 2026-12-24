//! The home screen and the card of one place on it

use tauri::ipc::Channel;
use tauri::{AppHandle, Runtime, State};

use crate::contracts::common::TargetId;
use crate::contracts::ipc::AppError;
use crate::contracts::screen::{HomeSnapshot, TargetDetail};
use crate::demo;
use crate::home::Feed;

/// Not async on purpose: Tauri then runs it in the order the calls arrive. The last window to subscribe wins, so two
/// quick calls (React's StrictMode, switching services) must not overtake each other.
#[tauri::command]
pub fn home_subscribe(feed: State<'_, Feed>, service_id: String, updates: Channel<HomeSnapshot>) -> Result<(), AppError> {
    feed.subscribe(&service_id, updates)
}

/// The demo is the only service there is so far. Every other ID is not found.
#[tauri::command]
pub async fn target_detail<R: Runtime>(app: AppHandle<R>, service_id: String, target: TargetId) -> Result<TargetDetail, AppError> {
    demo::detail(&app, &service_id, &target)
}
