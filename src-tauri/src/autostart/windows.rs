//! 레지스트리에서 자동 실행을 읽는다. 적는 것은 플러그인이 한다.

use std::path::Path;

use tauri::{AppHandle, Runtime};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

use super::{Registered, program_in_command};

const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
/// 작업 관리자가 켜고 끈 것을 적는 곳
const APPROVED: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const FILE_NOT_FOUND: i32 = 0x8007_0002_u32.cast_signed();

type Found<T> = Result<Option<T>, ()>;

pub fn read<R: Runtime>(app: &AppHandle<R>, exe: &Path) -> Registered {
    let name = &app.package_info().name;
    let keys = [CURRENT_USER, LOCAL_MACHINE];
    let turned_off = keys.map(|key| find(key, APPROVED, |key| key.get_value(name)).map(|value| value.is_some_and(|bytes| is_turned_off(&bytes))));
    judge(turned_off, keys.map(|key| find(key, RUN, |key| key.get_string(name))), exe)
}

/// 사용자와 모든 사용자의 자리는 따로다. 한쪽의 "꺼 둠"은 다른 쪽에 적힌 것을 막지 못하고, Windows는 그것을 켠다.
fn judge(turned_off: [Result<bool, ()>; 2], run: [Found<String>; 2], exe: &Path) -> Registered {
    let [user, everyone] = run;
    let [user_off, everyone_off] = turned_off;
    let places = [judge_one(user_off, user, exe), judge_one(everyone_off, everyone, exe)];
    let is_any = |state| places.contains(&state);
    if is_any(Registered::Here) {
        // 다른 쪽이 어떻든 로그인하면 켜진다.
        Registered::Here
    } else if is_any(Registered::Unreadable) {
        Registered::Unreadable
    } else if is_any(Registered::Elsewhere) && is_any(Registered::TurnedOff) {
        Registered::OffAndElsewhere
    } else if is_any(Registered::Elsewhere) {
        Registered::Elsewhere
    } else if is_any(Registered::TurnedOff) {
        Registered::TurnedOff
    } else {
        Registered::Missing
    }
}

/// 앱을 지우면 Run 값만 사라지고 작업 관리자에서 끈 기록은 남는다. 그것도 꺼 둔 것이다.
fn judge_one(turned_off: Result<bool, ()>, run: Found<String>, exe: &Path) -> Registered {
    match (turned_off, run) {
        (Ok(true), _) => Registered::TurnedOff,
        (Err(()), _) | (_, Err(())) => Registered::Unreadable,
        (Ok(false), Ok(None)) => Registered::Missing,
        (Ok(false), Ok(Some(command))) if is_same(program_in_command(&command), exe) => Registered::Here,
        (Ok(false), Ok(Some(_))) => Registered::Elsewhere,
    }
}

/// 이어진 폴더(junction)로 적혀 있어도 같은 파일이면 같다.
fn is_same(program: &str, exe: &Path) -> bool {
    // canonicalize는 앞에 \\?\를 붙인다.
    let shown = exe.to_string_lossy();
    program.eq_ignore_ascii_case(shown.strip_prefix(r"\\?\").unwrap_or(&shown)) || Path::new(program).canonicalize().is_ok_and(|found| found == exe)
}

/// 첫 바이트가 홀수면 꺼 둔 것이다. 뒤의 8바이트는 끈 시각이다.
fn is_turned_off(value: &[u8]) -> bool {
    value.first().is_some_and(|first| first % 2 == 1)
}

fn find<T>(root: &Key, path: &str, get: impl FnOnce(Key) -> windows_registry::Result<T>) -> Found<T> {
    match root.open(path).and_then(get) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.code().0 == FILE_NOT_FOUND => Ok(None),
        Err(_) => Err(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: [Result<bool, ()>; 2] = [Ok(false), Ok(false)];

    fn judged(turned_off: [Result<bool, ()>; 2], command: Option<&str>) -> Registered {
        judge(turned_off, [Ok(command.map(ToOwned::to_owned)), Ok(None)], Path::new(r"\\?\C:\Apps\s.exe"))
    }

    #[test]
    fn tells_missing_from_turned_off() {
        assert_eq!(judged(ON, None), Registered::Missing);
        assert_eq!(judged(ON, Some(r#""c:\apps\s.exe" --hidden"#)), Registered::Here);
        assert_eq!(judged(ON, Some(r#""C:\Old\s.exe" --hidden"#)), Registered::Elsewhere);
        assert_eq!(judged([Ok(true), Ok(false)], Some(r#""C:\Apps\s.exe""#)), Registered::TurnedOff);
        assert_eq!(judged([Ok(true), Ok(false)], None), Registered::TurnedOff);
        assert_eq!(judged([Err(()), Ok(false)], None), Registered::Unreadable);
    }

    #[test]
    fn one_place_switched_off_does_not_hide_the_other() {
        const HERE: &str = r#""C:\Apps\s.exe" --hidden"#;
        const OLD: &str = r#""C:\Old\s.exe" --hidden"#;
        let judged = |user_off, user: Option<&str>, everyone_off, everyone: Option<&str>| {
            let run = [user, everyone].map(|command| Ok(command.map(ToOwned::to_owned)));
            judge([user_off, everyone_off], run, Path::new(r"\\?\C:\Apps\s.exe"))
        };
        for (user, everyone, expected) in [
            // The person switched theirs off; Windows still starts the one for all users.
            ((Ok(true), Some(HERE)), (Ok(false), Some(HERE)), Registered::Here),
            ((Ok(true), None), (Ok(false), Some(HERE)), Registered::Here),
            ((Ok(false), Some(HERE)), (Ok(true), Some(HERE)), Registered::Here),
            ((Ok(true), Some(HERE)), (Ok(false), Some(OLD)), Registered::OffAndElsewhere),
            ((Ok(true), Some(HERE)), (Ok(true), Some(HERE)), Registered::TurnedOff),
            ((Ok(false), None), (Ok(true), Some(HERE)), Registered::TurnedOff),
            ((Ok(false), Some(OLD)), (Ok(false), Some(HERE)), Registered::Here),
            // One that starts here is certain, whatever the other place holds.
            ((Err(()), Some(HERE)), (Ok(false), Some(HERE)), Registered::Here),
            ((Ok(true), None), (Err(()), None), Registered::Unreadable),
            ((Ok(false), Some(OLD)), (Err(()), None), Registered::Unreadable),
        ] {
            assert_eq!(judged(user.0, user.1, everyone.0, everyone.1), expected, "{user:?} {everyone:?}");
        }
    }

    #[test]
    fn sees_the_same_file_behind_another_path() {
        let exe = std::env::current_exe().unwrap().canonicalize().unwrap();
        let (folder, name) = (exe.parent().unwrap(), exe.file_name().unwrap());
        let roundabout = folder.join("..").join(folder.file_name().unwrap()).join(name);
        let plain = roundabout.to_string_lossy().replace(r"\\?\", "");
        assert!(is_same(&plain, &exe), "{plain}");
    }

    #[test]
    fn reads_what_the_task_manager_writes() {
        assert!(is_turned_off(&[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]));
        assert!(!is_turned_off(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(!is_turned_off(&[]));
    }
}
