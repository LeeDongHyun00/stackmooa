//! 창이 부르는 명령. 계약은 contracts/commands.rs의 표에 있다. 명령은 기능마다 파일 하나에 두고, 타입은 `crate::`로만 들여온다(contract.rs가 읽는다).

pub mod ai;
pub mod connections;
pub mod coverage;
pub mod demo;
pub mod findings;
pub mod home;
pub mod life;
pub mod links;
pub mod services;
pub mod settings;
pub mod start;
pub mod updates;

#[cfg(test)]
mod contract;

use crate::contracts::ipc::AppError;
use crate::errors;

/// For work that reads much from the records: neither the window nor the network waits for it.
async fn aside<T: Send + 'static>(work: impl FnOnce() -> Result<T, AppError> + Send + 'static) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(work).await.unwrap_or_else(|error| {
        log::error!("a command broke off: {error}");
        Err(errors::internal())
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::Value;

    use crate::COMMAND_NAMES;

    /// 창의 권한이 우리 명령과 이벤트 듣기, 창 버튼이 쓰는 것뿐인지 본다. 묶음 권한이 끼어들면 떨어진다.
    #[test]
    fn the_window_may_call_only_our_commands_listen_and_control_itself() {
        let file: Value = serde_json::from_str(include_str!("../../capabilities/main.json")).unwrap();
        let given: BTreeSet<String> = file["permissions"].as_array().unwrap().iter().map(|one| one.as_str().unwrap().to_owned()).collect();
        let ours = COMMAND_NAMES.iter().map(|name| format!("allow-{}", name.replace('_', "-")));
        let events = ["listen", "unlisten"].map(|name| format!("core:event:allow-{name}"));
        // 자기 창을 끌고, 줄이고, 키우고, 닫는 것까지만이다. 크기나 자리, 제목을 마음대로 바꾸지는 못한다.
        let controls = ["close", "internal-toggle-maximize", "is-maximized", "minimize", "start-dragging", "toggle-maximize"]
            .map(|name| format!("core:window:allow-{name}"));
        let wanted: BTreeSet<String> = ours.chain(events).chain(controls).collect();
        assert_eq!(given, wanted);
        assert_eq!(file["windows"], serde_json::json!(["main"]));
        assert!(file.get("remote").is_none(), "원격 주소에 IPC를 열지 않는다");
    }

    /// 로컬 주소를 허용하는 설정은 시험판에만 둔다.
    #[test]
    fn the_release_config_keeps_updates_and_the_window_closed() {
        let config: Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        for other in ["windows", "macos"] {
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tauri.{other}.conf.json"));
            assert!(!file.exists(), "운영체제별 설정은 이 검사를 비켜 간다: {}", file.display());
        }
        let updater = &config["plugins"]["updater"];
        let names = updater.as_object().unwrap().keys();
        assert!(names.into_iter().all(|name| !name.to_lowercase().contains("dangerous")));
        assert!(updater["endpoints"].as_array().unwrap().iter().all(|one| one.as_str().unwrap().starts_with("https://")));
        assert_eq!(updater["requireSignedVersion"], true);
        let release: Value = serde_json::from_str(include_str!("../../tauri.release.conf.json")).unwrap();
        assert_eq!(release["bundle"], serde_json::json!({ "createUpdaterArtifacts": true }));
        assert_eq!(release.as_object().unwrap().len(), 2, "배포할 때 덮어쓰는 것은 bundle뿐이다");
        assert!(config["bundle"]["resources"].to_string().contains("WantedSans-OFL.txt"), "글꼴의 라이선스 글을 함께 넣는다");
        assert_eq!(config["app"]["withGlobalTauri"], false);
        let csp = config["app"]["security"]["csp"].to_string();
        assert!(csp.contains("'none'") && !csp.contains("unsafe") && !csp.contains("https:"));
    }
}
