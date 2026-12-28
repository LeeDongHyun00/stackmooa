//! The window itself. This is the only file that knows `winsafe`, and it uses only what stands in this file. A Mac gets a file of its own beside it.
//!
//! winsafe ends the whole window when a handler answers with an error, so every error ends in the log. Only a window without a clock is given up.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use winsafe::{self as w, co, gui, prelude::*};

use super::draw::Picture;
use super::place::{Area, Front};
use super::voice::{Press, Voice};

/// What the window tells
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// Once a second
    Look,
    /// The screens, the taskbar or a setting of Windows changed.
    Changed,
    /// Many times a second, as long as it was asked for
    Frame,
    PointedAt,
    LeftAlone,
    Pressed,
    /// The mouse holds it here.
    Dragged(i32, i32),
    Dropped,
}

/// Whoever decides what the window shows. All of it runs on the thread of the window.
pub trait Owner {
    fn hear(&mut self, heard: Heard, window: &Window);
}

pub struct Window {
    wnd: gui::WindowMain,
    is_seen: Cell<bool>,
    voice: OnceCell<Voice>,
}

struct Desk {
    owner: RefCell<Box<dyn Owner>>,
    /// Windows calls back while it is being asked for something. What comes in meanwhile waits its turn.
    waiting: RefCell<VecDeque<Heard>>,
    is_working: Cell<bool>,
    window: Window,
    grip: RefCell<Option<Grip>>,
    is_pointed_at: Cell<bool>,
}

/// The mouse button is down.
struct Grip {
    _capture: w::guard::ReleaseCaptureGuard,
    from: w::POINT,
    is_dragged: bool,
}

const LOOK: usize = 1;
const FRAME: usize = 2;
const LOOK_MS: u32 = 1000;
const FRAME_MS: u32 = 15;
/// A hand that trembles still presses.
const DRAG_FROM: i32 = 5;
/// The desktop, the taskbar, the start menu with its search, and the pictures of Alt+Tab. Some of them fill the screen, and none is a film.
const SHELL: [&str; 6] = ["Progman", "WorkerW", "Shell_TrayWnd", "Windows.UI.Core.CoreWindow", "XamlExplorerHostIslandWindow", "MultitaskingViewFrame"];
/// MA_NOACTIVATE
const STAY_BEHIND: isize = 3;

/// Opens the window and runs until it is gone. Needs a thread of its own. `press` is what a screen reader presses, on any thread.
pub fn run(owner: Box<dyn Owner>, press: Press) -> Result<(), String> {
    let wnd = gui::WindowMain::new(gui::WindowMainOpts {
        class_name: "stackmooa-edge",
        title: "StackMooa",
        size: (1, 1),
        style: co::WS::POPUP,
        ex_style: co::WS_EX::LAYERED | co::WS_EX::NOACTIVATE | co::WS_EX::TOPMOST | co::WS_EX::TOOLWINDOW,
        ..Default::default()
    });
    let desk = Rc::new(Desk {
        owner: RefCell::new(owner),
        waiting: RefCell::default(),
        is_working: Cell::new(false),
        window: Window { wnd: wnd.clone(), is_seen: Cell::new(false), voice: OnceCell::new() },
        grip: RefCell::new(None),
        is_pointed_at: Cell::new(false),
    });
    listen_to_time(&wnd, &desk, press);
    listen_to_mouse(&wnd, &desk);
    // Nothing is to be seen before the first picture.
    wnd.run_main(Some(co::SW::HIDE)).map(|_| ()).map_err(|error| error.to_string())
}

fn listen_to_time(wnd: &gui::WindowMain, desk: &Rc<Desk>, press: Press) {
    let on = wnd.on();
    let mine = Rc::clone(desk);
    let press = Cell::new(Some(press));
    on.wm_create(move |_| {
        if let Some(press) = press.take() {
            mine.window.voice.get_or_init(|| Voice::new(mine.window.wnd.hwnd().ptr(), press));
        }
        // Without its clock it could never take back what it says, so then there is no window. The first look comes with the clock: winsafe hides
        // the window once more after this.
        mine.window.wnd.hwnd().SetTimer(LOOK, LOOK_MS, None)?;
        Ok(0)
    });
    for (timer, heard) in [(LOOK, Heard::Look), (FRAME, Heard::Frame)] {
        let mine = Rc::clone(desk);
        on.wm_timer(timer, move || {
            mine.miss_mouse();
            mine.hear(heard);
            Ok(())
        });
    }
    // Only the app and its setting close it.
    on.wm_close(|| Ok(()));
    let mine = Rc::clone(desk);
    on.wm(co::WM::GETOBJECT, move |asked| Ok(mine.window.voice.get().map_or(0, |voice| voice.object(asked.wparam, asked.lparam))));
    // The corner is somewhere else now. Not every change is told, so the usual look finds the rest.
    for message in [co::WM::DISPLAYCHANGE, co::WM::WININICHANGE] {
        let mine = Rc::clone(desk);
        on.wm(message, move |_| {
            mine.hear(Heard::Changed);
            Ok(0)
        });
    }
}

