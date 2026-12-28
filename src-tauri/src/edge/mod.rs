//! The small window at the edge of the screen. It is drawn here and has no web page, so that it costs next to nothing and never takes the keyboard.
//!
//! `truth` says how it is, `size` how large it is, `place` where, and `draw` paints it. `small` puts them together. None of them knows a window.
//! `native` is the window, and this file joins it to the app.
#![cfg(windows)]

mod draw;
mod native;
mod place;
mod size;
mod small;
mod truth;
mod values;
mod voice;
mod wishes;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use tauri::{AppHandle, Manager, Runtime};

use self::draw::Pen;
use self::native::{Heard, Owner, Window};
use self::place::{Area, Screen};
use self::size::Happened;
use self::small::{Around, News, Scene, Small, Wishes};
use self::wishes::{Memory, spot};
use crate::contracts::ipc::Locale;
use crate::home::Feed;
use crate::state::now_ms;
use crate::window;

/// The screens and the settings are asked for once in so many looks. Windows does not tell every change of the taskbar.
const SELDOM: u32 = 5;

/// Until the settings can be read. It may have been switched off.
const UNREAD: Wishes = Wishes { is_on: false, locale: Locale::En, is_dark: false, is_still: true };

static HAS_NEW_SETTINGS: AtomicBool = AtomicBool::new(false);

/// The next look, within a second, reads the settings again.
pub fn follow_settings() {
    HAS_NEW_SETTINGS.store(true, Ordering::Relaxed);
}

/// Without the small window the app goes on. The tray is still there.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    let opened = std::thread::Builder::new().name("edge".to_owned()).spawn(move || {
        let Some(keeper) = Keeper::new(app) else { return };
        let app = keeper.app.clone();
        if let Err(error) = native::run(Box::new(keeper), Box::new(move || open(&app))) {
            log::error!("the small window ended: {error}");
        }
    });
    if let Err(error) = opened {
        log::error!("the small window has no thread: {error}");
    }
}

struct Keeper<R: Runtime> {
    app: AppHandle<R>,
    pen: Pen,
    small: Small,
    began: Instant,
    looks: u32,
    /// The number of the last picture that was looked at
    picture: Option<u32>,
    memory: Memory,
    has_service: bool,
    wishes: Wishes,
    /// Only the main thread may ask for them, and nobody waits for it.
    screens: Arc<Mutex<Vec<Screen>>>,
    seen: Option<Scene>,
    is_moving: bool,
    /// Windows changed something, and may have moved or covered the small window.
    is_to_renew: bool,
}

impl<R: Runtime> Keeper<R> {
    fn new(app: AppHandle<R>) -> Option<Self> {
        let mut memory = Memory::new(app.clone()).inspect_err(|error| log::error!("the small window can't read the store: {error}")).ok()?;
        memory.ask();
        let small = Small::new(spot(&app), UNREAD);
        let keeper = Self {
            app,
            pen: Pen::new()?,
            small,
            began: Instant::now(),
            looks: 0,
            picture: None,
            memory,
            has_service: true,
            wishes: UNREAD,
            screens: Arc::default(),
            seen: None,
            is_moving: false,
            is_to_renew: false,
        };
        keeper.ask_for_screens();
        Some(keeper)
    }

