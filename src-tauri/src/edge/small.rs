//! What the small window does, without a window: what is there and what happened goes in, the scene to show comes out.

use super::draw::{Growth, Pen, Picture, Shown};
use super::place::{Area, Front, Screen, Spot, held_at, is_full, place, screen_of, spot_at};
use super::size::{Happened, Size, Sizes};
use super::truth::{Moment, Seen, State, Truth, judge};
use super::values::{GROW_MS, JUMP, MEASURES};
use crate::contracts::ipc::Locale;
use crate::contracts::screen::HomeSnapshot;
use crate::texts::{Speech, text};

/// It looks once a second. If it could not do so for this long, the PC slept.
const SLEPT_MS: i64 = 20_000;
const DEMO: &str = "ui.demo_badge";

/// Everything around it, looked at once a second
pub struct Around {
    pub now_ms: i64,
    /// On a clock that nobody can set back
    pub steady_ms: i64,
    pub news: News,
    pub wishes: Wishes,
    pub screens: Vec<Screen>,
    pub front: Option<Front>,
}

pub enum News {
    /// No service is connected and no demo runs.
    Nothing,
    /// Nothing has come yet, or what is stored can't be read.
    NoPicture,
    /// The same as a second ago
    Same,
    Picture(Box<HomeSnapshot>),
}

/// What the person chose
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wishes {
    pub is_on: bool,
    pub locale: Locale,
    pub is_dark: bool,
    /// Nothing moves.
    pub is_still: bool,
}

/// What can be seen. As long as it stays the same nothing is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub area: Area,
    pub shown: Shown,
    pub sentence: String,
    pub growth: Option<Growth>,
    pub scale: f32,
}

struct Kept {
    snapshot: Box<HomeSnapshot>,
    came_ms: i64,
    is_from_before_sleep: bool,
}

pub struct Small {
    sizes: Sizes,
    spot: Spot,
    screens: Vec<Screen>,
    wishes: Wishes,
    kept: Option<Kept>,
    truth: Truth,
    sentence: String,
    is_covered: bool,
    /// The large window is in front.
    is_open: bool,
    turn: f32,
    /// Requests that the hand has not shown yet
    owed: f32,
    last_look: Option<(i64, i64)>,
    woke_ms: Option<i64>,
    grows_since_ms: Option<i64>,
    /// The mouse holds it here.
    dragged: Option<(i32, i32)>,
}

impl Small {
    pub fn new(spot: Spot, wishes: Wishes) -> Self {
        let mut small = Self {
            sizes: Sizes::default(),
            spot,
            screens: Vec::new(),
            wishes,
            kept: None,
            truth: judge(&Seen::NoPicture, Moment { now_ms: 0, came_ago_ms: 0, woke_ms: None }),
            sentence: String::new(),
            is_covered: false,
            is_open: false,
            turn: 0.0,
            owed: 0.0,
            last_look: None,
            woke_ms: None,
            grows_since_ms: None,
            dragged: None,
        };
        small.speak();
        small
    }

    pub fn look(&mut self, around: Around) {
        let (now_ms, steady_ms) = (around.now_ms, around.steady_ms);
        let past_ms = self.last_look.map_or(0, |(wall, steady)| (now_ms - wall).max(steady_ms - steady));
        if past_ms > SLEPT_MS {
            self.woke_ms = Some(now_ms);
            // Its own time is that of the providers and may lie, so what came before is out in any case.
            self.kept.iter_mut().for_each(|kept| kept.is_from_before_sleep = true);
        }
        self.last_look = Some((now_ms, steady_ms));
        self.screens = around.screens;
        let is_open = around.front.is_some_and(|front| front.is_ours);
        if is_open && !self.is_open {
            self.happened(Happened::WindowOpened, steady_ms);
        }
        self.is_open = is_open;
        self.is_covered = around.front.is_some_and(|front| screen_of(&self.spot, &self.screens).is_some_and(|screen| is_full(&front, screen)));
        let is_new_wish = self.wishes != around.wishes;
        self.wishes = around.wishes;
        let is_nothing = matches!(around.news, News::Nothing);
        match around.news {
            News::Nothing | News::NoPicture => self.kept = None,
            News::Same => {}
            News::Picture(snapshot) => self.kept = Some(Kept { snapshot, came_ms: steady_ms, is_from_before_sleep: false }),
        }
        let seen = match &self.kept {
            Some(kept) => Seen::Picture(&kept.snapshot),
            None if is_nothing => Seen::Nothing,
            None => Seen::NoPicture,
        };
        let came_ago_ms = self.kept.as_ref().map_or(0, |kept| if kept.is_from_before_sleep { i64::MAX } else { steady_ms - kept.came_ms });
        let truth = judge(&seen, Moment { now_ms, came_ago_ms, woke_ms: self.woke_ms });
        if truth != self.truth || is_new_wish {
            self.believe(truth, steady_ms);
        }
        self.move_hand(past_ms);
    }

