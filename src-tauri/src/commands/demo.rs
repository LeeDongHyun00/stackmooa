//! Demo playback. The scenes themselves live in `crate::demo`.
//!
//! Starting, playing and stopping are not async on purpose: Tauri then runs them in the order the window asked.

use tauri::AppHandle;

use crate::contracts::ipc::{AppError, DemoAction, DemoState, DemoSummary};
use crate::{demo, window};

#[tauri::command]
pub async fn demo_list() -> Result<Vec<DemoSummary>, AppError> {
    demo::list()
}

/// `recording` gives the window the size the scene asks for. A scene that asks for none leaves the window alone.
#[tauri::command]
pub fn demo_start(app: AppHandle, scenario_id: String, recording: bool) -> Result<DemoState, AppError> {
    let started = demo::start(&app, &scenario_id)?;
    match started.recording.filter(|_| recording) {
        Some(size) => window::start_recording(&app, &size),
        None => window::end_recording(&app),
    }
    Ok(started.state)
}

#[tauri::command]
pub fn demo_control(app: AppHandle, action: DemoAction) -> Result<DemoState, AppError> {
    demo::control(&app, action)
}

#[tauri::command]
pub fn demo_stop(app: AppHandle) -> Result<(), AppError> {
    demo::stop(&app);
    window::end_recording(&app);
    Ok(())
}
