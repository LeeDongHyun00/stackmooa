//! What the user says about one finding. Not async on purpose: two quick presses keep their order. The own service is judged again
//! after each press. That may take 50 ms (rules/measure.rs), and nobody presses often.

use tauri::{AppHandle, Runtime, State};

use crate::contracts::common::IsoTime;
use crate::contracts::demo::DEMO_SERVICE_ID;
use crate::contracts::ipc::{AppError, FindingRef};
use crate::contracts::screen::{Answer, Finding};
use crate::state::AppState;
use crate::{collect, demo};

#[tauri::command]
pub fn finding_fold<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    service_id: String,
    finding_id: String,
    opened_at: IsoTime,
    folded: bool,
) -> Result<Finding, AppError> {
    let which = FindingRef { service_id, finding_id, opened_at };
    if which.service_id == DEMO_SERVICE_ID {
        return demo::fold(&app, &which, folded);
    }
    collect::fold(&app, &*state.store()?, &which, folded)
}

#[tauri::command]
pub fn intent_answer<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    service_id: String,
    finding_id: String,
    opened_at: IsoTime,
    subject_keys: Vec<String>,
    answer: Option<Answer>,
) -> Result<Finding, AppError> {
    let which = FindingRef { service_id, finding_id, opened_at };
    if which.service_id == DEMO_SERVICE_ID {
        return demo::answer(&app, &which, &subject_keys, answer);
    }
    collect::answer(&app, &*state.store()?, &which, &subject_keys, answer)
}
