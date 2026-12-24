//! Demo playback. The scenes themselves live in `crate::demo`.
//!
//! Starting and stopping are not async on purpose: Tauri then runs them in the order the calls arrive, and a stop cannot end a newer demo.

use tauri::State;

use crate::contracts::ipc::{AppError, DemoAction, DemoState, DemoSummary};
use crate::home::Feed;
use crate::{demo, errors};

#[tauri::command]
pub async fn demo_list() -> Result<Vec<DemoSummary>, AppError> {
    demo::list()
}

#[tauri::command]
pub fn demo_start(feed: State<'_, Feed>, scenario_id: String, recording: bool) -> Result<DemoState, AppError> {
    if recording {
        return Err(errors::not_built("demo_start with recording"));
    }
    demo::start(&feed, &scenario_id)
}

#[tauri::command]
pub async fn demo_control(action: DemoAction) -> Result<DemoState, AppError> {
    let _ = action;
    Err(errors::not_built("demo_control"))
}

#[tauri::command]
pub fn demo_stop(feed: State<'_, Feed>) -> Result<(), AppError> {
    demo::stop(&feed);
    Ok(())
}
