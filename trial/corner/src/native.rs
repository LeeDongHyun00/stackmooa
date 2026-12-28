//! A window without a page: per-pixel see-through, never active, drawn by Rust. winsafe holds all the unsafe code.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::Instant;

use ab_glyph::FontVec;
use tauri::AppHandle;
use tiny_skia::Pixmap;
use winsafe::{self as w, co, gui, prelude::*};

use crate::{draw, note};

#[derive(Clone)]
pub struct Ring {
    pub wnd: gui::WindowMain,
}

pub struct Look {
    beat: Cell<u32>,
    smooth: Cell<bool>,
    turn: Cell<f32>,
    moving: Cell<Option<Instant>>,
    card: RefCell<Option<Instant>>,
    /// Read when the card opens for the first time: the file is large.
    font: std::cell::OnceCell<Option<FontVec>>,
}

impl Look {
    fn font(&self) -> Option<&FontVec> {
        let read = || ["malgun.ttf", "segoeui.ttf"].iter().find_map(|name| FontVec::try_from_vec(std::fs::read(format!("C:/Windows/Fonts/{name}")).ok()?).ok());
        self.font.get_or_init(read).as_ref()
    }
}

thread_local! { static APP: RefCell<Option<AppHandle>> = const { RefCell::new(None) }; }

/// Windows does not tell this window its scale, so the screen is asked at every drawing.
fn scale() -> f32 {
    APP.with(|app| app.borrow().as_ref().and_then(|app| app.primary_monitor().ok().flatten()).map_or(1.0, |screen| screen.scale_factor() as f32))
}

thread_local! { static LOOK: RefCell<Option<Rc<Look>>> = const { RefCell::new(None) }; }

const BEAT: usize = 1;
const FRAME: usize = 2;
const GROW: usize = 3;
const FRAME_MS: u32 = 15;

fn work() -> w::AnyResult<w::RECT> {
    let screen = w::HMONITOR::MonitorFromPoint(w::POINT::with(0, 0), co::MONITOR::DEFAULTTOPRIMARY);

    let info = screen.GetMonitorInfo()?;
    Ok(info.rcWork)
}