fn listen_to_mouse(wnd: &gui::WindowMain, desk: &Rc<Desk>) {
    let on = wnd.on();
    // The program in which somebody types keeps the keyboard.
    on.wm(co::WM::MOUSEACTIVATE, |_| Ok(STAY_BEHIND));
    let mine = Rc::clone(desk);
    on.wm_mouse_move(move |_| {
        mine.moved();
        Ok(())
    });
    let mine = Rc::clone(desk);
    on.wm_mouse_leave(move || {
        mine.is_pointed_at.set(false);
        mine.hear(Heard::LeftAlone);
        Ok(())
    });
    let mine = Rc::clone(desk);
    on.wm_l_button_down(move |_| {
        mine.gripped();
        Ok(())
    });
    let mine = Rc::clone(desk);
    on.wm_l_button_up(move |_| {
        mine.let_go();
        Ok(())
    });
    // Another program took the mouse away.
    let mine = Rc::clone(desk);
    on.wm_capture_changed(move |_| {
        if let Ok(mut grip) = mine.grip.try_borrow_mut()
            && let Some(grip) = grip.take()
            && grip.is_dragged
        {
            mine.hear(Heard::Dropped);
        }
        Ok(())
    });
}

impl Desk {
    fn hear(&self, heard: Heard) {
        self.waiting.borrow_mut().push_back(heard);
        if self.is_working.replace(true) {
            return;
        }
        loop {
            let next = self.waiting.borrow_mut().pop_front();
            let Some(next) = next else { break };
            self.owner.borrow_mut().hear(next, &self.window);
        }
        self.is_working.set(false);
    }

    fn moved(&self) {
        if !self.is_pointed_at.replace(true) {
            self.ask_about_leaving();
            self.hear(Heard::PointedAt);
        }
        let dragged = {
            let mut grip = self.grip.borrow_mut();
            let (Some(grip), Ok(now)) = (grip.as_mut(), w::GetCursorPos()) else { return };
            grip.is_dragged |= (now.x - grip.from.x).abs().max((now.y - grip.from.y).abs()) >= DRAG_FROM;
            grip.is_dragged.then_some(now)
        };
        if let Some(now) = dragged {
            self.hear(Heard::Dragged(now.x, now.y));
        }
    }

    /// Windows tells only once, and only if asked, that the mouse went away.
    fn ask_about_leaving(&self) {
        let mut ask = w::TRACKMOUSEEVENT::default();
        ask.dwFlags = co::TME::LEAVE;
        // The window itself. winsafe hands out a second handle to it only this way.
        if let Some(own) = self.window.wnd.hwnd().GetAncestor(co::GA::ROOT) {
            ask.hwndTrack = own;
            note("whether the mouse leaves", w::TrackMouseEvent(&mut ask));
        }
    }

    /// The mouse went away and nobody told, for example because the window was hidden meanwhile.
    fn miss_mouse(&self) {
        if !self.is_pointed_at.get() || self.grip.try_borrow().is_ok_and(|grip| grip.is_some()) {
            return;
        }
        let (Ok(mouse), Ok(area)) = (w::GetCursorPos(), self.window.wnd.hwnd().GetWindowRect()) else { return };
        let is_inside = (area.left..area.right).contains(&mouse.x) && (area.top..area.bottom).contains(&mouse.y);
        if !is_inside || !self.window.is_seen.get() {
            self.is_pointed_at.set(false);
            self.hear(Heard::LeftAlone);
        }
    }

    fn gripped(&self) {
        let hwnd = self.window.wnd.hwnd();
        let Ok(from) = w::GetCursorPos() else { return };
        let capture = hwnd.SetCapture();
        *self.grip.borrow_mut() = Some(Grip { _capture: capture, from, is_dragged: false });
    }

