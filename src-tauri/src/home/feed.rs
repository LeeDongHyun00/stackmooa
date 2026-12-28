//! Keeps the last home screen and sends it to the window that subscribed, at most once a second (01-architecture.md chapter 11).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::ipc::Channel;

use crate::contracts::ipc::{AppError, HomeUpdate};
use crate::contracts::screen::HomeSnapshot;
use crate::errors;

const EVERY: Duration = Duration::from_secs(1);
/// One judgement leaves out what it can't read and may write it anew, so the next one no longer knows of it. The person has to hear of it all the same.
const TOLD_FOR: Duration = Duration::from_secs(24 * 60 * 60);

/// v0.1 shows one service at a time, so there is one screen and one window.
#[derive(Clone, Default)]
pub struct Feed(Arc<Mutex<Line>>);

#[derive(Default)]
struct Line {
    screen: Option<Screen>,
    sent_at: Option<Instant>,
    /// A task is already waiting to send what comes too early.
    is_waiting: bool,
    /// The number of the last screen. It goes on when the service changes, so that a larger number is always the newer screen.
    count: u32,
    /// Of which service something stored was left out, and when that last happened
    left_out: Option<(String, Instant)>,
}

struct Screen {
    service_id: String,
    last: HomeUpdate,
    window: Option<Channel<HomeUpdate>>,
    is_sent: bool,
}

impl Feed {
    /// A screen that changed by itself, and the number it got. Screens that come faster than once a second are skipped, except the last one.
    /// One that looks like the last one is not sent again and keeps its number.
    pub fn publish(&self, service_id: &str, snapshot: HomeSnapshot) -> u32 {
        self.publish_own(service_id, snapshot, false)
    }

    /// The same for the own service. `has_unreadable`: some of what was stored can't be read and was left out.
    pub fn publish_own(&self, service_id: &str, snapshot: HomeSnapshot, has_unreadable: bool) -> u32 {
        let mut line = self.line();
        let has_unreadable = line.is_left_out(service_id, has_unreadable, Instant::now());
        let looks_the_same = |last: &HomeUpdate| last.has_unreadable == has_unreadable && last.snapshot == snapshot;
        if let Some(same) = line.screen.as_ref().filter(|screen| screen.service_id == service_id && looks_the_same(&screen.last)) {
            return same.last.picture;
        }
        let picture = line.keep(service_id, snapshot, has_unreadable);
        if line.is_waiting {
            return picture;
        }
        if let Some(wait) = line.send_if_due(Instant::now()) {
            line.is_waiting = true;
            drop(line);
            tauri::async_runtime::spawn(self.clone().send_later(wait));
        }
        picture
    }

    /// Some of what was stored could not be read when a person pressed. The press writes over it, so the next picture knows nothing of it.
    pub fn note_left_out(&self, service_id: &str) {
        self.line().is_left_out(service_id, true, Instant::now());
    }

    /// A screen that a person asked for by a press. It is new even if it looks the same, and it does not wait for the second.
    pub fn publish_now(&self, service_id: &str, snapshot: HomeSnapshot) -> u32 {
        let mut line = self.line();
        let has_unreadable = line.is_left_out(service_id, false, Instant::now());
        let picture = line.keep(service_id, snapshot, has_unreadable);
        drop(line);
        self.send_waiting();
        picture
    }

    /// Somebody pressed, so a screen that waits for its second goes out now.
    pub fn send_waiting(&self) {
        let mut line = self.line();
        let now = Instant::now();
        if line.send_if_due(now).is_some() {
            line.sent_at = None;
            line.send_if_due(now);
        }
    }

    /// Sends the last screen at once. Fails if there is no screen of this service or the screen could not be sent.
    pub fn subscribe(&self, service_id: &str, window: Channel<HomeUpdate>) -> Result<(), AppError> {
        self.line().subscribe(service_id, window, Instant::now())
    }

    /// The window is gone. A channel to a window that is gone still answers that all went well, so nobody would notice.
    pub fn unsubscribe(&self) {
        if let Some(screen) = &mut self.line().screen {
            screen.window = None;
        }
    }

    /// Drops the screen of a service that is no longer watched, and the window that listened to it.
    pub fn forget(&self, service_id: &str) {
        let mut line = self.line();
        line.screen.take_if(|screen| screen.service_id == service_id);
    }

    /// The number of the last screen, without copying it. None if there is no screen.
    pub fn picture(&self) -> Option<u32> {
        self.line().screen.as_ref().map(|screen| screen.last.picture)
    }

