//! 화면으로 이벤트를 보내는 하나뿐인 자리. 이름과 내용의 타입이 계약에서 함께 온다.

use tauri::{AppHandle, Emitter, Runtime};

use crate::contracts::ipc::AppEvent;
use crate::window::LABEL;

#[expect(clippy::disallowed_methods, reason = "다른 곳에서는 이 함수를 쓴다")]
pub fn send<R: Runtime, E: AppEvent>(app: &AppHandle<R>, event: &E) {
    if let Err(error) = app.emit_to(LABEL, E::NAME, event) {
        log::warn!("화면에 {}을(를) 알리지 못했다: {error}", E::NAME);
    }
}
