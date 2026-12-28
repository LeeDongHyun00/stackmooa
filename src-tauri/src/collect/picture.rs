//! The picture of the own service: when a new one is made, and for which moment. What is in it is worked out by `home::judge`.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Manager, Runtime};
use time::{OffsetDateTime, UtcOffset};

use crate::budget::Moment;
use crate::demo;
use crate::home::{self, Feed, JudgeError, Judgement};
use crate::state::now_ms;
use crate::store::{GivenUp, Store};

/// The window calls a picture old that stays the same for three minutes. This leaves room for one that takes long.
const EVERY_MS: i64 = 50_000;
/// After the records could not be read
const RETRY_MS: i64 = 10_000;
/// The window is told of a clock that is wrong by more than this.
const CLOCK_SLACK_MS: i64 = 120_000;
const DAY_MS: i64 = 24 * 60 * 60_000;

/// What the loop knows about now. Whoever judges the own service has to ask here, for the clock of the PC can be wrong.
#[derive(Clone, Default)]
pub struct RightNow {
    known: Arc<Mutex<Known>>,
    /// Held while a picture is made and shown. Otherwise one that was begun before a press could be shown after it.
    turn: Arc<Mutex<()>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Known {
    /// How far the clock of this PC is ahead of the one of the provider
    pub ahead_ms: i64,
    /// Something the first screen needs has neither answered nor failed yet.
    pub is_starting: bool,
}

impl Default for Known {
    fn default() -> Self {
        Self { ahead_ms: 0, is_starting: true }
    }
}

impl RightNow {
    pub fn set(&self, known: Known) {
        *self.known.lock().unwrap_or_else(PoisonError::into_inner) = known;
    }

    pub fn known(&self) -> Known {
        *self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Now, on the clock of the provider. Whoever asks the records what is still good has to ask with this one, for they were written by it.
    pub fn time_ms(&self) -> i64 {
        now_ms().saturating_sub(self.known().ahead_ms)
    }

    /// Now, and when today began where the PC is, both on the clock of the provider
    pub fn today(&self) -> (i64, i64) {
        let now = self.time_ms();
        (now, midnight_before(now, offset_ms))
    }
}

impl Known {
    /// `wall_ms`: now, on the clock of this PC
    pub(super) fn moment(self, wall_ms: i64) -> home::Moment {
        let now = wall_ms.saturating_sub(self.ahead_ms);
        home::Moment { now, day_start: midnight_before(now, offset_ms), starting: self.is_starting }
    }

    fn clock_skew_sec(self) -> Option<i32> {
        let is_wrong = self.ahead_ms.abs() > CLOCK_SLACK_MS;
        is_wrong.then(|| i32::try_from(self.ahead_ms / 1000).unwrap_or(if self.ahead_ms > 0 { i32::MAX } else { i32::MIN }))
    }
}

fn offset_ms(at_ms: i64) -> i64 {
    let offset = OffsetDateTime::from_unix_timestamp(at_ms.div_euclid(1000)).ok().and_then(|at| UtcOffset::local_offset_at(at).ok());
    i64::from(offset.unwrap_or(UtcOffset::UTC).whole_seconds()) * 1000
}

/// When the day began where the PC is. On the day the clocks change, midnight had another offset than now.
pub(super) fn midnight_before(now_ms: i64, offset_at: impl Fn(i64) -> i64) -> i64 {
    let day = (now_ms + offset_at(now_ms)).div_euclid(DAY_MS) * DAY_MS;
    let near = day - offset_at(now_ms);
    day - offset_at(near)
}

/// Works out one picture and stores what has to be remembered of it. Not for the async threads.
pub fn make(store: &Store, service_id: &str, known: Known, wall_ms: i64) -> Result<Judgement, JudgeError> {
    let mut judged = home::judge(store, service_id, known.moment(wall_ms))?;
    note(&judged.given_up);
    judged.home.monitor.clock_skew_sec = known.clock_skew_sec();
    judged.home.findings = super::press::with_answers(store, service_id, judged.home.findings)?;
    Ok(judged)
}

pub(super) fn note(given_up: &[GivenUp]) {
    if !given_up.is_empty() {
        log::warn!("the disk stayed full: {} batches were given up", given_up.len());
    }
}

/// Whose picture is shown, and when it was last made
#[derive(Default)]
pub struct Picture {
    service_id: Option<String>,
    /// When the next one is made if nothing new comes in, on the clock that never jumps
    due_ms: Option<i64>,
    is_changed: bool,
    /// The run of the demo that was seen last. After another one the feed no longer holds the own screen.
    demo_run: u32,
    /// There is one at a time. It says whether it went well.
    run: Option<JoinHandle<bool>>,
}

impl Picture {
    /// Something new was stored.
    pub fn changed(&mut self) {
        self.is_changed = true;
    }

    /// To be called again and again. Makes a new picture if it is time for one. While a demo is shown the window belongs to it.
    pub async fn keep_up<R: Runtime>(&mut self, app: &AppHandle<R>, store: &Arc<Store>, now: Moment) {
        if self.run.as_ref().is_some_and(|run| !run.inner().is_finished()) {
            return;
        }
        if let Some(run) = self.run.take()
            && !run.await.unwrap_or(false)
        {
            self.due_ms = Some(now.mono_ms + RETRY_MS);
            self.is_changed = false;
        }
        let service_id = match store.service() {
            Ok(service) => service.map(|service| service.id),
            Err(error) => return log::warn!("the service can't be read: {error}"),
        };
        if let Some(gone) = self.now_of(service_id) {
            app.state::<Feed>().forget(&gone);
        }
        let (is_demo, run) = demo::seen(app);
        if self.demo_run != run {
            self.demo_run = run;
            self.changed();
        }
        if is_demo {
            return;
        }
        let Some(service_id) = self.next(now.mono_ms) else { return };
        let (app, store) = (app.clone(), Arc::clone(store));
        self.run = Some(tauri::async_runtime::spawn_blocking(move || show(&app, &store, &service_id, now.wall_ms)));
    }