/// Shows the picture with its right lower corner at the corner of the work area, in one step.
fn present(hwnd: &w::HWND, picture: &Pixmap) -> w::AnyResult<()> {
    let area = work()?;
    let size = w::SIZE::with(picture.width() as i32, picture.height() as i32);
    let edge = draw::px(16, scale()) as i32;
    let place = w::POINT::with(area.right - edge - size.cx, area.bottom - edge - size.cy);
    let mut bytes = Vec::with_capacity(picture.data().len());
    for pixel in picture.data().chunks_exact(4) {
        bytes.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    let screen = w::HWND::NULL.GetDC()?;
    let memory = screen.CreateCompatibleDC()?;
    let bitmap = screen.CreateCompatibleBitmap(size.cx, size.cy)?;
    let mut info = w::BITMAPINFO::default();
    info.bmiHeader.biWidth = size.cx;
    info.bmiHeader.biHeight = -size.cy;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = co::BI::RGB;
    screen.SetDIBits(&bitmap, 0, size.cy as u32, &bytes, &info, co::DIB::RGB_COLORS)?;
    let _chosen = memory.SelectObject(&*bitmap)?;
    // The default of winsafe is wholly see-through.
    let mut blend = w::BLENDFUNCTION::default();
    blend.SourceConstantAlpha = 255;
    hwnd.UpdateLayeredWindow(None, Some(&place), Some(&size), Some(&memory), Some(&w::POINT::with(0, 0)), w::COLORREF::from_rgb(0, 0, 0), &blend, co::ULW::ALPHA)?;
    Ok(())
}

impl Ring {
    pub fn start(app: AppHandle, ready: Sender<Ring>) {
        std::thread::spawn(move || {
            APP.with(|one| *one.borrow_mut() = Some(app));
            let wnd = gui::WindowMain::new(gui::WindowMainOpts {
                title: "corner-native",
                size: (draw::RING as i32, draw::RING as i32),
                style: co::WS::POPUP,
                ex_style: co::WS_EX::LAYERED | co::WS_EX::NOACTIVATE | co::WS_EX::TOPMOST | co::WS_EX::TOOLWINDOW,
                ..Default::default()
            });
            let look = Rc::new(Look { beat: Cell::new(0), smooth: Cell::new(true), turn: Cell::new(0.0), moving: Cell::new(None), card: RefCell::new(None), font: std::cell::OnceCell::new() });
            LOOK.with(|one| *one.borrow_mut() = Some(look.clone()));
            let ring = Ring { wnd };
            ring.listen(look);
            let sent = ring.clone();
            ring.wnd.on().wm_create(move |_| {
                present(sent.wnd.hwnd(), &draw::ring(0.0, scale()).ok_or("no picture")?)?;
                let _ = ready.send(sent.clone());
                Ok(0)
            });
            if let Err(error) = ring.wnd.run_main(Some(co::SW::SHOWNOACTIVATE)) {
                note(&format!("native failed: {error}"));
            }
        });
    }

    fn listen(&self, look: Rc<Look>) {
        self.wnd.on().wm_l_button_down(|_| { note("native clicked"); Ok(()) });
        self.wnd.on().wm(co::WM::MOUSEACTIVATE, |_| Ok(3)); // MA_NOACTIVATE
        // The corner is somewhere else when the screen, its scale or the taskbar changes.
        for (what, message) in [("the screen changed", co::WM::DISPLAYCHANGE), ("a setting changed", co::WM::WININICHANGE), ("the scale changed", co::WM::DPICHANGED)] {
            let (wnd, seen) = (self.wnd.clone(), look.clone());
            self.wnd.on().wm(message, move |sent| {
                note(&format!("native heard: {what} {:#x}, scale {}", sent.wparam, wnd.hwnd().GetDpiForWindow()));
                present(wnd.hwnd(), &draw::ring(seen.turn.get(), scale()).ok_or("no picture")?)?;
                Ok(0)
            });
        }
        let (wnd, seen) = (self.wnd.clone(), look.clone());
        self.wnd.on().wm_timer(BEAT, move || {
            if seen.smooth.get() {
                seen.moving.set(Some(Instant::now()));
                wnd.hwnd().SetTimer(FRAME, FRAME_MS, None)?;
            } else {
                seen.turn.set(seen.turn.get() + 10.0);
                present(wnd.hwnd(), &draw::ring(seen.turn.get(), scale()).ok_or("no picture")?)?;
            }
            Ok(())
        });
        let (wnd, seen) = (self.wnd.clone(), look.clone());
        self.wnd.on().wm_timer(FRAME, move || {
            let part = seen.moving.get().map_or(1.0, |since| (since.elapsed().as_secs_f32() / 0.3).min(1.0));
            present(wnd.hwnd(), &draw::ring(seen.turn.get() + 10.0 * part, scale()).ok_or("no picture")?)?;
            if part >= 1.0 {
                seen.turn.set(seen.turn.get() + 10.0);
                wnd.hwnd().KillTimer(FRAME)?;
            }
            Ok(())
        });
        let wnd = self.wnd.clone();
        self.wnd.on().wm_timer(GROW, move || {
            let part = look.card.borrow().map_or(1.0, |since| (since.elapsed().as_secs_f32() / 0.26).min(1.0));
            present(wnd.hwnd(), &draw::card(look.font(), 1.0 - (1.0 - part).powi(3), scale()).ok_or("no picture")?)?;
            if part >= 1.0 { wnd.hwnd().KillTimer(GROW)?; }
            Ok(())
        });
    }

    pub fn beat(&self, per_minute: u32, smooth: bool) {
        let wnd = self.wnd.clone();
        self.wnd.run_ui_thread(move || {
            LOOK.with(|one| if let Some(look) = &*one.borrow() { look.beat.set(per_minute); look.smooth.set(smooth); });
            if per_minute == 0 { let _ = wnd.hwnd().KillTimer(BEAT); } else { wnd.hwnd().SetTimer(BEAT, 60_000 / per_minute, None)?; }
            Ok(())
        });
    }

    /// The card, at once (`grow` false) or growing out of the ring.
    pub fn card(&self, is_open: bool, grow: bool) {
        let wnd = self.wnd.clone();
        self.wnd.run_ui_thread(move || {
            let look = LOOK.with(|one| one.borrow().clone()).ok_or("no look")?;
            let _ = wnd.hwnd().KillTimer(GROW);
            let started = Instant::now();
            if !is_open {
                present(wnd.hwnd(), &draw::ring(look.turn.get(), scale()).ok_or("no picture")?)?;
            } else if grow {
                *look.card.borrow_mut() = Some(started);
                wnd.hwnd().SetTimer(GROW, 10, None)?;
            } else {
                present(wnd.hwnd(), &draw::card(look.font(), 1.0, scale()).ok_or("no picture")?)?;
                note(&format!("native card drawn in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0));
            }
            Ok(())
        });
    }
}
