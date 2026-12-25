//! The text for an AI. Sending it (`ai_ask`) is stage 5 and stays unregistered until then.

use tauri::{AppHandle, Runtime, State};

use crate::ai::preview;
use crate::contracts::common::IsoTime;
use crate::contracts::ipc::{AiPreview, AppError, FindingRef};
use crate::state::AppState;
use crate::{demo, errors};

/// In characters, so that a Korean question may be as long as an English one
const LONGEST_QUESTION: usize = 4000;

/// The demo has made-up data and no logs, so there is nothing to mask yet. Real services need the masking of 05-security.md first.
#[tauri::command]
pub async fn ai_preview<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    service_id: String,
    finding_id: String,
    opened_at: IsoTime,
    question: Option<String>,
    log_sample_ids: Vec<u32>,
) -> Result<AiPreview, AppError> {
    if question.as_ref().is_some_and(|text| text.chars().count() > LONGEST_QUESTION) {
        return Err(errors::invalid_input());
    }
    let (finding, speech) = demo::finding(&app, &FindingRef { service_id, finding_id, opened_at }, state.settings_or_default().locale)?;
    if !log_sample_ids.is_empty() {
        return Err(errors::not_found());
    }
    Ok(AiPreview { preview_id: format!("demo:{}", finding.id), text: preview::write(&finding, question.as_deref(), &speech), masked: Vec::new() })
}
