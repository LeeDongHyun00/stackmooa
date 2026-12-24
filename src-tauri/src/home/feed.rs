//! Keeps the last home screen and sends it to the window that subscribed, at most once a second (01-architecture.md chapter 11).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::ipc::Channel;

use crate::contracts::ipc::AppError;
use crate::contracts::screen::HomeSnapshot;
use crate::errors;

const EVERY: Duration = Duration::from_secs(1);

/// v0.1 shows one service at a time, so there is one screen and one window.
#[derive(Clone, Default)]
pub struct Feed(Arc<Mutex<Line>>);

#[derive(Default)]
struct Line {
    screen: Option<Screen>,
    sent_at: Option<Instant>,
    /// A task is already waiting to send what comes too early.
    is_waiting: bool,
}

struct Screen {
    service_id: String,
    last: HomeSnapshot,
    window: Option<Channel<HomeSnapshot>>,
    is_sent: bool,
}

impl Feed {
    /// The only way in for a new screen. Screens that come faster than once a second are skipped, except the last one.
    pub fn publish(&self, service_id: &str, snapshot: HomeSnapshot) {
        let mut line = self.line();
        line.keep(service_id, snapshot);
        if line.is_waiting {
            return;
        }
        if let Some(wait) = line.send_if_due(Instant::now()) {
            line.is_waiting = true;
            drop(line);
            tauri::async_runtime::spawn(self.clone().send_later(wait));
        }
    }

    /// Sends the last screen at once. Fails if there is no screen of this service or the screen could not be sent.
    pub fn subscribe(&self, service_id: &str, window: Channel<HomeSnapshot>) -> Result<(), AppError> {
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
    fn keep(&mut self, service_id: &str, last: HomeSnapshot) {
        let window = self.screen.take().filter(|screen| screen.service_id == service_id).and_then(|screen| screen.window);
        self.screen = Some(Screen { service_id: service_id.to_owned(), last, window, is_sent: false });
    }

    fn subscribe(&mut self, service_id: &str, window: Channel<HomeSnapshot>, now: Instant) -> Result<(), AppError> {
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

    use super::{EVERY, Feed, Line};
    use crate::contracts::screen::HomeSnapshot;
    use crate::demo::tests::first_screen;

    /// A window that writes down the `asOf` of every screen it gets.
    #[derive(Clone, Default)]
    struct Window(Arc<Mutex<Vec<String>>>);

    impl Window {
        fn channel(&self) -> Channel<HomeSnapshot> {
            let seen = Arc::clone(&self.0);
            Channel::new(move |body| {
                let InvokeResponseBody::Json(json) = body else { panic!("not JSON") };
                let screen: HomeSnapshot = serde_json::from_str(&json).unwrap();
                seen.lock().unwrap().push(screen.as_of.0);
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
        line.keep("demo", at(1));
        line.subscribe("demo", window.channel(), start).unwrap();
        line.keep("demo", at(2));
        assert_eq!(line.send_if_due(start + EVERY / 4), Some(EVERY * 3 / 4));
        line.keep("demo", at(3));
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
            noted.lock().unwrap().push((Instant::now(), body.deserialize::<HomeSnapshot>().unwrap().as_of.0));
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

    #[test]
    fn a_new_window_takes_over_and_another_service_does_not_reach_the_old_one() {
        let (mut line, old, new, start) = (Line::default(), Window::default(), Window::default(), Instant::now());
        line.keep("demo", at(1));
        line.subscribe("demo", old.channel(), start).unwrap();
        line.subscribe("demo", new.channel(), start).unwrap();
        line.keep("demo", at(2));
        line.send_if_due(start + EVERY);
        line.keep("other", at(3));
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
        line.keep("demo", at(1));
        assert!(line.subscribe("demo", Channel::new(|_| Err(tauri::Error::WebviewNotFound)), start).is_err(), "the window would wait for ever");
        line.keep("demo", at(2));
        assert_eq!(line.send_if_due(start), None, "no window is left to wait for");
        let window = Window::default();
        line.subscribe("demo", window.channel(), start).unwrap();
        assert_eq!(window.seen(), times(&[2]), "a window that comes back gets the last screen");
    }
}