    /// A trouble that is new opens the line. One that is only told again, or that nobody can see any more, does not.
    fn believe(&mut self, truth: Truth, steady_ms: i64) {
        let needs = |state: State| matches!(state, State::Warning | State::Failing);
        let is_other = truth.sentence.key != self.truth.sentence.key || truth.state != self.truth.state;
        self.truth = truth;
        self.speak();
        if !needs(self.truth.state) {
            self.happened(Happened::IsOver, steady_ms);
        } else if is_other {
            self.happened(Happened::NeedsSomebody, steady_ms);
        }
    }

    fn speak(&mut self) {
        let groups = self.kept.iter().flat_map(|kept| &kept.snapshot.groups).map(|one| (one.id.0.as_str(), &one.label));
        let nodes = self.kept.iter().flat_map(|kept| &kept.snapshot.nodes).map(|one| (one.id.0.as_str(), &one.label));
        let said = Speech::new(self.wishes.locale, groups.chain(nodes)).say(&self.truth.sentence);
        self.sentence = if self.truth.state == State::Demo { format!("{} · {said}", text(self.wishes.locale, DEMO)) } else { said };
    }

    pub fn happened(&mut self, happened: Happened, steady_ms: i64) {
        let before = self.sizes.size();
        self.sizes = self.sizes.after(happened);
        if self.sizes.size() != before {
            self.grows_since_ms = (self.sizes.size() == Size::Line && !self.wishes.is_still).then_some(steady_ms);
        }
    }

    /// The hand jumps at most once a second, and only while it is known that requests come.
    fn move_hand(&mut self, past_ms: i64) {
        if !matches!(self.truth.state, State::Fine | State::Changed | State::Warning) || self.wishes.is_still {
            self.owed = 0.0;
            return;
        }
        let per_second = self.kept.as_ref().and_then(|kept| requests_per_second(&kept.snapshot)).unwrap_or(0.0);
        self.owed += per_second * past_ms.clamp(0, 1500) as f32 / 1000.0;
        if self.owed >= 1.0 {
            self.owed = self.owed.fract();
            self.turn = (self.turn + JUMP).fract();
        }
    }

    pub fn dragged_to(&mut self, mouse: (i32, i32)) {
        self.dragged = Some(mouse);
    }

    /// Where it was let go. The new spot is to be remembered. The mouse still lies on it, but nobody asked for the line.
    pub fn dropped(&mut self) -> Option<Spot> {
        let (area, _) = held_at(self.dragged.take()?, &self.screens, MEASURES)?;
        self.sizes = self.sizes.after(Happened::PointedAt).after(Happened::LeftAlone);
        self.grows_since_ms = None;
        self.spot = spot_at(area, &self.screens, MEASURES)?;
        Some(self.spot.clone())
    }

    pub fn is_growing(&self) -> bool {
        self.grows_since_ms.is_some()
    }

