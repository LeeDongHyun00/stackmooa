//! What the small window does, without a window: what is there and what happened goes in, the scene to show comes out.

use super::draw::{Growth, Pen, Picture, Shown};
use super::place::{Area, Front, Screen, Spot, held_at, is_full, place, screen_of, spot_at};
use super::size::{Happened, Size, Sizes};
use super::values::{GROW_MS, JUMP, MEASURES};
use crate::contracts::common::{Message, MessageParam};
use crate::contracts::ipc::Locale;
use crate::contracts::screen::{HeadlineLink, HomeSnapshot};
use crate::home::now::{Moment, Seen, State, Truth, judge};
use crate::texts::{Speech, text};

/// It looks once a second. If it could not do so for this long, the PC slept.
const SLEPT_MS: i64 = 20_000;
/// A trouble that was away from the headline for longer than this is told again. Two that take turns are not.
const TOLD_MS: i64 = 1_800_000;
/// Requests that came longer ago than this do not move the hand.
const FRESH_SEC: usize = 900;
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

/// What makes a trouble another one: the finding, or without one the sentence and its places. Numbers and times change all the while.
#[derive(Debug, Clone, PartialEq)]
struct Trouble {
    state: State,
    link: Option<HeadlineLink>,
    key: String,
    about: Vec<MessageParam>,
}

pub struct Small {
    sizes: Sizes,
    spot: Spot,
    screens: Vec<Screen>,
    wishes: Wishes,
    kept: Option<Kept>,
    truth: Truth,
    /// The troubles that opened the line, and when each last stood in the headline. When all is well they are forgotten.
    told: Vec<(Trouble, i64)>,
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
            told: Vec::new(),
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
        // The same sentence can be about another problem.
        self.tell(steady_ms);
        self.move_hand(past_ms);
    }

    /// A trouble that is new opens the line. One that is only told again, or that nobody can see any more, does not.
    fn tell(&mut self, steady_ms: i64) {
        let trouble = self.trouble();
        if let Some(trouble) = trouble {
            self.told.retain(|(_, last_ms)| steady_ms - last_ms <= TOLD_MS);
            if !self.told.iter().any(|(told, _)| *told == trouble) {
                self.happened(Happened::NeedsSomebody, steady_ms);
            }
            self.told.retain(|(told, _)| *told != trouble);
            self.told.push((trouble, steady_ms));
            return;
        }
        // Nobody knows whether a trouble is over while nothing can be seen. If nobody has read it, it is told again afterwards.
        if self.truth.state != State::Unknown || self.sizes.has_news() {
            self.told.clear();
        }
        self.happened(Happened::IsOver, steady_ms);
    }

    fn trouble(&self) -> Option<Trouble> {
        let Truth { state, sentence } = &self.truth;
        if !matches!(state, State::Warning | State::Failing) {
            return None;
        }
        // Another link leads only to a time, and that moves on.
        let link = self.kept.as_ref().and_then(|kept| kept.snapshot.headline.link.clone()).filter(|link| matches!(link, HeadlineLink::Finding { .. }));
        let (key, about) = if link.is_some() { Default::default() } else { (sentence.key.clone(), places_of(sentence)) };
        Some(Trouble { state: *state, link, key, about })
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
        let Some(screen) = screen_of(&self.spot, &self.screens) else {
            self.grows_since_ms = None;
            return None;
        };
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
    let step = usize::try_from(hour.step_sec).ok().filter(|step| *step > 0)?;
    let last = hour.requests.iter().rev().take(FRESH_SEC.div_ceil(step)).flatten().next()?;
    Some(*last as f32 / step as f32)
}

fn places_of(message: &Message) -> Vec<MessageParam> {
    let is_place = |param: &&MessageParam| matches!(param, MessageParam::Node(_) | MessageParam::Text(_) | MessageParam::Term(_) | MessageParam::Message(_));
    message.params.iter().flat_map(|params| params.values()).filter(is_place).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::common::{IsoTime, Label, NodeId};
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
    fn requests_of_long_ago_move_nothing() {
        let News::Picture(mut snapshot) = picture(Tone::Calm, 0) else { panic!("no picture") };
        let hour = snapshot.glance.hour.as_mut().unwrap();
        hour.step_sec = 300;
        hour.requests = vec![Some(900), None, None, None];
        assert_eq!(requests_per_second(&snapshot), None);
        snapshot.glance.hour.as_mut().unwrap().requests = vec![Some(900), Some(600), None];
        assert_eq!(requests_per_second(&snapshot), Some(2.0));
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
