//! macOS 화면 맨 위의 메뉴. 단축키는 운영체제가 정한 그대로이고 이름만 고른 언어로 바꾼다.
//! 어긋난 것을 이 PC에서도 알도록 Windows에서도 컴파일하고, macOS에서만 붙인다.

use tauri::menu::{AboutMetadata, HELP_SUBMENU_ID, Menu, PredefinedMenuItem as Item, Submenu, WINDOW_SUBMENU_ID};
use tauri::{AppHandle, Runtime};

use crate::contracts::ipc::Locale;
use crate::texts::text;
use crate::tray::QUIT;

const ABOUT: &str = "menu.about";
const SERVICES: &str = "menu.services";
const HIDE: &str = "menu.hide";
const HIDE_OTHERS: &str = "menu.hide_others";
const FILE: &str = "menu.file";
const CLOSE_WINDOW: &str = "menu.close_window";
const EDIT: &str = "menu.edit";
const UNDO: &str = "menu.undo";
const REDO: &str = "menu.redo";
const CUT: &str = "menu.cut";
const COPY: &str = "menu.copy";
const PASTE: &str = "menu.paste";
const SELECT_ALL: &str = "menu.select_all";
const VIEW: &str = "menu.view";
const FULLSCREEN: &str = "menu.fullscreen";
const WINDOW: &str = "menu.window";
const MINIMIZE: &str = "menu.minimize";
const ZOOM: &str = "menu.zoom";
const HELP: &str = "menu.help";

#[cfg(test)]
pub const KEYS: [&str; 19] =
    [ABOUT, SERVICES, HIDE, HIDE_OTHERS, FILE, CLOSE_WINDOW, EDIT, UNDO, REDO, CUT, COPY, PASTE, SELECT_ALL, VIEW, FULLSCREEN, WINDOW, MINIMIZE, ZOOM, HELP];

/// 켤 때와 언어를 바꿀 때 부른다.
pub fn set_locale<R: Runtime>(app: &AppHandle<R>, locale: Locale) -> tauri::Result<()> {
    if cfg!(target_os = "macos") {
        app.set_menu(menu(app, locale)?)?;
    }
    Ok(())
}

fn menu<R: Runtime>(app: &AppHandle<R>, locale: Locale) -> tauri::Result<Menu<R>> {
    let label = |key| Some(text(locale, key));
    let line = || Item::separator(app);
    let about = AboutMetadata { name: Some("StackMooa".to_owned()), version: Some(app.package_info().version.to_string()), ..AboutMetadata::default() };
    let own = Submenu::with_items(
        app,
        "StackMooa",
        true,
        &[
            &Item::about(app, label(ABOUT), Some(about))?,
            &line()?,
            &Item::services(app, label(SERVICES))?,
            &line()?,
            &Item::hide(app, label(HIDE))?,
            &Item::hide_others(app, label(HIDE_OTHERS))?,
            &line()?,
            &Item::quit(app, label(QUIT))?,
        ],
    )?;
    let file = Submenu::with_items(app, text(locale, FILE), true, &[&Item::close_window(app, label(CLOSE_WINDOW))?])?;
    let edit = Submenu::with_items(
        app,
        text(locale, EDIT),
        true,
        &[
            &Item::undo(app, label(UNDO))?,
            &Item::redo(app, label(REDO))?,
            &line()?,
            &Item::cut(app, label(CUT))?,
            &Item::copy(app, label(COPY))?,
            &Item::paste(app, label(PASTE))?,
            &Item::select_all(app, label(SELECT_ALL))?,
        ],
    )?;
    let view = Submenu::with_items(app, text(locale, VIEW), true, &[&Item::fullscreen(app, label(FULLSCREEN))?])?;
    let window = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        text(locale, WINDOW),
        true,
        &[&Item::minimize(app, label(MINIMIZE))?, &Item::maximize(app, label(ZOOM))?],
    )?;
    let help = Submenu::with_id(app, HELP_SUBMENU_ID, text(locale, HELP), true)?;
    Menu::with_items(app, &[&own, &file, &edit, &view, &window, &help])
}