    /// None: nothing is to be seen.
    pub fn scene(&mut self, pen: &Pen, steady_ms: i64) -> Option<Scene> {
        if !self.wishes.is_on || self.is_covered {
            self.grows_since_ms = None;
            return None;
        }
        let shown = Shown { state: self.truth.state, turn: self.turn, is_dark: self.wishes.is_dark };
        let scene = |area, growth, scale| Scene { area, shown: shown.clone(), sentence: self.sentence.clone(), growth, scale };
        if let Some(mouse) = self.dragged {
            let (area, screen) = held_at(mouse, &self.screens, MEASURES)?;
            return Some(scene(area, None, screen.scale));
        }
        let screen = screen_of(&self.spot, &self.screens)?;
        let point = (MEASURES.point, MEASURES.point);
        if self.sizes.size() == Size::Point {
            return Some(scene(place(&self.spot, screen, point, MEASURES), None, screen.scale));
        }
        let part = self.grows_since_ms.map_or(1.0, |since| (steady_ms - since) as f32 / GROW_MS as f32).clamp(0.0, 1.0);
        let area = place(&self.spot, screen, pen.line_size(&self.sentence), MEASURES);
        // The ring stays at the place where it stood as a point.
        let ring = place(&self.spot, screen, point, MEASURES);
        let is_ring_left = ring.left - area.left < area.right - ring.right;
        let scene = scene(area, Some(Growth { part: 1.0 - (1.0 - part).powi(3), is_ring_left }), screen.scale);
        if part >= 1.0 {
            self.grows_since_ms = None;
        }
        Some(scene)
    }
}

impl Scene {
    pub fn draw(&self, pen: &Pen) -> Picture {
        match self.growth {
            None => pen.point(&self.shown, self.scale),
            Some(growth) => pen.line(&self.shown, &self.sentence, growth, self.scale),
        }
    }
}