    pub fn newest(&self) -> Option<HomeUpdate> {
        self.line().screen.as_ref().map(|screen| screen.last.clone())
    }

    fn line(&self) -> MutexGuard<'_, Line> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn send_later(self, first: Duration) {
        let mut wait = Some(first);
        while let Some(time) = wait {
            tokio::time::sleep(time).await;
            let mut line = self.line();
            wait = line.send_if_due(Instant::now());
            line.is_waiting = wait.is_some();
        }
    }
}

impl Line {
    /// Whether to tell that something was left out, now or within the last day
    fn is_left_out(&mut self, service_id: &str, is_now: bool, now: Instant) -> bool {
        if is_now {
            self.left_out = Some((service_id.to_owned(), now));
        }
        self.left_out.as_ref().is_some_and(|(id, at)| id == service_id && now.saturating_duration_since(*at) < TOLD_FOR)
    }

    fn keep(&mut self, service_id: &str, snapshot: HomeSnapshot, has_unreadable: bool) -> u32 {
        self.count += 1;
        let window = self.screen.take().filter(|screen| screen.service_id == service_id).and_then(|screen| screen.window);
        let last = HomeUpdate { picture: self.count, snapshot, has_unreadable };
        self.screen = Some(Screen { service_id: service_id.to_owned(), last, window, is_sent: false });
        self.count
    }

    fn subscribe(&mut self, service_id: &str, window: Channel<HomeUpdate>, now: Instant) -> Result<(), AppError> {
        let Some(screen) = self.screen.as_mut().filter(|screen| screen.service_id == service_id) else { return Err(errors::not_found()) };
        screen.window = Some(window);
        screen.send();
        self.sent_at = Some(now);
        if screen.window.is_some() { Ok(()) } else { Err(errors::internal()) }
    }

    /// How long to wait if it is too early. `None` if nothing is left to send.
    fn send_if_due(&mut self, now: Instant) -> Option<Duration> {
        let screen = self.screen.as_mut().filter(|screen| screen.window.is_some() && !screen.is_sent)?;
        let wait = self.sent_at.map_or(Duration::ZERO, |sent_at| (sent_at + EVERY).saturating_duration_since(now));
        if !wait.is_zero() {
            return Some(wait);
        }
        screen.send();
        self.sent_at = Some(now);
        None
    }
}