    fn let_go(&self) {
        // Taken out first: giving the mouse back calls `wm_capture_changed`.
        let grip = self.grip.borrow_mut().take();
        let Some(grip) = grip else { return };
        let is_dragged = grip.is_dragged;
        drop(grip);
        self.hear(if is_dragged { Heard::Dropped } else { Heard::Pressed });
    }
}

impl Window {
    /// Place, size and picture change in one step. False if Windows refused: then nothing is to be seen, for the picture before is no longer true.
    pub fn show(&self, picture: &Picture, area: Area) -> bool {
        if let Err(error) = present(self.wnd.hwnd(), picture, area) {
            log::warn!("Windows refused the picture of the small window: {error}");
            self.hide();
            return false;
        }
        if !self.is_seen.replace(true) {
            self.wnd.hwnd().ShowWindow(co::SW::SHOWNOACTIVATE);
            self.raise();
        }
        true
    }

    /// Meanwhile another window may have become the highest one.
    pub fn raise(&self) {
        let stay = co::SWP::NOMOVE | co::SWP::NOSIZE | co::SWP::NOACTIVATE;
        let placed = self.wnd.hwnd().SetWindowPos(w::HwndPlace::Place(co::HWND_PLACE::TOPMOST), w::POINT::default(), w::SIZE::default(), stay);
        note("the place above all windows", placed);
    }

    /// For those who don't see the picture
    pub fn say(&self, words: &str) {
        if let Some(voice) = self.voice.get() {
            voice.say(words);
        }
    }

    pub fn hide(&self) {
        if self.is_seen.replace(false) {
            self.wnd.hwnd().ShowWindow(co::SW::HIDE);
        }
    }

    /// Asks for `Heard::Frame`, or for no more of it.
    pub fn set_moving(&self, is_moving: bool) {
        if is_moving {
            note("the frames of the small window", self.wnd.hwnd().SetTimer(FRAME, FRAME_MS, None).map(|_| ()));
        } else {
            // There may be none.
            let _ = self.wnd.hwnd().KillTimer(FRAME);
        }
    }
}

/// The window in front of all others
pub fn front() -> Option<Front> {
    let front = w::HWND::GetForegroundWindow()?;
    let area = area_of(front.GetWindowRect().ok()?);
    let (_, process) = front.GetWindowThreadProcessId();
    Some(Front {
        area,
        // The tray menu needs a window in front too. Nobody sees that one.
        is_ours: process == w::GetCurrentProcessId() && front.IsWindowVisible(),
        is_desktop: front.GetClassName().is_ok_and(|class| SHELL.contains(&class.as_str())),
        is_maximized: front.IsZoomed(),
        has_title: front.style().has(co::WS::CAPTION),
    })
}

fn present(hwnd: &w::HWND, picture: &Picture, area: Area) -> w::SysResult<()> {
    let size = w::SIZE::with(picture.width, picture.height);
    let bytes: Vec<u8> = picture.pixels.as_chunks::<4>().0.iter().flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]]).collect();
    let screen = w::HWND::NULL.GetDC()?;
    let memory = screen.CreateCompatibleDC()?;
    let bitmap = screen.CreateCompatibleBitmap(size.cx, size.cy)?;
    let mut info = w::BITMAPINFO::default();
    info.bmiHeader.biWidth = size.cx;
    // From the top down
    info.bmiHeader.biHeight = -size.cy;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = co::BI::RGB;
    screen.SetDIBits(&bitmap, 0, size.cy.unsigned_abs(), &bytes, &info, co::DIB::RGB_COLORS)?;
    let _chosen = memory.SelectObject(&*bitmap)?;
    // The default of winsafe can't be seen at all.
    let mut blend = w::BLENDFUNCTION::default();
    blend.SourceConstantAlpha = 255;
    let (place, whole) = (w::POINT::with(area.left, area.top), w::POINT::with(0, 0));
    hwnd.UpdateLayeredWindow(None, Some(&place), Some(&size), Some(&memory), Some(&whole), w::COLORREF::from_rgb(0, 0, 0), &blend, co::ULW::ALPHA)
}

fn area_of(rect: w::RECT) -> Area {
    Area { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom }
}

fn note<E: std::fmt::Display>(what: &str, done: Result<(), E>) {
    if let Err(error) = done {
        log::warn!("Windows refused {what}: {error}");
    }
}
