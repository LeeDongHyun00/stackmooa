//! 로그인할 때 켜기(D-2). 저장된 뜻이 켜기면 켤 때마다 운영체제에 적힌 것을 보고 맞춘다.
//! 앱, 작업 관리자, 시스템 설정에서 끈 것은 되살리지 않는다. 플러그인의 is_enabled는 "없음"과 "꺼 둠"을 가르지 않아 직접 본다.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use std::path::Path;

use tauri::{AppHandle, Runtime};
use tauri_plugin_autostart::ManagerExt;

use crate::contracts::ipc::AppError;
use crate::errors;
#[cfg(target_os = "macos")]
pub use macos::leave_login_to_us;
#[cfg(target_os = "macos")]
use macos::read;
#[cfg(windows)]
use windows::read;

const UNREADABLE: &str = "자동 실행이 켜져 있는지 읽지 못했다";

/// 운영체제에 적힌 것
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registered {
    Missing,
    Here,
    /// 옮기기 전의 자리처럼 다른 파일을 가리킨다.
    Elsewhere,
    /// 작업 관리자나 시스템 설정에서 껐다.
    TurnedOff,
    /// 한 곳에서는 껐는데 다른 곳에 적힌 것이 다른 파일을 켠다. 끈 것을 되살리지도, 꺼졌다고 하지도 않는다.
    #[cfg_attr(target_os = "macos", allow(dead_code, reason = "macOS에는 적는 곳이 하나뿐이다"))]
    OffAndElsewhere,
    Unreadable,
}

fn registered<R: Runtime>(app: &AppHandle<R>) -> Registered {
    let Ok(exe) = std::env::current_exe().and_then(|exe| exe.canonicalize()) else { return Registered::Unreadable };
    read(app, &exe)
}

/// 읽을 수 없는 상태를 켜졌다고 하지 않는다.
pub fn is_on<R: Runtime>(app: &AppHandle<R>) -> bool {
    shown_as_on(registered(app))
}

fn shown_as_on(now: Registered) -> bool {
    if now == Registered::Unreadable {
        log::warn!("{UNREADABLE}");
    }
    now == Registered::Here
}

/// 껐다는 것이 보일 때만 껐다고 한다.
/// 관리자로 켰을 때 모든 사용자용으로 적힌 것은 지우지 못해도 플러그인이 성공이라고 한다.
fn switched_off(now: Registered) -> Result<(), AppError> {
    match now {
        Registered::Missing | Registered::TurnedOff => Ok(()),
        Registered::Here | Registered::Elsewhere | Registered::OffAndElsewhere => Err(errors::internal()),
        Registered::Unreadable => {
            log::warn!("{UNREADABLE}");
            Err(errors::internal())
        }
    }
}

/// 없거나 다른 자리를 가리킬 때만 다시 적는다.
pub fn restore<R: Runtime>(app: &AppHandle<R>) {
    let is_lasting = std::env::current_exe().is_ok_and(|exe| is_lasting(&exe, &std::env::temp_dir()));
    let now = registered(app);
    if !needs_writing(is_lasting, now) {
        if now == Registered::Unreadable {
            log::warn!("{UNREADABLE}");
        }
        return;
    }
    if let Err(error) = app.autolaunch().enable() {
        log::warn!("자동 실행을 켜지 못했다: {error}");
    }
}

fn needs_writing(is_lasting: bool, now: Registered) -> bool {
    is_lasting && matches!(now, Registered::Missing | Registered::Elsewhere)
}

/// 사용자가 설정에서 바꿨다. 켜지지 않았으면 켜졌다고 하지 않고 까닭을 돌려준다.
pub fn set<R: Runtime>(app: &AppHandle<R>, on: bool) -> Result<(), AppError> {
    let failed = |error: tauri_plugin_autostart::Error| {
        log::warn!("자동 실행을 바꾸지 못했다: {error}");
        errors::internal()
    };
    if !on {
        app.autolaunch().disable().map_err(failed)?;
        return switched_off(registered(app));
    }
    if !std::env::current_exe().is_ok_and(|exe| is_lasting(&exe, &std::env::temp_dir())) {
        return Err(errors::autostart_not_lasting());
    }
    app.autolaunch().enable().map_err(failed)?;
    match registered(app) {
        Registered::Here => Ok(()),
        Registered::TurnedOff => Err(errors::autostart_turned_off()),
        _ => Err(errors::internal()),
    }
}