/// How many requests came in the last minutes that were read
fn requests_per_second(snapshot: &HomeSnapshot) -> Option<f32> {
    let hour = snapshot.glance.hour.as_ref()?;
    let last = hour.requests.iter().rev().flatten().next()?;
    (hour.step_sec > 0).then(|| *last as f32 / hour.step_sec as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::common::IsoTime;
    use crate::contracts::ingest::SourceKind;
    use crate::contracts::screen::Tone;
    use crate::demo::tests::first_screen;

    const NOW_MS: i64 = 1_800_000_000_000;
    const WISHES: Wishes = Wishes { is_on: true, locale: Locale::Ko, is_dark: false, is_still: false };

    fn iso(ms: i64) -> IsoTime {
        let at = time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).unwrap();
        IsoTime(at.format(&time::format_description::well_known::Rfc3339).unwrap())
    }

    fn screen() -> Screen {
        let whole = Area { left: 0, top: 0, right: 1920, bottom: 1080 };
        Screen { name: "one".to_owned(), whole, free: Area { bottom: 1032, ..whole }, scale: 1.0, is_primary: true }
    }

    /// The own service `after_ms` after the start, read just before
    fn picture(tone: Tone, after_ms: i64) -> News {
        let mut screen = first_screen();
        screen.mode = SourceKind::Live;
        screen.headline.tone = tone;
        screen.as_of = iso(NOW_MS + after_ms);
        screen.monitor.last_checked_at = Some(iso(NOW_MS + after_ms));
        News::Picture(Box::new(screen))
    }

    struct Run {
        small: Small,
        pen: Pen,
        at_ms: i64,
    }

    impl Run {
        fn new() -> Self {
            Self { small: Small::new(Spot::default(), WISHES), pen: Pen::new().unwrap(), at_ms: 0 }
        }

        fn look_with(&mut self, news: News, change: impl FnOnce(&mut Around)) -> Option<Scene> {
            let mut around = Around { now_ms: NOW_MS + self.at_ms, steady_ms: self.at_ms, news, wishes: WISHES, screens: vec![screen()], front: None };
            change(&mut around);
            self.small.look(around);
            let scene = self.small.scene(&self.pen, self.at_ms);
            self.at_ms += 1000;
            scene
        }

        fn look(&mut self, news: News) -> Scene {
            self.look_with(news, |_| {}).unwrap()
        }

        fn seconds(&mut self, count: usize) -> Vec<Scene> {
            (0..count).map(|_| self.look(News::Same)).collect()
        }
    }

    #[test]
    fn stands_in_the_corner_as_a_ring() {
        let scene = Run::new().look(picture(Tone::Calm, 0));
        assert_eq!((scene.shown.state, scene.growth), (State::Fine, None));
        assert_eq!((scene.area.right, scene.area.bottom), (1920 - 14, 1032 - 14));
    }

    #[test]
    fn takes_fine_back_when_no_more_pictures_come() {
        let mut run = Run::new();
        run.look(picture(Tone::Calm, 0));
        let states: Vec<_> = run.seconds(200).into_iter().map(|scene| scene.shown.state).collect();
        assert_eq!(states[170], State::Fine);
        assert_eq!(states[190], State::Unknown);
        let at_ms = run.at_ms;
        assert_eq!(run.look(picture(Tone::Calm, at_ms)).shown.state, State::Fine, "until a new one comes");
    }

    #[test]
    fn takes_fine_back_as_soon_as_the_pc_wakes() {
        let mut run = Run::new();
        run.look(picture(Tone::Calm, 0));
        run.seconds(5);
        run.at_ms += 60_000;
        assert_eq!(run.look(News::Same).shown.state, State::Unknown);
        assert_eq!(run.look(News::Same).shown.state, State::Unknown, "and not only for one second");
        let at_ms = run.at_ms;
        assert_eq!(run.look(picture(Tone::Calm, at_ms)).shown.state, State::Fine);
    }

    #[test]
    fn a_picture_from_before_the_sleep_is_out_even_if_its_time_lies() {
        let mut run = Run::new();
        run.look(picture(Tone::Calm, 0));
        run.look(picture(Tone::Calm, 100_000));
        run.at_ms += 60_000;
        assert_eq!(run.look(News::Same).shown.state, State::Unknown);
    }

    /// Some PCs stop the steady clock while they sleep, and the other one can be set.
    #[test]
    fn notices_sleep_on_either_clock() {
        for is_wall in [true, false] {
            let mut run = Run::new();
            run.look(picture(Tone::Calm, 0));
            let slept = |around: &mut Around| if is_wall { around.now_ms += 60_000 } else { around.steady_ms += 60_000 };
            assert_eq!(run.look_with(News::Same, slept).unwrap().shown.state, State::Unknown, "{is_wall}");
        }
    }

    #[test]
    fn no_service_and_no_picture_are_not_fine() {
        let mut run = Run::new();
        run.look(picture(Tone::Calm, 0));
        assert_eq!(run.look(News::NoPicture).shown.state, State::Unknown);
        assert_eq!(run.look(News::Nothing).shown.state, State::Nothing);
    }

    #[test]
    fn a_new_trouble_opens_the_line_and_the_same_trouble_does_not_open_it_again() {
        let mut run = Run::new();
        assert_eq!(run.look(picture(Tone::Calm, 0)).growth, None);
        let opened = run.look(picture(Tone::Critical, 1000));
        assert!(opened.growth.is_some_and(|growth| growth.part < 0.1), "it begins as the ring");
        assert_eq!(run.look(News::Same).growth.map(|growth| growth.part), Some(1.0));
        assert!(!run.small.is_growing());
        for happened in [Happened::PointedAt, Happened::LeftAlone] {
            run.small.happened(happened, run.at_ms);
        }
        let at_ms = run.at_ms;
        assert_eq!(run.look(picture(Tone::Critical, at_ms)).growth, None, "somebody has read it");
        let at_ms = run.at_ms;
        run.look(picture(Tone::Calm, at_ms));
        let at_ms = run.at_ms;
        assert!(run.look(picture(Tone::Critical, at_ms)).growth.is_some(), "it is back");
    }

    #[test]
    fn the_ring_stays_where_it_is_while_the_line_grows() {
        let mut run = Run::new();
        let point = run.look(picture(Tone::Calm, 0)).area;
        run.small.happened(Happened::PointedAt, run.at_ms);
        let line = run.look(News::Same);
        assert_eq!((line.area.right, line.area.top, line.area.bottom), (point.right, point.top, point.bottom));
        assert_eq!(line.growth.map(|growth| growth.is_ring_left), Some(false));
        run.small.dragged_to((40, 500));
        run.small.dropped().unwrap();
        run.small.happened(Happened::PointedAt, run.at_ms);
        assert_eq!(run.look(News::Same).growth.map(|growth| growth.is_ring_left), Some(true));
    }

    #[test]
    fn nothing_moves_for_those_who_do_not_want_it() {
        let mut run = Run::new();
        run.look_with(picture(Tone::Calm, 0), |around| around.wishes.is_still = true);
        run.small.happened(Happened::PointedAt, run.at_ms);
        let line = run.look_with(News::Same, |around| around.wishes.is_still = true).unwrap();
        assert_eq!(line.growth.map(|growth| growth.part), Some(1.0));
        let turns = (0..90).map(|_| run.look_with(News::Same, |around| around.wishes.is_still = true).unwrap().shown.turn);
        assert!(turns.into_iter().all(|turn| turn == 0.0));
    }

    #[test]
    fn follows_the_mouse_and_stays_at_the_side_where_it_was_let_go() {
        let mut run = Run::new();
        run.look(picture(Tone::Calm, 0));
        run.small.dragged_to((300, 400));
        let held = run.look(News::Same);
        assert_eq!(((held.area.left + held.area.right) / 2, (held.area.top + held.area.bottom) / 2), (300, 400));
        let spot = run.small.dropped().unwrap();
        let after = run.look(News::Same);
        assert_eq!((after.area.left, after.area.top, after.growth), (14, held.area.top, None));
        let restarted = Small::new(spot, WISHES);
        assert_eq!(place(&restarted.spot, &screen(), (MEASURES.point, MEASURES.point), MEASURES), after.area, "also after a restart");
        assert_eq!(run.small.dropped(), None);
    }

    #[test]
    fn hides_in_full_screen_and_when_switched_off() {
        let mut run = Run::new();
        run.look(picture(Tone::Calm, 0));
        let film = Front { area: screen().whole, is_ours: false, is_desktop: false, is_maximized: false, has_title: false };
        assert_eq!(run.look_with(News::Same, |around| around.front = Some(film)), None);
        assert!(run.look_with(News::Same, |_| {}).is_some());
        let at_ms = run.at_ms;
        assert_eq!(run.look_with(picture(Tone::Critical, at_ms), |around| around.front = Some(film)), None);
        assert!(!run.small.is_growing(), "no frames are drawn for nobody");
        assert_eq!(run.look(News::Same).growth.map(|growth| growth.part), Some(1.0), "but the trouble is told afterwards");
        assert_eq!(run.look_with(News::Same, |around| around.wishes.is_on = false), None);
        assert_eq!(run.look_with(News::Same, |around| around.screens.clear()), None, "no screen is there yet");
    }

    #[test]
    fn whoever_opens_the_large_window_has_seen_the_trouble() {
        let mut run = Run::new();
        assert!(run.look(picture(Tone::Critical, 0)).growth.is_some());
        let ours = Front { area: Area { left: 9, top: 9, right: 900, bottom: 900 }, is_ours: true, is_desktop: false, is_maximized: false, has_title: true };
        assert_eq!(run.look_with(News::Same, |around| around.front = Some(ours)).unwrap().growth, None);
        run.small.happened(Happened::PointedAt, run.at_ms);
        assert!(run.look_with(News::Same, |around| around.front = Some(ours)).unwrap().growth.is_some(), "it can still be asked");
    }

    /// 35 requests a minute are about one jump in two seconds. Without requests nothing is drawn.
    #[test]
    fn the_hand_jumps_with_the_requests_and_stands_still_without_them() {
        let jumps = |per_minute: f64| {
            let mut run = Run::new();
            let News::Picture(mut snapshot) = picture(Tone::Calm, 0) else { panic!("no picture") };
            let hour = snapshot.glance.hour.as_mut().unwrap();
            let step = f64::from(hour.step_sec);
            *hour.requests.last_mut().unwrap() = Some((per_minute * step / 60.0) as _);
            let mut turn = run.look(News::Picture(snapshot)).shown.turn;
            run.seconds(60).into_iter().filter(|scene| std::mem::replace(&mut turn, scene.shown.turn) != scene.shown.turn).count()
        };
        assert_eq!(jumps(0.0), 0);
        assert!((33..=36).contains(&jumps(35.0)));
        assert_eq!(jumps(6000.0), 60, "at most one a second");
    }

    #[test]
    fn speaks_the_language_that_was_chosen_and_says_that_a_demo_is_one() {
        let mut run = Run::new();
        run.look(News::Nothing);
        let ko = run.small.sentence.clone();
        run.look_with(News::Nothing, |around| around.wishes.locale = Locale::En);
        assert_ne!(run.small.sentence, ko);
        assert_eq!(ko, text(Locale::Ko, "tray.no_service"));
        run.look(News::Picture(Box::new(first_screen())));
        assert!(run.small.sentence.starts_with(text(Locale::Ko, DEMO)), "{}", run.small.sentence);
    }
}
