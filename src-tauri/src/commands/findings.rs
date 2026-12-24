//! What the user says about one finding

use crate::contracts::common::IsoTime;
use crate::contracts::ipc::AppError;
use crate::contracts::screen::{Answer, Finding};
use crate::errors;

#[tauri::command]
pub async fn finding_fold(service_id: String, finding_id: String, opened_at: IsoTime, folded: bool) -> Result<Finding, AppError> {
    let _ = (service_id, finding_id, opened_at, folded);
    Err(errors::not_built("finding_fold"))
}

#[tauri::command]
pub async fn intent_answer(
    service_id: String,
    finding_id: String,
    opened_at: IsoTime,
    subject_keys: Vec<String>,
    answer: Option<Answer>,
) -> Result<Finding, AppError> {
    let _ = (service_id, finding_id, opened_at, subject_keys, answer);
    Err(errors::not_built("intent_answer"))
}