/// dmg 안이나, macOS가 내려받은 앱을 잠시 옮겨 켜는 자리(AppTranslocation)는 다음 로그인 때 없다.
/// 외장 디스크에 설치한 앱도 /Volumes 아래라 dmg와 가르지 못한다. 그때도 등록하지 않는다.
fn is_lasting(exe: &Path, temp: &Path) -> bool {
    let is_passing = exe.starts_with("/Volumes") || exe.iter().any(|part| part == "AppTranslocation");
    !is_passing && !exe.starts_with(temp)
}

/// LaunchAgents의 plist에서 켜는 파일의 경로를 꺼낸다. 이 앱이 쓴 모양만 읽는다.
#[cfg(any(target_os = "macos", test))]
fn program_in_plist(plist: &str) -> Option<String> {
    let (_, rest) = plist.split_once("<key>ProgramArguments</key>")?;
    let (_, rest) = rest.split_once("<string>")?;
    let (path, _) = rest.split_once("</string>")?;
    Some(path.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
}

/// Run 값에서 켜는 파일의 경로를 꺼낸다.
#[cfg(any(windows, test))]
fn program_in_command(command: &str) -> &str {
    match command.strip_prefix('"').and_then(|rest| rest.split_once('"')) {
        Some((path, _)) => path,
        None => command.split(" --").next().unwrap_or(command),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_only_what_is_missing_or_points_elsewhere() {
        let written = |now| needs_writing(true, now);
        assert!(written(Registered::Missing) && written(Registered::Elsewhere));
        for left_alone in [Registered::Here, Registered::TurnedOff, Registered::OffAndElsewhere, Registered::Unreadable] {
            assert!(!written(left_alone), "{left_alone:?}");
        }
        assert!(!needs_writing(false, Registered::Missing), "dmg에서는 등록하지 않는다");
    }

    #[test]
    fn says_switched_off_only_if_that_can_be_seen() {
        use crate::testing::logged;
        for off in [Registered::Missing, Registered::TurnedOff] {
            assert!(switched_off(off).is_ok(), "{off:?}");
        }
        for on in [Registered::Here, Registered::Elsewhere, Registered::OffAndElsewhere] {
            assert!(switched_off(on).is_err(), "{on:?}");
        }
        assert_eq!(logged(|| assert!(switched_off(Registered::Unreadable).is_err())).len(), 1);
    }

    #[test]
    fn a_state_that_cannot_be_read_is_shown_as_off_and_logged() {
        use crate::testing::logged;
        assert_eq!(logged(|| assert!(!shown_as_on(Registered::Unreadable))).len(), 1);
        for now in [Registered::Here, Registered::Missing, Registered::Elsewhere, Registered::TurnedOff, Registered::OffAndElsewhere] {
            assert!(logged(|| assert_eq!(shown_as_on(now), now == Registered::Here)).is_empty(), "{now:?}");
        }
    }

    #[test]
    fn knows_places_that_will_be_gone() {
        let temp = Path::new("/tmp");
        for gone in [
            "/Volumes/StackMooa/StackMooa.app/Contents/MacOS/stackmooa",
            "/private/var/folders/x/T/AppTranslocation/1/d/StackMooa.app/Contents/MacOS/stackmooa",
            "/tmp/StackMooa.app/Contents/MacOS/stackmooa",
        ] {
            assert!(!is_lasting(Path::new(gone), temp), "{gone}");
        }
        assert!(is_lasting(Path::new("/Applications/StackMooa.app/Contents/MacOS/stackmooa"), temp));
    }

    #[test]
    fn reads_the_program_the_system_will_open() {
        let plist =
            "<dict><key>Label</key><string>A</string><key>ProgramArguments</key><array><string>/A &amp; B/s</string><string>--hidden</string></array></dict>";
        assert_eq!(program_in_plist(plist).as_deref(), Some("/A & B/s"));
        assert_eq!(program_in_plist("<dict/>"), None);
        assert_eq!(program_in_command(r#""C:\A b\s.exe" --hidden"#), r"C:\A b\s.exe");
        assert_eq!(program_in_command(r"C:\A\s.exe --hidden"), r"C:\A\s.exe");
    }
}
