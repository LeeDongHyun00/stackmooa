//! 새 판을 확인하고 설치한다.

use tauri::AppHandle;

use crate::contracts::ipc::{AppError, UpdateInfo};
use crate::updates;

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<UpdateInfo>, AppError> {
    updates::check(&app).await
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), AppError> {
    updates::install(&app)
}
