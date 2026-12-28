//! Brings a scene onto the window. It alone knows what stands there, so that nothing old stays.

use super::draw::{Pen, Picture};
use super::place::Area;
use super::small::Scene;

/// What the window can do
pub trait Glass {
    /// False if the picture was refused. The one before it may still stand there.
    fn show(&self, picture: &Picture, area: Area) -> bool;
    fn hide(&self);
    /// Above all other windows
    fn raise(&self);
    /// For those who don't see the picture
    fn say(&self, words: &str);
    fn set_moving(&self, is_moving: bool);
}

#[derive(Default)]
pub struct Stage {
    seen: Option<Scene>,
    is_moving: bool,
}

impl Stage {
    /// Windows may have moved or covered the window. The next scene is drawn again in any case.
    pub fn renew(&mut self, glass: &impl Glass) {
        self.seen = None;
        glass.raise();
    }

    pub fn show(&mut self, scene: Option<Scene>, is_moving: bool, pen: &Pen, glass: &impl Glass) {
        if is_moving != self.is_moving {
            self.is_moving = is_moving;
            glass.set_moving(is_moving);
        }
        let Some(scene) = scene else {
            // Whatever is remembered here: if there is nothing to show, nothing may stand there.
            glass.hide();
            self.seen = None;
            return;
        };
        if self.seen.as_ref() == Some(&scene) {
            return;
        }
        if !glass.show(&scene.draw(pen), scene.area) {
            // The picture before is no longer true. The next look tries again.
            glass.hide();
            self.seen = None;
            return;
        }
        // Only now: a screen reader that hangs may not keep an old picture standing.
        glass.say(&scene.sentence);
        // Another window that is always on top may have come. The line is there to be read.
        if scene.growth.is_some() && self.seen.as_ref().is_none_or(|before| before.growth.is_none() || before.sentence != scene.sentence) {
            glass.raise();
        }
        self.seen = Some(scene);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::edge::draw::{Growth, Shown};
    use crate::edge::ring::Ring;
    use crate::home::now::State;

    /// Does what the real window does, and notes it.
    #[derive(Default)]
    struct Pane {
        stands: RefCell<Option<Area>>,
        said: RefCell<String>,
        drawn: Cell<u32>,
        raised: Cell<u32>,
        refuses: Cell<bool>,
    }

    impl Glass for Pane {
        fn show(&self, _: &Picture, area: Area) -> bool {
            self.drawn.set(self.drawn.get() + 1);
            if self.refuses.get() {
                return false;
            }
            *self.stands.borrow_mut() = Some(area);
            true
        }
        fn hide(&self) {
            *self.stands.borrow_mut() = None;
        }
        fn raise(&self) {
            self.raised.set(self.raised.get() + 1);
        }
        fn say(&self, words: &str) {
            words.clone_into(&mut self.said.borrow_mut());
        }
        fn set_moving(&self, _: bool) {}
    }

    impl Pane {
        fn is_there(&self) -> bool {
            self.stands.borrow().is_some()
        }
    }

    fn scene(state: State, growth: Option<Growth>) -> Scene {
        let area = Area { left: 0, top: 0, right: 56, bottom: 56 };
        Scene { area, shown: Shown { state, ring: Ring::Rim, grown: 1.0, is_old: false, is_dark: false }, sentence: format!("{state:?}"), growth, scale: 1.0 }
    }

    #[test]
    fn nothing_stays_when_there_is_nothing_to_show_whatever_happened_before() {
        let (mut stage, pane, pen) = (Stage::default(), Pane::default(), Pen::new().unwrap());
        for is_renewed in [false, true] {
            stage.show(Some(scene(State::Fine, None)), false, &pen, &pane);
            assert!(pane.is_there());
            if is_renewed {
                // A game changes the resolution, and in the same moment it fills the screen.
                stage.renew(&pane);
            }
            stage.show(None, false, &pen, &pane);
            assert!(!pane.is_there(), "{is_renewed}");
        }
    }

    #[test]
    fn a_refused_picture_leaves_nothing_standing_and_is_tried_again() {
        let (mut stage, pane, pen) = (Stage::default(), Pane::default(), Pen::new().unwrap());
        stage.show(Some(scene(State::Fine, None)), false, &pen, &pane);
        pane.refuses.set(true);
        stage.show(Some(scene(State::Unknown, None)), false, &pen, &pane);
        assert!(!pane.is_there());
        pane.refuses.set(false);
        stage.show(Some(scene(State::Unknown, None)), false, &pen, &pane);
        assert!(pane.is_there());
        assert_eq!(*pane.said.borrow(), "Unknown");
    }

    #[test]
    fn the_same_scene_is_drawn_once_and_again_only_if_windows_changed_something() {
        let (mut stage, pane, pen) = (Stage::default(), Pane::default(), Pen::new().unwrap());
        for _ in 0..5 {
            stage.show(Some(scene(State::Fine, None)), false, &pen, &pane);
        }
        assert_eq!(pane.drawn.get(), 1);
        stage.renew(&pane);
        stage.show(Some(scene(State::Fine, None)), false, &pen, &pane);
        assert_eq!(pane.drawn.get(), 2);
    }

    #[test]
    fn a_line_that_opens_comes_above_all_other_windows() {
        let (mut stage, pane, pen) = (Stage::default(), Pane::default(), Pen::new().unwrap());
        stage.show(Some(scene(State::Failing, None)), false, &pen, &pane);
        assert_eq!(pane.raised.get(), 0);
        for part in [0.0, 0.5, 1.0] {
            stage.show(Some(scene(State::Failing, Some(Growth { part, is_ring_left: false }))), true, &pen, &pane);
        }
        assert_eq!(pane.raised.get(), 1);
        stage.show(Some(scene(State::Warning, Some(Growth { part: 1.0, is_ring_left: false }))), false, &pen, &pane);
        assert_eq!(pane.raised.get(), 2, "another sentence in the open line");
    }
}