    #[cfg(test)]
    pub async fn settle(&mut self) {
        if let Some(run) = self.run.take() {
            assert!(run.await.unwrap());
        }
    }

    /// Gives the service that is no longer the one that is watched.
    fn now_of(&mut self, service_id: Option<String>) -> Option<String> {
        if self.service_id == service_id {
            return None;
        }
        let before = std::mem::replace(&mut self.service_id, service_id);
        (self.due_ms, self.is_changed) = (None, true);
        before
    }

    fn next(&mut self, mono_ms: i64) -> Option<String> {
        let is_due = self.is_changed || self.due_ms.is_none_or(|due| mono_ms >= due);
        let service_id = self.service_id.clone().filter(|_| is_due)?;
        (self.due_ms, self.is_changed) = (Some(mono_ms + EVERY_MS), false);
        Some(service_id)
    }
}

fn after(wall_ms: i64, waited: Duration) -> i64 {
    wall_ms.saturating_add(i64::try_from(waited.as_millis()).unwrap_or(i64::MAX))
}

fn show<R: Runtime>(app: &AppHandle<R>, store: &Store, service_id: &str, wall_ms: i64) -> bool {
    let right_now = app.state::<RightNow>();
    let asked = Instant::now();
    let _turn = right_now.turn();
    // A press that came first is judged later than this was asked for. The picture after it must not say an earlier time.
    let wall_ms = after(wall_ms, asked.elapsed());
    let judged = match make(store, service_id, right_now.known(), wall_ms) {
        Ok(judged) => judged,
        Err(JudgeError::UnknownService) => {
            app.state::<Feed>().forget(service_id);
            return true;
        }
        Err(error) => {
            log::error!("the picture could not be made: {error}");
            return false;
        }
    };
    publish(app, store, service_id, |feed| feed.publish_own(service_id, judged.home, !judged.not_understood.is_empty()));
    true
}

/// While a demo is shown the window belongs to it.
pub(super) fn publish<R: Runtime>(app: &AppHandle<R>, store: &Store, service_id: &str, send: impl FnOnce(&Feed) -> u32) {
    let feed = app.state::<Feed>();
    demo::unless_open(app, || send(&feed));
    // Removed while it was judged: whoever removed it may have been faster.
    if store.service().is_ok_and(|service| service.is_none_or(|one| one.id != service_id)) {
        feed.forget(service_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * 60_000;
    /// 2026-12-24 00:00 UTC
    const DAY: i64 = 1_798_070_400_000;

    #[test]
    fn a_picture_that_waited_for_a_press_says_no_earlier_time_than_that_one() {
        assert_eq!((after(DAY, Duration::from_millis(700)), after(DAY, Duration::ZERO), after(DAY, Duration::MAX)), (DAY + 700, DAY, i64::MAX));
    }

    #[test]
    fn the_day_begins_at_midnight_where_the_pc_is() {
        assert_eq!(midnight_before(DAY + 5 * HOUR, |_| 0), DAY);
        assert_eq!(midnight_before(DAY + 5 * HOUR, |_| 9 * HOUR), DAY - 9 * HOUR);
        assert_eq!(midnight_before(DAY + 16 * HOUR, |_| 9 * HOUR), DAY + 15 * HOUR);
        assert_eq!(midnight_before(DAY + 5 * HOUR, |_| -8 * HOUR), DAY - 16 * HOUR);
        let changes = |at| if at < DAY + 2 * HOUR { 0 } else { HOUR };
        assert_eq!(midnight_before(DAY + 5 * HOUR, changes), DAY, "the clocks went forward at two");
    }

    #[test]
    fn it_is_judged_on_the_clock_of_the_provider_and_the_window_learns_the_difference() {
        let known = |ahead_ms| Known { ahead_ms, is_starting: false };
        assert_eq!(known(2 * HOUR).moment(DAY + 5 * HOUR).now, DAY + 3 * HOUR);
        assert_eq!([2 * HOUR, -2 * HOUR, CLOCK_SLACK_MS, i64::MAX].map(|ahead| known(ahead).clock_skew_sec()), [Some(7200), Some(-7200), None, Some(i32::MAX)]);
        assert!(RightNow::default().known().moment(DAY).starting, "nothing has answered yet");
    }

    #[test]
    fn a_new_picture_comes_after_every_change_and_at_least_once_a_minute() {
        let mut picture = Picture::default();
        assert_eq!(picture.next(0), None, "there is no service");
        assert_eq!(picture.now_of(Some("shop".to_owned())), None);
        let shop = Some("shop".to_owned());
        assert_eq!([0, 1000, EVERY_MS - 1, EVERY_MS].map(|at| picture.next(at)), [shop.clone(), None, None, shop.clone()]);
        picture.changed();
        assert_eq!([EVERY_MS + 1, EVERY_MS + 2].map(|at| picture.next(at)), [shop.clone(), None]);
        const { assert!(EVERY_MS < 60_000) };
        assert_eq!(picture.now_of(Some("blog".to_owned())), shop, "the old one is forgotten");
        assert_eq!(picture.next(EVERY_MS + 3), Some("blog".to_owned()));
        assert_eq!((picture.now_of(None), picture.next(HOUR)), (Some("blog".to_owned()), None));
    }
}
