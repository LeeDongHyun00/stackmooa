//! What the user says about one finding. Not async on purpose: two quick presses keep their order.

use tauri::{AppHandle, Runtime};

use crate::contracts::common::IsoTime;
use crate::contracts::ipc::{AppError, FindingRef};
use crate::contracts::screen::{Answer, Finding};
use crate::demo;

#[tauri::command]
pub fn finding_fold<R: Runtime>(app: AppHandle<R>, service_id: String, finding_id: String, opened_at: IsoTime, folded: bool) -> Result<Finding, AppError> {
    demo::fold(&app, &FindingRef { service_id, finding_id, opened_at }, folded)
}

#[tauri::command]
pub fn intent_answer<R: Runtime>(
    app: AppHandle<R>,
    service_id: String,
    finding_id: String,
    opened_at: IsoTime,
    subject_keys: Vec<String>,
    answer: Option<Answer>,
) -> Result<Finding, AppError> {
    demo::answer(&app, &FindingRef { service_id, finding_id, opened_at }, &subject_keys, answer)
}
