//! The text for an AI. Sending it (`ai_ask`) is stage 5 and stays unregistered until then.

use crate::contracts::common::IsoTime;
use crate::contracts::ipc::{AiPreview, AppError};
use crate::errors;

#[tauri::command]
pub async fn ai_preview(
    service_id: String,
    finding_id: String,
    opened_at: IsoTime,
    question: Option<String>,
    log_sample_ids: Vec<u32>,
) -> Result<AiPreview, AppError> {
    let _ = (service_id, finding_id, opened_at, question, log_sample_ids);
    Err(errors::not_built("ai_preview"))
}