    fn steady_ms(&self) -> i64 {
        i64::try_from(self.began.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    fn look(&mut self, window: &Window) {
        if std::mem::take(&mut self.is_to_renew) {
            self.seen = None;
            window.raise();
        }
        if HAS_NEW_SETTINGS.swap(false, Ordering::Relaxed) {
            self.looks = 0;
        }
        if self.looks.is_multiple_of(SELDOM) {
            self.ask_for_screens();
            self.memory.ask();
        }
        if let Some(stored) = self.memory.answer() {
            self.wishes = stored.wishes.unwrap_or(self.wishes);
            self.has_service = stored.has_service;
        }
        self.looks = self.looks.wrapping_add(1);
        let around = Around {
            now_ms: now_ms(),
            steady_ms: self.steady_ms(),
            news: self.news(),
            wishes: self.wishes,
            screens: self.screens.lock().unwrap_or_else(PoisonError::into_inner).clone(),
            front: native::front(),
        };
        self.small.look(around);
    }

    /// TRIAL: the picture of the demo as if it were the own service, read just now with 35 requests a minute, until the file is gone.
    fn news(&mut self) -> News {
        let Some(file) = std::env::var_os("EDGE_TRIAL") else { return self.real_news() };
        let Some(newest) = self.app.state::<Feed>().newest() else { return News::NoPicture };
        let Ok(tone) = std::fs::read_to_string(file) else { return News::Same };
        let mut screen = newest.snapshot;
        let now = crate::contracts::common::IsoTime(time::OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339).unwrap_or_default());
        screen.mode = crate::contracts::ingest::SourceKind::Live;
        screen.as_of = now.clone();
        screen.monitor.last_checked_at = Some(now);
        if tone.contains("critical") {
            screen.headline.tone = crate::contracts::screen::Tone::Critical;
        }
        if let Some(hour) = screen.glance.hour.as_mut() {
            hour.requests = vec![Some(35 * hour.step_sec / 60)];
        }
        News::Picture(Box::new(screen))
    }

    fn real_news(&mut self) -> News {
        let feed = self.app.state::<Feed>();
        let number = feed.picture();
        if number.is_some() && number == self.picture {
            return News::Same;
        }
        let newest = feed.newest();
        self.picture = newest.as_ref().map(|newest| newest.picture);
        match newest {
            Some(newest) => News::Picture(Box::new(newest.snapshot)),
            None if self.has_service => News::NoPicture,
            None => News::Nothing,
        }
    }

    /// The answer is there at the next look.
    fn ask_for_screens(&self) {
        let (app, screens) = (self.app.clone(), Arc::clone(&self.screens));
        let asked = self.app.run_on_main_thread(move || match screens_of(&app) {
            Ok(found) => *screens.lock().unwrap_or_else(PoisonError::into_inner) = found,
            Err(error) => log::warn!("could not ask for the screens: {error}"),
        });
        if let Err(error) = asked {
            log::warn!("could not ask for the screens: {error}");
        }
    }

    fn open(&mut self) {
        open(&self.app);
        self.small.happened(Happened::WindowOpened, self.steady_ms());
    }

    fn show(&mut self, window: &Window) {
        let scene = self.small.scene(&self.pen, self.steady_ms());
        if self.small.is_growing() != self.is_moving {
            self.is_moving = !self.is_moving;
            window.set_moving(self.is_moving);
        }
        if scene == self.seen {
            return;
        }
        match &scene {
            Some(scene) => {
                window.say(&scene.sentence);
                if !window.show(&scene.draw(&self.pen), scene.area) {
                    // The next look tries again.
                    self.seen = None;
                    return;
                }
            }
            None => window.hide(),
        }
        self.seen = scene;
    }
}

impl<R: Runtime> Owner for Keeper<R> {
    fn hear(&mut self, heard: Heard, window: &Window) {
        match heard {
            Heard::Look => self.look(window),
            // The next look asks for everything again. Windows tells one change many times.
            Heard::Changed => (self.looks, self.is_to_renew) = (0, true),
            Heard::Frame => {}
            Heard::PointedAt => self.small.happened(Happened::PointedAt, self.steady_ms()),
            Heard::LeftAlone => self.small.happened(Happened::LeftAlone, self.steady_ms()),
            Heard::Pressed => self.open(),
            Heard::Dragged(x, y) => self.small.dragged_to((x, y)),
            Heard::Dropped => {
                if let Some(spot) = self.small.dropped() {
                    self.memory.keep(spot);
                }
            }
        }
        self.show(window);
        if heard != Heard::Frame {
            let front = native::front();
            log::info!("TRIAL {heard:?} looks {} on {} screens {:?} front {front:?} seen {:?}", self.looks, self.wishes.is_on, self.screens.lock().map(|s| s.clone()), self.seen.as_ref().map(|s| (s.area, s.shown.state)));
        }
    }
}

fn open<R: Runtime>(app: &AppHandle<R>) {
    let main = app.clone();
    if let Err(error) = app.run_on_main_thread(move || window::show(&main)) {
        log::warn!("could not open the window from the small one: {error}");
    }
}

fn screens_of<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Vec<Screen>> {
    let main = app.primary_monitor()?.and_then(|main| main.name().cloned());
    let screens = app.available_monitors()?.into_iter().map(|one| {
        let (at, size, free) = (one.position(), one.size(), one.work_area());
        #[expect(clippy::cast_possible_truncation, reason = "a scale is a small number")]
        let scale = one.scale_factor() as f32;
        Screen {
            name: one.name().cloned().unwrap_or_default(),
            whole: area(at.x, at.y, size.width, size.height),
            free: area(free.position.x, free.position.y, free.size.width, free.size.height),
            scale,
            is_primary: one.name() == main.as_ref(),
        }
    });
    Ok(screens.collect())
}

fn area(left: i32, top: i32, width: u32, height: u32) -> Area {
    let end = |start: i32, length: u32| start.saturating_add_unsigned(length);
    Area { left, top, right: end(left, width), bottom: end(top, height) }
}
