//! 트레이(Windows)와 메뉴 막대(macOS). 창이 없어도 떠 있다(D-1).

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
#[cfg(windows)]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::tray::{TrayIconBuilder, TrayIconId};
use tauri::{AppHandle, Runtime, include_image};

use crate::contracts::ipc::Locale;
use crate::texts::text;
use crate::{updates, window};

pub const NO_SERVICE: &str = "tray.no_service";
pub const OPEN: &str = "tray.open";
pub const QUIT: &str = "tray.quit";

const ID: &str = "main";

/// 아직 아무것도 보지 않으므로 "확인 불가" 모양이다. 다른 톤은 규칙 엔진이 생기는 4단계에서 더한다.
#[cfg(target_os = "macos")]
fn icon<R: Runtime>(_app: &AppHandle<R>) -> Image<'static> {
    include_image!("icons/tray/macos-template-unknown-36.png")
}

#[cfg(not(target_os = "macos"))]
fn icon<R: Runtime>(app: &AppHandle<R>) -> Image<'static> {
    let scale = app.primary_monitor().ok().flatten().map_or(1.0, |monitor| monitor.scale_factor());
    pick_icon(scale, is_taskbar_light())
}

#[cfg(not(target_os = "macos"))]
fn pick_icon(scale: f64, light: bool) -> Image<'static> {
    match (scale, light) {
        (s, true) if s <= 1.0 => include_image!("icons/tray/windows-light-unknown-16.png"),
        (s, true) if s <= 1.25 => include_image!("icons/tray/windows-light-unknown-20.png"),
        (s, true) if s <= 1.5 => include_image!("icons/tray/windows-light-unknown-24.png"),
        (_, true) => include_image!("icons/tray/windows-light-unknown-32.png"),
        (s, false) if s <= 1.0 => include_image!("icons/tray/windows-dark-unknown-16.png"),
        (s, false) if s <= 1.25 => include_image!("icons/tray/windows-dark-unknown-20.png"),
        (s, false) if s <= 1.5 => include_image!("icons/tray/windows-dark-unknown-24.png"),
        (_, false) => include_image!("icons/tray/windows-dark-unknown-32.png"),
    }
}

/// 작업 표시줄의 색은 앱의 색과 따로 고를 수 있어 레지스트리를 본다.
#[cfg(windows)]
fn is_taskbar_light() -> bool {
    windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_u32("SystemUsesLightTheme"))
        .is_ok_and(|value| value == 1)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn is_taskbar_light() -> bool {
    false
}

fn menu<R: Runtime>(app: &AppHandle<R>, locale: Locale) -> tauri::Result<Menu<R>> {
    let sentence = MenuItem::with_id(app, NO_SERVICE, text(locale, NO_SERVICE), false, None::<&str>)?;
    let open = MenuItem::with_id(app, OPEN, text(locale, OPEN), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, text(locale, QUIT), true, None::<&str>)?;
    Menu::with_items(app, &[&sentence, &PredefinedMenuItem::separator(app)?, &open, &quit])
}

fn tooltip(locale: Locale) -> String {
    format!("StackMooa · {}", text(locale, NO_SERVICE))
}

pub fn create<R: Runtime>(app: &AppHandle<R>, locale: Locale) -> tauri::Result<()> {
    let builder = TrayIconBuilder::with_id(ID);
    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(icon(app));
    #[cfg(not(target_os = "macos"))]
    let builder = builder.icon(icon(app));
    let tray = builder.tooltip(tooltip(locale)).menu(&menu(app, locale)?).show_menu_on_left_click(cfg!(target_os = "macos")).on_menu_event(|app, event| {
        match event.id().as_ref() {
            OPEN => window::show(app),
            QUIT => updates::quit(app),
            _ => {}
        }
    });
    // macOS에서는 누르면 메뉴가 열리는 것이 관례라 창을 바로 열지 않는다.
    #[cfg(windows)]
    let tray = tray.on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            window::show(tray.app_handle());
        }
    });
    tray.build(app)?;
    Ok(())
}

pub fn set_locale<R: Runtime>(app: &AppHandle<R>, locale: Locale) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(&TrayIconId::new(ID)) else { return Ok(()) };
    tray.set_menu(Some(menu(app, locale)?))?;
    tray.set_tooltip(Some(tooltip(locale)))
}

/// 작업 표시줄의 색이나 화면 배율이 바뀌면 그림을 바꾼다.
#[cfg(windows)]
pub async fn follow_taskbar<R: Runtime>(app: AppHandle<R>) {
    const EVERY: std::time::Duration = std::time::Duration::from_secs(60);
    let look = |app: &AppHandle<R>| (is_taskbar_light(), app.primary_monitor().ok().flatten().map(|monitor| monitor.scale_factor().to_bits()));
    let mut last = look(&app);
    loop {
        tokio::time::sleep(EVERY).await;
        let now = look(&app);
        if now == last {
            continue;
        }
        if let Some(tray) = app.tray_by_id(&TrayIconId::new(ID)) {
            // 바꾸지 못하면 last를 그대로 두어 다음 차례에 다시 해 본다.
            if tray.set_icon(Some(icon(&app))).is_err() {
                continue;
            }
        }
        last = now;
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::pick_icon;

    #[test]
    fn picks_the_drawing_made_for_the_screen_scale() {
        for (scale, size) in [(1.0, 16), (1.25, 20), (1.5, 24), (1.75, 32), (2.0, 32), (3.0, 32)] {
            assert_eq!(pick_icon(scale, true).width(), size);
            assert_eq!(pick_icon(scale, false).width(), size);
        }
        assert_ne!(pick_icon(1.0, true).rgba(), pick_icon(1.0, false).rgba());
    }
}
