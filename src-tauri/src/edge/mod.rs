//! The small window at the edge of the screen. It is drawn here and has no web page, so that it costs next to nothing and never takes the keyboard.
//!
//! `home::now` says how it is, `ring` how the last hour was, `told` what is new, `size` how large it is, `place` where, and `draw` paints it. `small` puts them together. None of them knows a window.
//! `native` is the window, and this file joins it to the app.
#![cfg(windows)]

mod draw;
mod life;
mod native;
mod place;
mod ring;
mod sign;
mod size;
mod small;
mod stage;
mod told;
mod values;
mod voice;
mod wishes;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use tauri::{AppHandle, Manager, Runtime};
use time::UtcOffset;

use self::draw::Pen;
use self::life::Life;
use self::native::{Heard, Owner, Window};
use self::place::{Area, Screen};
use self::size::Happened;
use self::small::{Around, News, Small};
use self::stage::Stage;
use self::wishes::{Known, Memory, spot};
use crate::home::Feed;
use crate::state::now_ms;
use crate::window;

/// The screens and the settings are asked for once in so many looks. Windows does not tell every change of the taskbar.
const SELDOM: u32 = 5;

static HAS_NEW_SETTINGS: AtomicBool = AtomicBool::new(false);
static LIFE: Life = Life::new();

/// The next look, within a second, reads the settings again.
pub fn follow_settings() {
    HAS_NEW_SETTINGS.store(true, Ordering::Relaxed);
}

/// False if it could not start or has ended, whatever the settings say
pub fn is_there() -> bool {
    LIFE.is_on()
}

/// Does nothing if it is there already. Without the small window the app goes on. The tray is still there.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let Some(living) = LIFE.begin() else { return };
    let app = app.clone();
    let opened = std::thread::Builder::new().name("edge".to_owned()).spawn(move || {
        let _living = living;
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
    known: Known,
    /// Only the main thread may ask for them, and nobody waits for it.
    screens: Arc<Mutex<Vec<Screen>>>,
    stage: Stage,
    /// Windows changed something, and may have moved or covered the small window.
    is_to_renew: bool,
}

impl<R: Runtime> Keeper<R> {
    fn new(app: AppHandle<R>) -> Option<Self> {
        let mut memory = Memory::new(app.clone()).inspect_err(|error| log::error!("the small window can't read the store: {error}")).ok()?;
        memory.ask();
        let small = Small::new(spot(&app), Known::default().wishes);
        let keeper = Self {
            app,
            pen: Pen::new()?,
            small,
            began: Instant::now(),
            looks: 0,
            picture: None,
            memory,
            known: Known::default(),
            screens: Arc::default(),
            stage: Stage::default(),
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
            self.stage.renew(window);
        }
        if HAS_NEW_SETTINGS.swap(false, Ordering::Relaxed) {
            self.looks = 0;
        }
        if self.looks.is_multiple_of(SELDOM) {
            self.ask_for_screens();
            self.memory.ask();
        }
        if let Some(stored) = self.memory.answer() {
            self.known = self.known.after(&stored);
        }
        self.looks = self.looks.wrapping_add(1);
        let around = Around {
            now_ms: now_ms(),
            steady_ms: self.steady_ms(),
            ahead_min: ahead_min(),
            news: self.news(),
            wishes: self.known.wishes,
            screens: self.screens.lock().unwrap_or_else(PoisonError::into_inner).clone(),
            front: native::front(),
        };
        self.small.look(around);
    }

    /// TRIAL: the picture of the demo as if it were the own service, read just now with 35 requests a minute, until the file is gone.
    fn news(&mut self) -> News {
        let Some(file) = std::env::var_os("EDGE_TRIAL") else { return self.real_news() };
        // First the file: the demo ends ten minutes after the large window was closed.
        let Ok(tone) = std::fs::read_to_string(file) else { return News::Same };
        let Some(newest) = self.app.state::<Feed>().newest() else { return News::NoPicture };
        let mut screen = newest.snapshot;
        let now = crate::contracts::common::IsoTime(time::OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339).unwrap_or_default());
        screen.mode = crate::contracts::ingest::SourceKind::Live;
        screen.as_of = now.clone();
        screen.monitor.last_checked_at = Some(now);
        if tone.contains("critical") {
            screen.headline.tone = crate::contracts::screen::Tone::Critical;
        }
        // The minutes go on with the clock of this PC. In a trouble the last eleven fail.
        let minute = time::OffsetDateTime::now_utc().unix_timestamp() / 60;
        let at = |minute: i64| {
            let at = time::OffsetDateTime::from_unix_timestamp(minute * 60).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
            crate::contracts::common::IsoTime(at.format(&time::format_description::well_known::Rfc3339).unwrap_or_default())
        };
        let cells = || (minute - 60..minute).map(|one| Some(30 + u32::try_from(one % 11).unwrap_or(0)));
        let is_failing = tone.contains("critical");
        if let Some(place) = screen.nodes.first().map(|node| node.id.clone()) {
            screen.glance.ring = Some(place.clone());
            screen.glance.hours = vec![crate::contracts::screen::CountedHour {
                place,
                start: at(minute - 60),
                step_sec: 60,
                requests: cells().collect(),
                failed: (0..60).map(|index| Some(if is_failing && index >= 49 { 9 } else { 0 })).collect(),
                read_to: at(minute),
                usual_per_minute: Some(35.0),
                is_as_usual: true,
            }];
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
            None if self.known.has_service => News::NoPicture,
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
        self.stage.show(scene, self.small.is_growing(), &self.pen, window);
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
            log::info!("TRIAL {heard:?} looks {} on {} screens {:?} front {front:?}", self.looks, self.known.wishes.is_on, self.screens.lock().map(|s| s.clone()));
        }
    }
}

/// How far the clock of this PC is ahead of UTC
fn ahead_min() -> i64 {
    i64::from(UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC).whole_minutes())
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
