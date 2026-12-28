//! What the person chose for the small window: in the app, in Windows, and by dragging it.

use tauri::{AppHandle, Manager, Runtime};

use super::place::Spot;
use super::small::Wishes;
use crate::contracts::ipc::{Motion, Theme};
use crate::state::AppState;

const SPOT: &str = "edge_window_spot";

/// None if they can't be read now. What was known before still counts then.
pub fn wishes<R: Runtime>(app: &AppHandle<R>) -> Option<Wishes> {
    let settings = app.state::<AppState>().settings().inspect_err(|error| log::warn!("the small window can't read the settings: {error}")).ok()?;
    Some(Wishes {
        is_on: settings.edge_window,
        locale: settings.locale,
        is_dark: match settings.theme {
            Theme::System => is_windows_dark(),
            Theme::Light => false,
            Theme::Dark => true,
        },
        is_still: settings.motion == Motion::Reduced || is_windows_still(),
    })
}

pub fn spot<R: Runtime>(app: &AppHandle<R>) -> Spot {
    let kept = app.state::<AppState>().store().and_then(|store| store.setting(SPOT));
    kept.inspect_err(|error| log::warn!("the small window doesn't know its place: {error}")).ok().flatten().unwrap_or_default()
}

pub fn keep_spot<R: Runtime>(app: &AppHandle<R>, spot: &Spot) {
    if let Err(error) = app.state::<AppState>().store().and_then(|store| store.save_setting(SPOT, spot)) {
        log::warn!("the place of the small window is not kept: {error}");
    }
}

fn is_windows_dark() -> bool {
    windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_u32("AppsUseLightTheme"))
        .is_ok_and(|value| value == 0)
}

/// "Animation effects" in the settings of Windows. It is the second bit of the fifth byte here.
fn is_windows_still() -> bool {
    windows_registry::CURRENT_USER
        .open(r"Control Panel\Desktop")
        .and_then(|key| key.get_value("UserPreferencesMask"))
        .is_ok_and(|mask| mask.get(4).is_some_and(|byte| byte & 0b10 == 0))
}
