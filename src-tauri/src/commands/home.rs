//! The home screen and the card of one place on it

use tauri::ipc::Channel;
use tauri::{AppHandle, Runtime, State};

use super::aside;
use crate::contracts::common::TargetId;
use crate::contracts::demo::DEMO_SERVICE_ID;
use crate::contracts::ipc::{AppError, HomeUpdate};
use crate::contracts::screen::TargetDetail;
use crate::home::Feed;
use crate::state::AppState;
use crate::{collect, demo};

/// Not async on purpose: Tauri then runs it in the order the calls arrive. The last window to subscribe wins, so two
/// quick calls (React's StrictMode, switching services) must not overtake each other.
///
/// The window also asks this way when something got lost, so the demo says again where it is.
#[tauri::command]
pub fn home_subscribe<R: Runtime>(app: AppHandle<R>, feed: State<'_, Feed>, service_id: String, updates: Channel<HomeUpdate>) -> Result<(), AppError> {
    feed.subscribe(&service_id, updates)?;
    demo::tell_again(&app, &service_id);
    Ok(())
}

#[tauri::command]
pub async fn target_detail<R: Runtime>(app: AppHandle<R>, state: State<'_, AppState>, service_id: String, target: TargetId) -> Result<TargetDetail, AppError> {
    if service_id == DEMO_SERVICE_ID {
        return demo::detail(&app, &service_id, &target);
    }
    let store = state.store()?;
    aside(move || collect::detail(&app, &store, &service_id, &target)).await
}