impl Screen {
    fn send(&mut self) {
        let Some(window) = &self.window else { return };
        self.is_sent = true;
        if let Err(error) = window.send(self.last.clone()) {
            log::warn!("could not send the home screen to the window: {error}");
            self.window = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use tauri::ipc::{Channel, InvokeResponseBody};

    use super::{EVERY, Feed, Line, TOLD_FOR};
    use crate::contracts::ipc::HomeUpdate;
    use crate::contracts::screen::HomeSnapshot;
    use crate::demo::tests::first_screen;

    /// A window that writes down the `asOf` of every screen it gets.
    #[derive(Clone, Default)]
    struct Window(Arc<Mutex<Vec<String>>>);

    impl Window {
        fn channel(&self) -> Channel<HomeUpdate> {
            let seen = Arc::clone(&self.0);
            Channel::new(move |body| {
                let InvokeResponseBody::Json(json) = body else { panic!("not JSON") };
                let update: HomeUpdate = serde_json::from_str(&json).unwrap();
                seen.lock().unwrap().push(update.snapshot.as_of.0);
                Ok(())
            })
        }

        fn seen(&self) -> Vec<String> {
            self.0.lock().unwrap().clone()
        }
    }

    fn at(minute: u32) -> HomeSnapshot {
        let mut screen = first_screen();
        screen.as_of.0 = format!("2026-01-01T00:{minute:02}:00Z");
        screen
    }

    fn times(minutes: &[u32]) -> Vec<String> {
        minutes.iter().map(|minute| at(*minute).as_of.0).collect()
    }

    #[test]
    fn sends_the_last_screen_as_soon_as_a_window_subscribes() {
        let (feed, window) = (Feed::default(), Window::default());
        feed.publish("demo", at(1));
        feed.publish("demo", at(2));
        feed.subscribe("demo", window.channel()).unwrap();
        assert_eq!(window.seen(), times(&[2]));
    }

    #[test]
    fn refuses_a_service_it_has_no_screen_of() {
        let (feed, window) = (Feed::default(), Window::default());
        assert!(feed.subscribe("demo", window.channel()).is_err());
        feed.publish("demo", at(1));
        assert!(feed.subscribe("other", window.channel()).is_err());
        feed.forget("other");
        feed.subscribe("demo", window.channel()).unwrap();
        feed.forget("demo");
        assert!(feed.subscribe("demo", window.channel()).is_err());
        assert_eq!(window.seen(), times(&[1]));
    }

    #[test]
    fn sends_at_most_once_a_second_and_never_loses_the_last_one() {
        let (mut line, window, start) = (Line::default(), Window::default(), Instant::now());
        line.keep("demo", at(1), false);
        line.subscribe("demo", window.channel(), start).unwrap();
        line.keep("demo", at(2), false);
        assert_eq!(line.send_if_due(start + EVERY / 4), Some(EVERY * 3 / 4));
        line.keep("demo", at(3), false);
        assert_eq!(line.send_if_due(start + EVERY - Duration::from_millis(1)), Some(Duration::from_millis(1)));
        assert_eq!(window.seen(), times(&[1]));
        assert_eq!(line.send_if_due(start + EVERY), None);
        assert_eq!(line.send_if_due(start + EVERY * 9), None, "nothing new");
        assert_eq!(window.seen(), times(&[1, 3]));
    }

    #[test]
    fn a_screen_that_came_too_early_arrives_by_itself() {
        let (feed, window) = (Feed::default(), Window::default());
        feed.publish("demo", at(1));
        feed.subscribe("demo", window.channel()).unwrap();
        feed.publish("demo", at(2));
        feed.publish("demo", at(3));
        assert_eq!(window.seen(), times(&[1]));
        let until = Instant::now() + EVERY * 10;
        while window.seen().len() < 2 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(window.seen(), times(&[1, 3]));
        assert!(!feed.line().is_waiting, "the next early screen needs a new task");
    }

    /// The second is written out here on purpose: a test that compares with `EVERY` would not notice another value.
    #[test]
    fn a_burst_of_screens_arrives_once_a_second_and_keeps_one_task_waiting() {
        const SECOND: Duration = Duration::from_millis(1000);
        // A send is noted before the window gets it, so two of them can look a little closer than they are.
        const JITTER: Duration = Duration::from_millis(100);
        let arrivals = Arc::new(Mutex::new(Vec::new()));
        let feed = Feed::default();
        feed.publish("demo", at(0));
        let noted = Arc::clone(&arrivals);
        let window = Channel::new(move |body| {
            noted.lock().unwrap().push((Instant::now(), body.deserialize::<HomeUpdate>().unwrap().snapshot.as_of.0));
            Ok(())
        });
        feed.subscribe("demo", window).unwrap();

        let start = Instant::now();
        let mut minute = 0;
        while start.elapsed() < SECOND * 7 / 2 {
            minute += 1;
            feed.publish("demo", at(minute));
            if minute == 300 {
                let tasks = tauri::async_runtime::handle().inner().metrics().num_alive_tasks();
                assert!(tasks < 100, "{tasks} tasks after 300 early screens");
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let last = at(minute).as_of.0;
        let is_there = || arrivals.lock().unwrap().last().is_some_and(|(_, as_of)| *as_of == last);
        while !is_there() && start.elapsed() < SECOND * 15 {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(is_there(), "the last screen is never lost");
        let arrivals = arrivals.lock().unwrap();
        let gaps: Vec<_> = arrivals.windows(2).map(|two| two[1].0 - two[0].0).collect();
        assert!(gaps.iter().all(|gap| *gap >= SECOND - JITTER), "{gaps:?}");
        assert!((3..=5).contains(&arrivals.len()), "0, 1, 2, 3 and 4 seconds: {gaps:?}");
    }

    #[test]
    fn a_window_that_subscribes_during_the_wait_still_gets_the_last_screen() {
        let (feed, old, new) = (Feed::default(), Window::default(), Window::default());
        feed.publish("demo", at(1));
        feed.subscribe("demo", old.channel()).unwrap();
        feed.publish("demo", at(2));
        std::thread::sleep(EVERY / 2);
        // This one counts as a send, so the waiting task wakes up too early and has to wait again.
        feed.subscribe("demo", new.channel()).unwrap();
        feed.publish("demo", at(3));
        let until = Instant::now() + EVERY * 10;
        while new.seen().len() < 2 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!((old.seen(), new.seen()), (times(&[1]), times(&[2, 3])));
    }

    /// What a person pressed must not look dead for a second, however many screens came just before it.
    #[test]
    fn a_press_does_not_wait_for_the_second() {
        let (feed, window) = (Feed::default(), Window::default());
        feed.publish("demo", at(1));
        feed.subscribe("demo", window.channel()).unwrap();
        feed.publish("demo", at(2));
        assert_eq!(window.seen(), times(&[1]), "this one waits");
        feed.publish_now("demo", at(3));
        feed.publish_now("demo", at(4));
        assert_eq!(window.seen(), times(&[1, 3, 4]));
        std::thread::sleep(EVERY + EVERY / 4);
        assert_eq!(window.seen(), times(&[1, 3, 4]), "the older screen that waited does not come after it");
    }

    #[test]
    fn that_something_stored_could_not_be_read_is_told_also_if_the_next_picture_has_everything() {
        let feed = Feed::default();
        let told = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&told);
        let window = Channel::new(move |body| {
            seen.lock().unwrap().push(body.deserialize::<HomeUpdate>().unwrap().has_unreadable);
            Ok(())
        });
        feed.publish_own("shop", at(1), true);
        feed.publish_own("shop", at(2), false);
        feed.subscribe("shop", window).unwrap();
        assert_eq!(*told.lock().unwrap(), [true], "nobody listened to the first one");
        let pressed = Feed::default();
        pressed.publish_now("shop", at(1));
        assert!(!pressed.newest().unwrap().has_unreadable);
        pressed.note_left_out("shop");
        pressed.publish_now("shop", at(1));
        assert!(pressed.newest().unwrap().has_unreadable, "a press wrote over what could not be read");
        let (mut line, start) = (Line::default(), Instant::now());
        assert!(!line.is_left_out("shop", false, start) && line.is_left_out("shop", true, start));
        assert!(!line.is_left_out("blog", false, start), "another service");
        assert_eq!([TOLD_FOR / 2, TOLD_FOR].map(|later| line.is_left_out("shop", false, start + later)), [true, false]);
    }

    #[test]
    fn tells_the_newest_screen_to_somebody_who_asks() {
        let feed = Feed::default();
        assert_eq!((feed.picture(), feed.newest()), (None, None));
        feed.publish("demo", at(1));
        let number = feed.publish("demo", at(2));
        assert_eq!((feed.picture(), feed.newest()), (Some(number), Some(HomeUpdate { picture: number, snapshot: at(2), has_unreadable: false })));
        feed.forget("demo");
        assert_eq!((feed.picture(), feed.newest()), (None, None));
    }

    #[test]
    fn a_larger_number_is_always_a_newer_screen() {
        let feed = Feed::default();
        let first = feed.publish("demo", at(1));
        assert_eq!(feed.publish("demo", at(1)), first, "it looks the same");
        let pressed = feed.publish_now("demo", at(1));
        let other = feed.publish("other", at(1));
        feed.forget("other");
        let again = feed.publish("demo", at(1));
        assert!(first < pressed && pressed < other && other < again, "{first} {pressed} {other} {again}");
    }

    #[test]
    fn a_new_window_takes_over_and_another_service_does_not_reach_the_old_one() {
        let (mut line, old, new, start) = (Line::default(), Window::default(), Window::default(), Instant::now());
        line.keep("demo", at(1), false);
        line.subscribe("demo", old.channel(), start).unwrap();
        line.subscribe("demo", new.channel(), start).unwrap();
        line.keep("demo", at(2), false);
        line.send_if_due(start + EVERY);
        line.keep("other", at(3), false);
        assert_eq!(line.send_if_due(start + EVERY * 2), None);
        assert_eq!((old.seen(), new.seen()), (times(&[1]), times(&[1, 2])));
    }

    #[test]
    fn nothing_is_sent_after_the_window_unsubscribed() {
        let (feed, window) = (Feed::default(), Window::default());
        feed.unsubscribe();
        feed.publish("demo", at(1));
        feed.subscribe("demo", window.channel()).unwrap();
        feed.unsubscribe();
        feed.publish("demo", at(2));
        assert!(!feed.line().is_waiting, "nobody is left to wait for");
        assert_eq!(window.seen(), times(&[1]));
    }

    #[test]
    fn stops_sending_to_a_window_that_is_gone() {
        let (mut line, start) = (Line::default(), Instant::now());
        line.keep("demo", at(1), false);
        assert!(line.subscribe("demo", Channel::new(|_| Err(tauri::Error::WebviewNotFound)), start).is_err(), "the window would wait for ever");
        line.keep("demo", at(2), false);
        assert_eq!(line.send_if_due(start), None, "no window is left to wait for");
        let window = Window::default();
        line.subscribe("demo", window.channel(), start).unwrap();
        assert_eq!(window.seen(), times(&[2]), "a window that comes back gets the last screen");
    }
}
