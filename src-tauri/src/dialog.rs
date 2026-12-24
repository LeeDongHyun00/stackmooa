//! 창을 띄울 수 없을 때 운영체제의 대화상자로 말한다. 웹뷰를 쓰지 않는다.

use std::sync::Mutex;

use rfd::{MessageButtons, MessageDialog, MessageLevel};
use tauri::{AppHandle, Runtime};

use crate::contracts::ipc::Locale;
use crate::texts::text;

pub const NO_WINDOW: &str = "start.no_window";
pub const NOT_STARTED: &str = "start.not_started";

/// 닫을 때까지 기다린다. macOS에서는 주 스레드에서만 부른다.
pub fn show(locale: Locale, key: &'static str) {
    static OPEN: Mutex<()> = Mutex::new(());
    // 트레이를 여러 번 눌러도 하나만 띄운다.
    let Ok(_only_one) = OPEN.try_lock() else { return };
    MessageDialog::new().set_level(MessageLevel::Error).set_title("StackMooa").set_description(text(locale, key)).set_buttons(MessageButtons::Ok).show();
}

/// 어느 스레드에서나 부른다.
pub fn show_from_anywhere<R: Runtime>(app: &AppHandle<R>, locale: Locale, key: &'static str) {
    if cfg!(target_os = "macos") {
        if let Err(error) = app.run_on_main_thread(move || show(locale, key)) {
            log::error!("대화상자를 띄우지 못했다: {error}");
        }
    } else {
        show(locale, key);
    }
}
