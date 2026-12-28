//! The text for an AI. Sending it (`ai_ask`) is stage 5 and stays unregistered until then.

use tauri::{AppHandle, Manager, Runtime, State};

use crate::ai::preview::{self, Written};
use crate::contracts::common::IsoTime;
use crate::contracts::demo::DEMO_SERVICE_ID;
use crate::contracts::ipc::{AiPreview, AppError, FindingRef};
use crate::home::Feed;
use crate::redact::KnownProject;
use crate::state::AppState;
use crate::texts::Speech;
use crate::{demo, errors};

/// In characters, so that a Korean question may be as long as an English one
const LONGEST_QUESTION: usize = 4000;

/// The problem as the window shows it, written down for an AI. Everything in it is masked, the question too. Nothing is sent here.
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
    if !log_sample_ids.is_empty() {
        return Err(errors::not_found());
    }
    let which = FindingRef { service_id, finding_id, opened_at };
    let locale = state.settings_or_default().locale;
    let (id, Written { text, masked }) = if which.service_id == DEMO_SERVICE_ID {
        let (finding, speech) = demo::finding(&app, &which, locale)?;
        (format!("demo:{}", finding.id), preview::write(&finding, question.as_deref(), &speech, &[]))
    } else {
        let (finding, screen) = app.state::<Feed>().finding(&which).ok_or_else(errors::not_found)?;
        // Without the list of projects their IDs could stay in the text, so then there is none.
        let projects = state.store()?.projects(&which.service_id)?;
        let known: Vec<_> = projects.iter().map(|one| KnownProject { provider_id: &one.provider_id, alias: &one.alias }).collect();
        let named = screen.groups.iter().map(|one| (one.id.0.as_str(), &one.label)).chain(screen.nodes.iter().map(|one| (one.id.0.as_str(), &one.label)));
        (format!("own:{}", finding.id), preview::write(&finding, question.as_deref(), &Speech::new(locale, named), &known))
    };
    Ok(AiPreview { preview_id: id, text, masked })
}
