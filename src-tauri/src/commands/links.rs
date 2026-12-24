//! Links that open in the default browser

use crate::contracts::ipc::AppError;
use crate::errors;

/// Opens nothing yet. The allow list of 05-security.md chapter 5 comes with the opening itself.
#[tauri::command]
pub async fn link_open(url: String) -> Result<(), AppError> {
    let _ = url;
    Err(errors::not_built("link_open"))
}
