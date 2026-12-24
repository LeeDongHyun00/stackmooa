//! Links that open in the default browser

use crate::contracts::ipc::AppError;
use crate::link;

#[tauri::command]
pub async fn link_open(url: String) -> Result<(), AppError> {
    link::open(&url)
}
