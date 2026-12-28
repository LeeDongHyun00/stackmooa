//! What the small window does, without a window: what is there and what happened goes in, the scene to show comes out.

use super::draw::{Growth, Pen, Picture, Shown};
use super::place::{Area, Front, Screen, Spot, held_at, is_full, place, screen_of, spot_at};
use super::ring::Ring;
use super::size::{Happened, Size, Sizes};
use super::told::Told;
use super::values::{GROW_MS, MEASURES, TICK_MS};
use crate::contracts::ingest::SourceKind;
use crate::contracts::ipc::Locale;
use crate::contracts::screen::HomeSnapshot;
use crate::home::now::{Moment, NOT_NOW, Seen, State, Truth, judge};
use crate::texts::{Speech, text};

/// It looks once a second. If it could not do so for this long, the PC slept.
const SLEPT_MS: i64 = 20_000;
const DEMO: &str = "ui.demo_badge";
/// The second sentence of the home screen that counts the other troubles
const MORE: &str = "headline.more";

/// Everything around it, looked at once a second
pub struct Around {
    pub now_ms: i64,
    /// On a clock that nobody can set back
    pub steady_ms: i64,
    /// How far the clock is ahead of UTC
    pub ahead_min: i64,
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
    told: Told,
    sentence: String,
    is_covered: bool,
    /// The large window is in front.
    is_open: bool,
    ring: Ring,
    /// New minutes come out of the ring.
    ticks_since_ms: Option<i64>,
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
            told: Told::default(),
            sentence: String::new(),
            is_covered: false,
            is_open: false,
            ring: Ring::Dots,
            ticks_since_ms: None,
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
        // The clock may have been set back since.
        self.woke_ms = self.woke_ms.map(|woke| woke.min(now_ms));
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
        let has_picture = matches!(around.news, News::Picture(_));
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
        // With a new picture a place can have another name.
        if truth != self.truth || is_new_wish || has_picture {
            self.truth = truth;
            self.speak();
        }
        if has_picture || self.kept.is_none() {
            self.read_ring(around.ahead_min, steady_ms);
        }
        // The same sentence can be about another problem.
        let snapshot = self.kept.as_ref().map(|kept| &*kept.snapshot);
        if let Some(happened) = self.told.after(&self.truth, snapshot, self.sizes.has_news(), steady_ms) {
            self.happened(happened, steady_ms);
        }
    }

    fn read_ring(&mut self, ahead_min: i64, steady_ms: i64) {
        self.ring = match &self.kept {
            // The numbers of a demo are not those of the person's own service.
            Some(kept) if kept.snapshot.mode == SourceKind::Live => Ring::of(&kept.snapshot, ahead_min, &self.ring),
            _ => Ring::Dots,
        };
        self.ticks_since_ms = (self.ring.has_new() && !self.wishes.is_still).then_some(steady_ms);
    }

    fn speak(&mut self) {
        let groups = self.kept.iter().flat_map(|kept| &kept.snapshot.groups).map(|one| (one.id.0.as_str(), &one.label));
        let nodes = self.kept.iter().flat_map(|kept| &kept.snapshot.nodes).map(|one| (one.id.0.as_str(), &one.label));
        let speech = Speech::new(self.wishes.locale, groups.chain(nodes));
        let mut said = speech.say(&self.truth.sentence);
        // One that begins while another holds the headline is only counted there.
        let more = self.kept.as_ref().and_then(|kept| kept.snapshot.headline.detail.as_ref()).filter(|detail| detail.key == MORE);
        if let Some(more) = more.filter(|_| matches!(self.truth.state, State::Warning | State::Failing)) {
            said = format!("{}. {}", said.trim_end_matches('.'), speech.say(more));
        }
        self.sentence = if self.truth.state == State::Demo { format!("{} · {said}", text(self.wishes.locale, DEMO)) } else { said };
    }

    pub fn happened(&mut self, happened: Happened, steady_ms: i64) {
        let before = self.sizes.size();
        self.sizes = self.sizes.after(happened);
        if self.sizes.size() != before {
            self.grows_since_ms = (self.sizes.size() == Size::Line && !self.wishes.is_still).then_some(steady_ms);
        }
    }

    pub fn dragged_to(&mut self, mouse: (i32, i32)) {
        self.dragged = Some(mouse);
        self.grows_since_ms = None;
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
        self.grows_since_ms.is_some() || self.ticks_since_ms.is_some()
    }

    /// None: nothing is to be seen.
    pub fn scene(&mut self, pen: &Pen, steady_ms: i64) -> Option<Scene> {
        if !self.wishes.is_on || self.is_covered {
            (self.grows_since_ms, self.ticks_since_ms) = (None, None);
            return None;
        }
        let grown = part_of(self.ticks_since_ms, steady_ms, TICK_MS);
        if grown >= 1.0 {
            self.ticks_since_ms = None;
        }
        // Unsure is not the same as old: what was read just now keeps its colours, also what failed.
        let is_old = self.kept.is_none() || self.truth.sentence.key == NOT_NOW || self.ring.is_unread();
        let shown = Shown { state: self.truth.state, ring: self.ring.clone(), grown: eased(grown), is_old, is_dark: self.wishes.is_dark };
        let scene = |area, growth, scale| Scene { area, shown: shown.clone(), sentence: self.sentence.clone(), growth, scale };
        if let Some(mouse) = self.dragged {
            let (area, screen) = held_at(mouse, &self.screens, MEASURES)?;
            return Some(scene(area, None, screen.scale));
        }
        let Some(screen) = screen_of(&self.spot, &self.screens) else {
            (self.grows_since_ms, self.ticks_since_ms) = (None, None);
            return None;
        };
        let point = (MEASURES.point, MEASURES.point);
        if self.sizes.size() == Size::Point {
            return Some(scene(place(&self.spot, screen, point, MEASURES), None, screen.scale));
        }
        let part = part_of(self.grows_since_ms, steady_ms, GROW_MS);
        let area = place(&self.spot, screen, pen.line_size(&self.sentence), MEASURES);
        // The ring stays at the place where it stood as a point.
        let ring = place(&self.spot, screen, point, MEASURES);
        let is_ring_left = ring.left - area.left < area.right - ring.right;
        let scene = scene(area, Some(Growth { part: eased(part), is_ring_left }), screen.scale);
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

/// How far a movement has come, 0 to 1. Without a beginning it is over.
fn part_of(since_ms: Option<i64>, steady_ms: i64, whole_ms: u64) -> f32 {
    since_ms.map_or(1.0, |since| (steady_ms - since) as f32 / whole_ms as f32).clamp(0.0, 1.0)
}

fn eased(part: f32) -> f32 {
    1.0 - (1.0 - part).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::common::{IsoTime, Label, Message, MessageParam, NodeId, Severity};
    use crate::contracts::screen::{CountedHour, Finding, FindingStatus, HeadlineLink, Tone};
    use crate::demo::tests::{first_screen, scenes};
    use crate::edge::ring::tests::{hour_of, minutes};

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
            let mut around =
                Around { now_ms: NOW_MS + self.at_ms, steady_ms: self.at_ms, ahead_min: 0, news, wishes: WISHES, screens: vec![screen()], front: None };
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
        assert_eq!((scene.area.right, scene.area.bottom), (1920 - 18, 1032 - 18));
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

    /// Failures in this place, without a finding of its own
    fn failing_in(place: &str, after_ms: i64, failed: f64) -> News {
        let News::Picture(mut snapshot) = picture(Tone::Critical, after_ms) else { panic!("no picture") };
        let params = [("node", MessageParam::Node(NodeId(place.to_owned()))), ("failed", MessageParam::Count(failed))];
        snapshot.headline.link = None;
        snapshot.headline.message =
            Message { key: "headline.some_failing".to_owned(), params: Some(params.map(|(name, value)| (name.to_owned(), value)).into()) };
        News::Picture(snapshot)
    }

    fn is_line(run: &mut Run, news: News) -> bool {
        run.look(news).growth.is_some()
    }

    fn read_it(run: &mut Run) {
        for happened in [Happened::PointedAt, Happened::LeftAlone] {
            run.small.happened(happened, run.at_ms);
        }
    }

    #[test]
    fn the_same_sentence_about_another_place_is_a_new_trouble() {
        let mut run = Run::new();
        assert!(is_line(&mut run, failing_in("one", 0, 3.0)));
        read_it(&mut run);
        assert!(!is_line(&mut run, failing_in("one", 1000, 9.0)), "only the number is another");
        assert!(is_line(&mut run, failing_in("two", 2000, 9.0)));
    }

    #[test]
    fn the_same_problem_that_opened_again_is_a_new_trouble() {
        let opened = |after_ms: i64, opened_ms: i64| {
            let News::Picture(mut snapshot) = picture(Tone::Critical, after_ms) else { panic!("no picture") };
            snapshot.headline.link = Some(HeadlineLink::Finding { id: "one".to_owned(), opened_at: iso(NOW_MS + opened_ms) });
            News::Picture(snapshot)
        };
        let mut run = Run::new();
        assert!(is_line(&mut run, opened(0, -9000)));
        read_it(&mut run);
        assert!(!is_line(&mut run, opened(1000, -9000)));
        assert!(is_line(&mut run, opened(2000, 1500)));
    }

    #[test]
    fn two_troubles_in_turn_are_told_once_each_and_again_after_all_was_well() {
        let mut run = Run::new();
        let mut opened = 0;
        for place in ["one", "two", "one", "two"] {
            let at_ms = run.at_ms;
            opened += u32::from(is_line(&mut run, failing_in(place, at_ms, 3.0)));
            read_it(&mut run);
        }
        assert_eq!(opened, 2);
        let at_ms = run.at_ms;
        run.look(picture(Tone::Calm, at_ms));
        let at_ms = run.at_ms;
        assert!(is_line(&mut run, failing_in("one", at_ms, 3.0)));
    }

    #[test]
    fn a_trouble_that_comes_back_much_later_is_told_again_even_if_another_never_ended() {
        let mut run = Run::new();
        for place in ["warned", "failing"] {
            let at_ms = run.at_ms;
            assert!(is_line(&mut run, failing_in(place, at_ms, 3.0)));
            read_it(&mut run);
        }
        for _ in 0..2000 {
            let at_ms = run.at_ms;
            assert!(!is_line(&mut run, failing_in("warned", at_ms, 3.0)), "it goes on all the while");
        }
        let at_ms = run.at_ms;
        assert!(is_line(&mut run, failing_in("failing", at_ms, 3.0)));
    }

    #[test]
    fn a_place_that_was_renamed_is_called_by_its_new_name() {
        let mut run = Run::new();
        let mut said = |name: &str| {
            let at_ms = run.at_ms;
            let News::Picture(mut snapshot) = failing_in("one", at_ms, 3.0) else { panic!("no picture") };
            snapshot.nodes.truncate(1);
            snapshot.nodes[0].id = NodeId("one".to_owned());
            snapshot.nodes[0].label = Label::Text { text: name.to_owned() };
            run.look(News::Picture(snapshot)).sentence
        };
        assert!(said("Shop").contains("Shop"));
        assert!(said("Store").contains("Store"));
    }

    #[test]
    fn a_moment_without_knowing_does_not_tell_a_trouble_twice_and_does_not_swallow_it() {
        for is_read in [true, false] {
            let mut run = Run::new();
            assert!(is_line(&mut run, failing_in("one", 0, 3.0)));
            if is_read {
                read_it(&mut run);
            }
            assert_eq!(run.look(News::NoPicture).shown.state, State::Unknown);
            assert_eq!(is_line(&mut run, failing_in("one", 2000, 3.0)), !is_read);
        }
    }

    #[test]
    fn a_clock_that_is_set_back_after_waking_does_not_hide_the_state_for_long() {
        const DAY_MS: i64 = 86_400_000;
        let mut run = Run::new();
        run.look_with(picture(Tone::Calm, 0), |around| around.now_ms += DAY_MS);
        run.look_with(News::Same, |around| around.now_ms += DAY_MS + 60_000);
        run.look(News::Same);
        let at_ms = run.at_ms;
        assert_eq!(run.look(picture(Tone::Calm, at_ms)).shown.state, State::Fine);
    }

    #[test]
    fn no_frames_are_asked_for_while_it_is_dragged_or_has_no_screen() {
        let mut run = Run::new();
        run.look(picture(Tone::Calm, 0));
        run.small.happened(Happened::PointedAt, run.at_ms);
        run.small.dragged_to((300, 400));
        run.look(News::Same);
        assert!(!run.small.is_growing());
        let mut run = Run::new();
        assert_eq!(run.look_with(picture(Tone::Critical, 0), |around| around.screens.clear()), None);
        assert!(!run.small.is_growing());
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
        let next = run.look_with(read_until(61, 2000), |around| around.wishes.is_still = true).unwrap();
        assert_eq!((next.shown.grown, run.small.is_growing()), (1.0, false));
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
        assert_eq!((after.area.left, after.area.top, after.growth), (18, held.area.top, None));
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

    /// The own service. Its hour ends with this minute.
    fn read_until(minute: i64, after_ms: i64) -> News {
        let News::Picture(mut snapshot) = picture(Tone::Calm, after_ms) else { panic!("no picture") };
        let at = |minute: i64| iso(NOW_MS + minute * 60_000);
        let hour = CountedHour { start: at(minute - 60), read_to: at(minute), ..hour_of(minutes(|_| Some(10))) };
        snapshot.glance.ring = Some(hour.place.clone());
        snapshot.glance.hours = vec![hour];
        News::Picture(snapshot)
    }

    #[test]
    fn a_newly_read_minute_comes_out_once_and_then_nothing_moves() {
        let mut run = Run::new();
        assert_eq!(run.look(read_until(60, 0)).shown.grown, 1.0, "the first picture stands");
        assert_eq!(run.look(read_until(61, 1000)).shown.grown, 0.0);
        assert!(run.small.is_growing());
        let after = run.seconds(50);
        assert!(after.iter().all(|scene| *scene == after[0] && scene.shown.grown == 1.0), "nothing is drawn again");
        assert!(!run.small.is_growing());
        let at_ms = run.at_ms;
        run.look(read_until(61, at_ms));
        assert!(!run.small.is_growing(), "a picture without a new minute");
    }

    #[test]
    fn the_numbers_of_a_demo_are_never_in_the_ring() {
        let mut run = Run::new();
        assert!(matches!(run.look(picture(Tone::Calm, 0)).shown.ring, Ring::Hour(_)));
        assert_eq!(run.look(News::Picture(Box::new(first_screen()))).shown.ring, Ring::Dots);
        assert_eq!(run.look(News::NoPicture).shown.ring, Ring::Dots);
    }

    /// The second one gets no headline, only "one more". Until now nobody was told.
    #[test]
    fn a_second_trouble_opens_the_line_again_and_the_line_says_that_there_is_one_more() {
        let with = |after_ms: i64, ids: &[&str]| {
            let News::Picture(mut snapshot) = picture(Tone::Critical, after_ms) else { panic!("no picture") };
            snapshot.findings = ids.iter().map(|id| Finding { id: (*id).to_owned(), ..loud() }).collect();
            snapshot.headline.link = Some(HeadlineLink::Finding { id: ids[0].to_owned(), opened_at: loud().started_at });
            let count = MessageParam::Count(ids.len() as f64 - 1.0);
            snapshot.headline.detail = (ids.len() > 1).then(|| Message { key: MORE.to_owned(), params: Some([("count".to_owned(), count)].into()) });
            News::Picture(snapshot)
        };
        let mut run = Run::new();
        assert!(is_line(&mut run, with(0, &["one"])));
        read_it(&mut run);
        assert!(!is_line(&mut run, with(1000, &["one"])));
        let line = run.look(with(2000, &["one", "two"]));
        assert!(line.growth.is_some() && line.sentence.ends_with("그 밖에 1개가 더 있어요"), "{}", line.sentence);
        read_it(&mut run);
        assert!(!is_line(&mut run, with(3000, &["two", "one"])), "they only changed places");
        assert!(!is_line(&mut run, with(4000, &["two"])), "one is over");
    }

    fn loud() -> Finding {
        let findings = scenes().into_iter().flat_map(|scene| scene.steps).flat_map(|step| step.expected.findings);
        findings.into_iter().find(|one| one.severity == Severity::Critical && one.status == FindingStatus::Open).unwrap()
    }

    #[test]
    fn a_trouble_that_nobody_can_see_any_more_does_not_vanish_without_a_word() {
        let mut run = Run::new();
        assert!(is_line(&mut run, failing_in("one", 0, 3.0)));
        read_it(&mut run);
        let lines = |scenes: Vec<Scene>| scenes.iter().filter(|scene| scene.growth.is_some()).count();
        assert_eq!(lines(run.seconds(170)), 0);
        let later = run.seconds(100);
        let told = later.iter().find(|scene| scene.growth.is_some()).unwrap();
        assert_eq!((told.shown.state, told.sentence.as_str()), (State::Unknown, text(Locale::Ko, "connect.home.late")));
        read_it(&mut run);
        assert_eq!(lines(run.seconds(600)), 0, "once is enough");
    }

    #[test]
    fn a_trouble_that_can_be_seen_again_soon_closes_the_line_about_not_knowing() {
        let mut run = Run::new();
        assert!(is_line(&mut run, failing_in("one", 0, 3.0)));
        read_it(&mut run);
        run.look(News::NoPicture);
        let lines: Vec<bool> = (0..70).map(|_| is_line(&mut run, News::NoPicture)).collect();
        assert_eq!((lines[0], lines[69]), (false, true));
        let at_ms = run.at_ms;
        assert!(!is_line(&mut run, failing_in("one", at_ms, 3.0)), "it was told before");
    }

    #[test]
    fn a_trouble_without_a_finding_that_was_away_unseen_is_told_again() {
        let mut run = Run::new();
        assert!(is_line(&mut run, failing_in("one", 0, 3.0)));
        read_it(&mut run);
        for _ in 0..301 {
            run.look(News::NoPicture);
        }
        read_it(&mut run);
        let at_ms = run.at_ms;
        assert!(is_line(&mut run, failing_in("one", at_ms, 3.0)));
    }

    /// A picture of now in which nobody can say how it is, with this finding
    fn unsure(after_ms: i64, finding: Finding) -> News {
        let News::Picture(mut snapshot) = picture(Tone::Unknown, after_ms) else { panic!("no picture") };
        snapshot.findings = vec![finding];
        News::Picture(snapshot)
    }

    fn told_of(finding: &Finding) -> Run {
        let mut run = Run::new();
        let News::Picture(mut snapshot) = picture(Tone::Critical, 0) else { panic!("no picture") };
        snapshot.findings = vec![finding.clone()];
        snapshot.headline.link = Some(HeadlineLink::Finding { id: finding.id.clone(), opened_at: finding.started_at.clone() });
        assert!(is_line(&mut run, News::Picture(snapshot)));
        read_it(&mut run);
        run
    }

    #[test]
    fn a_trouble_that_is_over_or_known_is_not_told_as_lost() {
        let at = Some(iso(NOW_MS));
        for (finding, is_told) in [
            (Finding { status: FindingStatus::Resolved, ..loud() }, false),
            (Finding { acknowledged_at: at.clone(), ..loud() }, false),
            (Finding { unconfirmed_since: at, ..loud() }, true),
        ] {
            let mut run = told_of(&loud());
            let lines = (0..90).filter(|_| {
                let at_ms = run.at_ms;
                is_line(&mut run, unsure(at_ms, finding.clone()))
            });
            assert_eq!(lines.count() > 0, is_told, "{:?}", finding.status);
        }
    }

    #[test]
    fn a_provider_that_comes_and_goes_opens_the_line_once() {
        let mut run = Run::new();
        assert!(is_line(&mut run, failing_in("one", 0, 3.0)));
        read_it(&mut run);
        let mut opened = 0;
        for _ in 0..4 {
            let lines = (0..90).filter(|_| is_line(&mut run, News::NoPicture)).count();
            opened += u32::from(lines > 0);
            read_it(&mut run);
            let at_ms = run.at_ms;
            assert!(!is_line(&mut run, failing_in("one", at_ms, 3.0)));
        }
        assert_eq!(opened, 1);
    }

    #[test]
    fn what_was_read_just_now_keeps_its_colours_also_if_nobody_can_judge_it() {
        let mut run = Run::new();
        let old = |scene: Scene| (scene.shown.state, scene.shown.is_old);
        assert_eq!(old(run.look(picture(Tone::Unknown, 0))), (State::Unknown, false));
        assert_eq!(old(run.seconds(200).pop().unwrap()), (State::Unknown, true));
    }

    #[test]
    fn not_knowing_is_no_news_where_nothing_was_wrong() {
        let mut run = Run::new();
        run.look(picture(Tone::Calm, 0));
        assert!((0..400).all(|_| !is_line(&mut run, News::NoPicture)));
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
