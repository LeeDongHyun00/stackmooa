//! 새 판을 확인하고 설치한다.

use tauri::{AppHandle, Runtime};

use crate::contracts::ipc::{AppError, UpdateInfo};
use crate::updates;

#[tauri::command]
pub async fn update_check<R: Runtime>(app: AppHandle<R>) -> Result<Option<UpdateInfo>, AppError> {
    updates::check(&app).await
}

#[tauri::command]
pub async fn update_install<R: Runtime>(app: AppHandle<R>) -> Result<(), AppError> {
    updates::install(&app)
}
