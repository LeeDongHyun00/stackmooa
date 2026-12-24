//! ~/Library/LaunchAgents의 파일과 시스템 설정의 스위치를 읽는다. 적는 것은 플러그인이 한다.

use std::io::ErrorKind;
use std::path::Path;

use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSString, NSURL};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use tauri::{AppHandle, Manager, Runtime};

use super::{Registered, program_in_plist};

/// macOS는 로그아웃할 때 켜져 있던 앱을 다음 로그인 때 창과 함께 다시 켠다. 그러면 조용히 켜지지 않으므로 LaunchAgents에만 맡긴다.
pub fn leave_login_to_us() {
    if let Some(main) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main).disableRelaunchOnLogin();
    }
}

pub fn read<R: Runtime>(app: &AppHandle<R>, exe: &Path) -> Registered {
    let Ok(home) = app.path().home_dir() else { return Registered::Unreadable };
    let file = home.join("Library/LaunchAgents").join(format!("{}.plist", app.package_info().name));
    let plist = match std::fs::read_to_string(&file) {
        Ok(plist) => plist,
        Err(error) if error.kind() == ErrorKind::NotFound => return Registered::Missing,
        Err(_) => return Registered::Unreadable,
    };
    if is_turned_off(&file) {
        return Registered::TurnedOff;
    }
    match program_in_plist(&plist) {
        Some(program) if Path::new(&program) == exe => Registered::Here,
        Some(_) => Registered::Elsewhere,
        None => Registered::Unreadable,
    }
}

/// 시스템 설정의 "로그인 항목"에서 껐으면 참. 파일은 그대로 남아 있어 파일만 봐서는 모른다.
#[expect(unsafe_code, reason = "이 상태를 알려 주는 안전한 함수가 없다")]
fn is_turned_off(file: &Path) -> bool {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    // SAFETY: 클래스 메서드이고, url은 부르는 동안 살아 있는 올바른 파일 주소다. macOS 13부터 있고 이 앱의 최소 판이 13이다.
    let status = unsafe { SMAppService::statusForLegacyURL(&url) };
    status == SMAppServiceStatus::RequiresApproval
}
