//! 안의 오류를 화면에 보일 오류로 바꾼다. 경로나 DB의 오류 글은 화면에 보내지 않는다.

use crate::contracts::common::Message;
use crate::contracts::ipc::{AppError, ErrorCode};
use crate::store::StoreError;

/// 오류와 그 까닭을 이어 적는다. 화면이 아니라 앱 로그에만 쓴다.
pub fn reason(error: &dyn std::error::Error) -> String {
    std::iter::successors(Some(error), |error| error.source()).map(ToString::to_string).collect::<Vec<_>>().join(": ")
}

/// An error with words of its own, for a place that knows more than the code
pub fn say(code: ErrorCode, key: &str, retryable: bool) -> AppError {
    app_error(code, key, retryable)
}

fn app_error(code: ErrorCode, key: &str, retryable: bool) -> AppError {
    AppError { code, message: Message::new(key), retryable, reason: None }
}

pub fn internal() -> AppError {
    app_error(ErrorCode::Internal, "error.internal", true)
}

pub fn not_found() -> AppError {
    app_error(ErrorCode::NotFound, "error.not_found", false)
}

pub fn invalid_input() -> AppError {
    app_error(ErrorCode::InvalidInput, "error.invalid_input", false)
}

/// dmg처럼 다음에는 없을 자리에서 켰다.
pub fn autostart_not_lasting() -> AppError {
    app_error(ErrorCode::InvalidInput, "settings.autostart_not_lasting", false)
}

pub fn autostart_turned_off() -> AppError {
    app_error(ErrorCode::InvalidInput, "settings.autostart_turned_off", false)
}

/// 서버가 거둬들여 버린 뒤에 누른 것이다.
pub fn nothing_to_install() -> AppError {
    app_error(ErrorCode::NotFound, "update.nothing_to_install", false)
}

pub fn already_installing() -> AppError {
    app_error(ErrorCode::InvalidInput, "update.installing", false)
}

impl From<StoreError> for AppError {
    fn from(error: StoreError) -> Self {
        // 화면은 까닭을 듣지 못하므로 여기서 적는다. 이 글에는 경로도 저장한 값도 없다.
        log::warn!("{error}");
        match error {
            StoreError::Corrupt(_) => app_error(ErrorCode::StorageCorrupt, "error.storage_corrupt", true),
            StoreError::Full => app_error(ErrorCode::StorageFull, "error.storage_full", true),
            StoreError::Newer { .. } => app_error(ErrorCode::StorageNewer, "error.storage_newer", false),
            StoreError::BackupMismatch | StoreError::Io(_) | StoreError::Unread(_) | StoreError::Other(_) => internal(),
        }
    }
}

impl From<tauri_plugin_updater::Error> for AppError {
    fn from(error: tauri_plugin_updater::Error) -> Self {
        use tauri_plugin_updater::Error;
        match error {
            Error::EmptyEndpoints => app_error(ErrorCode::NotFound, "update.not_set_up", false),
            // 인터넷이 끊긴 것인지 업데이트 서버만 답하지 않는 것인지 여기서는 가를 수 없다.
            // 받다가 시간이 다 된 것(is_request가 아니다)은 연결은 된 것이라 아래로 간다.
            Error::Reqwest(problem) if problem.is_connect() || problem.is_timeout() && problem.is_request() => {
                app_error(ErrorCode::NetworkDown, "error.update_server_unreachable", true)
            }
            // 답은 왔는데 쓸 수 없다. 사용자의 인터넷 탓이 아니다.
            Error::Reqwest(_) | Error::Network(_) | Error::ReleaseNotFound | Error::Serialization(_) | Error::TargetNotFound(_) | Error::TargetsNotFound(_) => {
                app_error(ErrorCode::UpdateUnavailable, "error.update_unavailable", true)
            }
            Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_) | Error::MissingSignedVersion | Error::SignedVersionMismatch { .. } => {
                app_error(ErrorCode::UpdateUnavailable, "error.update_not_verified", true)
            }
            _ => internal(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_paths_and_database_text_out_of_the_screen() {
        let error = AppError::from(StoreError::Other("C:\\Users\\someone\\a.db".to_owned()));
        assert_eq!(error.code, ErrorCode::Internal);
        assert!(!serde_json::to_string(&error).unwrap().contains("someone"));
    }

    #[test]
    fn the_app_log_hears_the_cause_of_a_storage_problem() {
        use crate::testing::logged;
        let causes = [(StoreError::Corrupt("page 7".to_owned()), "page 7"), (StoreError::Io("disk I/O error".to_owned()), "disk I/O error")];
        for (error, cause) in causes {
            let lines = logged(|| drop(AppError::from(error)));
            assert!(lines.len() == 1 && lines[0].contains(cause), "{lines:?}");
        }
    }

    #[test]
    fn tells_storage_problems_apart() {
        assert_eq!(AppError::from(StoreError::Full).code, ErrorCode::StorageFull);
        let newer = AppError::from(StoreError::Newer { found: 9, known: 1 });
        assert_eq!((newer.code, newer.retryable), (ErrorCode::StorageNewer, false));
    }

    #[test]
    fn says_when_a_file_is_not_signed_for_this_version() {
        use tauri_plugin_updater::Error;
        let mismatch = Error::SignedVersionMismatch { signed: "0.0.1".to_owned(), announced: "0.0.2".to_owned() };
        for error in [mismatch, Error::MissingSignedVersion, Error::SignatureUtf8("?".to_owned())] {
            assert_eq!(AppError::from(error).message.key, "error.update_not_verified");
        }
    }

    #[test]
    fn says_when_updates_are_not_set_up() {
        let error = AppError::from(tauri_plugin_updater::Error::EmptyEndpoints);
        assert_eq!(error.message.key, "update.not_set_up");
        assert!(!error.retryable);
    }
}
