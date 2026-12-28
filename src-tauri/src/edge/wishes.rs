//! What the person chose for the small window: in the app, in Windows, and by dragging it.

use std::sync::mpsc::{Receiver, Sender, channel};

use tauri::{AppHandle, Manager, Runtime};

use super::place::Spot;
use super::small::Wishes;
use crate::contracts::ipc::{Locale, Motion, Theme};
use crate::state::AppState;

const SPOT: &str = "edge_window_spot";

/// What the store says about the small window
pub struct Stored {
    /// None if they can't be read now
    pub wishes: Option<Wishes>,
    pub has_service: bool,
}

/// What is known of it so far
#[derive(Debug, Clone, Copy)]
pub struct Known {
    pub wishes: Wishes,
    pub has_service: bool,
}

impl Default for Known {
    /// Before the first answer. The window may have been switched off, so nothing is shown yet.
    fn default() -> Self {
        Self { wishes: Wishes { is_on: false, locale: Locale::En, is_dark: false, is_still: true }, has_service: true }
    }
}

impl Known {
    #[must_use]
    pub fn after(self, stored: &Stored) -> Self {
        Self { wishes: stored.wishes.unwrap_or(self.wishes), has_service: stored.has_service }
    }
}

enum Ask {
    Read,
    Keep(Spot),
}

/// The store on a thread of its own. It can be busy for long, and a window that waits for it would go on showing what is no longer true.
pub struct Memory {
    asks: Sender<Ask>,
    answers: Receiver<Stored>,
    is_asked: bool,
}

impl Memory {
    pub fn new<R: Runtime>(app: AppHandle<R>) -> std::io::Result<Self> {
        let reader = app.clone();
        Self::with(move || stored(&reader), move |spot| keep_spot(&app, spot))
    }

    fn with(read: impl Fn() -> Stored + Send + 'static, keep: impl Fn(&Spot) + Send + 'static) -> std::io::Result<Self> {
        let (asks, asked) = channel();
        let (answer, answers) = channel();
        // It ends with the small window, for then nobody asks any more.
        std::thread::Builder::new().name("edge-store".to_owned()).spawn(move || {
            for ask in asked {
                match ask {
                    Ask::Read => {
                        if answer.send(read()).is_err() {
                            return;
                        }
                    }
                    Ask::Keep(spot) => keep(&spot),
                }
            }
        })?;
        Ok(Self { asks, answers, is_asked: false })
    }

    /// Does not wait. As long as an answer is missing it does not ask again.
    pub fn ask(&mut self) {
        if !self.is_asked {
            self.is_asked = self.asks.send(Ask::Read).is_ok();
        }
    }

    pub fn answer(&mut self) -> Option<Stored> {
        let answer = self.answers.try_recv().ok()?;
        self.is_asked = false;
        Some(answer)
    }

    pub fn keep(&self, spot: Spot) {
        if self.asks.send(Ask::Keep(spot)).is_err() {
            log::warn!("the place of the small window is not kept");
        }
    }
}

fn stored<R: Runtime>(app: &AppHandle<R>) -> Stored {
    // A store that can't be read does not mean that nothing is connected.
    let has_service = app.state::<AppState>().store().and_then(|store| store.service()).map_or(true, |service| service.is_some());
    Stored { wishes: wishes(app), has_service }
}

/// None if they can't be read now. What was known before still counts then.
fn wishes<R: Runtime>(app: &AppHandle<R>) -> Option<Wishes> {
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

fn keep_spot<R: Runtime>(app: &AppHandle<R>, spot: &Spot) {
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

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use super::*;
    use crate::edge::place::Side;

    fn soon(memory: &mut Memory) -> Stored {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(answer) = memory.answer() {
                return answer;
            }
            assert!(Instant::now() < end, "no answer");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_busy_store_keeps_nobody_waiting_and_is_asked_only_once() {
        let store = Arc::new(Mutex::new(0));
        let own = Arc::clone(&store);
        let mut memory = Memory::with(
            move || {
                *own.lock().unwrap() += 1;
                Stored { wishes: None, has_service: false }
            },
            |_| {},
        )
        .unwrap();
        let busy = store.lock().unwrap();
        for _ in 0..50 {
            memory.ask();
            assert!(memory.answer().is_none());
        }
        drop(busy);
        assert!(!soon(&mut memory).has_service);
        assert_eq!(*store.lock().unwrap(), 1);
        memory.ask();
        soon(&mut memory);
        assert_eq!(*store.lock().unwrap(), 2, "after the answer it can be asked again");
    }

    #[test]
    fn nothing_is_shown_before_the_settings_are_read_and_the_last_wish_stays_if_they_cannot_be() {
        let unread = Stored { wishes: None, has_service: true };
        assert!(!Known::default().wishes.is_on);
        assert!(!Known::default().after(&unread).wishes.is_on);
        for is_on in [true, false] {
            let read = Stored { wishes: Some(Wishes { is_on, ..Known::default().wishes }), has_service: true };
            assert_eq!(Known::default().after(&read).after(&unread).wishes.is_on, is_on);
        }
    }

    #[test]
    fn the_last_place_is_the_one_that_is_kept() {
        let kept = Arc::new(Mutex::new(Vec::new()));
        let own = Arc::clone(&kept);
        let mut memory = Memory::with(|| Stored { wishes: None, has_service: true }, move |spot| own.lock().unwrap().push(spot.clone())).unwrap();
        let spots = [Side::Left, Side::Top].map(|side| Spot { side, ..Spot::default() });
        spots.iter().for_each(|spot| memory.keep(spot.clone()));
        memory.ask();
        soon(&mut memory);
        assert_eq!(*kept.lock().unwrap(), spots);
    }
}
