//! What the person chose for the small window: in the app, in Windows, and by dragging it.

use tauri::{AppHandle, Manager, Runtime};

use super::place::Spot;
use super::small::Wishes;
use crate::contracts::ipc::{Motion, Theme};
use crate::state::AppState;
use crate::store::Stored;

const IS_ON: &str = "edge_window";
const SPOT: &str = "edge_window_spot";

pub fn wishes<R: Runtime>(app: &AppHandle<R>) -> Wishes {
    let state = app.state::<AppState>();
    let settings = state.settings_or_default();
    // A wish that can't be read may have been "off".
    let is_on = state.store().and_then(|store| store.stored(IS_ON)).is_ok_and(|wish| match wish {
        Stored::Never => true,
        Stored::Unclear => false,
        Stored::Value(wish) => wish,
    });
    Wishes {
        is_on,
        locale: settings.locale,
        is_dark: match settings.theme {
            Theme::System => is_windows_dark(),
            Theme::Light => false,
            Theme::Dark => true,
        },
        is_still: settings.motion == Motion::Reduced || is_windows_still(),
    }
}

pub fn spot<R: Runtime>(app: &AppHandle<R>) -> Spot {
    app.state::<AppState>().store().and_then(|store| store.setting(SPOT)).ok().flatten().unwrap_or_default()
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
