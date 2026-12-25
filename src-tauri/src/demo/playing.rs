//! One scene being played: where it is, whether it runs, and what was pressed. It reads no clock; the caller says what time it is.

use std::time::{Duration, Instant};

use crate::contracts::demo::{DemoScenario, DemoStep, RecordingSize};
use crate::contracts::ipc::{AppError, DemoState};
use crate::demo::pressed::Pressed;
use crate::errors;

pub struct Playing {
    scene: DemoScenario,
    /// Always one of the scene's steps
    step: DemoStep,
    /// Where it was when it last started or stopped
    at: Duration,
    /// Runs since then. `None` while it is paused.
    since: Option<Instant>,
    pub pressed: Pressed,
    /// The numbers of the run and of the picture that the window has to show together with the state
    pub run: u32,
    pub picture: u32,
    /// The size for the recording that the screen has no room for
    pub too_small_for: Option<RecordingSize>,
}

impl Playing {
    /// Runs from the first step.
    pub fn start(scene: DemoScenario, now: Instant) -> Result<Self, AppError> {
        let Some(step) = scene.steps.first().cloned() else {
            log::error!("the demo {} has no steps", scene.id);
            return Err(errors::internal());
        };
        Ok(Self { scene, step, at: Duration::ZERO, since: Some(now), pressed: Pressed::default(), run: 0, picture: 0, too_small_for: None })
    }

    pub fn step(&self) -> &DemoStep {
        &self.step
    }

    pub fn state(&self, now: Instant) -> DemoState {
        let at_ms = u32::try_from(self.position(now).as_millis()).unwrap_or(u32::MAX);
        DemoState {
            run: self.run,
            picture: self.picture,
            id: self.scene.id.clone(),
            title: self.scene.title.clone(),
            service: self.scene.service.clone(),
            duration_ms: self.scene.duration_ms,
            playing: self.since.is_some(),
            at_ms,
            caption: self.step.caption.clone(),
            too_small_for: self.too_small_for.clone(),
        }
    }

    pub fn is_playing(&self) -> bool {
        self.since.is_some()
    }

    /// At the end there is nothing left to play, so it starts over. What was pressed goes too. True if it started over.
    pub fn play(&mut self, now: Instant) -> bool {
        let is_over = self.position(now) >= self.end();
        if is_over {
            self.restart(now);
        } else if self.since.is_none() {
            self.since = Some(now);
        }
        is_over
    }

    pub fn pause(&mut self, now: Instant) {
        self.at = self.position(now);
        self.since = None;
    }

    pub fn restart(&mut self, now: Instant) {
        self.pressed = Pressed::default();
        self.at = Duration::ZERO;
        self.since = Some(now);
        self.follow(now);
    }

    /// Moves on to the step that is due. True if the step changed or the scene came to its end.
    pub fn follow(&mut self, now: Instant) -> bool {
        let position = self.position(now);
        let is_over = self.is_playing() && position >= self.end();
        if is_over {
            self.pause(now);
        }
        let due = self.scene.steps.iter().rev().find(|step| moment(step) <= position);
        let Some(due) = due.filter(|step| step.at_ms != self.step.at_ms) else { return is_over };
        self.step = due.clone();
        true
    }

    /// How long until something changes by itself
    pub fn next_in(&self, now: Instant) -> Option<Duration> {
        self.since?;
        let position = self.position(now);
        let next = self.scene.steps.iter().map(moment).find(|at| *at > position).unwrap_or_else(|| self.end()).min(self.end());
        Some(next.saturating_sub(position))
    }

    fn position(&self, now: Instant) -> Duration {
        let passed = self.since.map_or(Duration::ZERO, |since| now.saturating_duration_since(since));
        (self.at + passed).min(self.end())
    }

    fn end(&self) -> Duration {
        Duration::from_millis(self.scene.duration_ms.into())
    }
}

fn moment(step: &DemoStep) -> Duration {
    Duration::from_millis(step.at_ms.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::tests::scenes;

    const MS: Duration = Duration::from_millis(1);

    fn playing(id: &str, now: Instant) -> Playing {
        Playing::start(scenes().into_iter().find(|one| one.id == id).unwrap(), now).unwrap()
    }

    #[test]
    fn plays_every_scene_step_by_step_to_its_end() {
        for scene in scenes() {
            let start = Instant::now();
            let mut playing = Playing::start(scene.clone(), start).unwrap();
            let (mut now, mut seen) = (start, vec![playing.step().at_ms]);
            while let Some(wait) = playing.next_in(now) {
                assert!(!playing.follow(now + wait - MS), "{}: nothing changes early", scene.id);
                now += wait;
                assert!(playing.follow(now), "{}: something changes when it is due", scene.id);
                seen.push(playing.step().at_ms);
            }
            let mut wanted: Vec<u32> = scene.steps.iter().map(|step| step.at_ms).collect();
            wanted.extend(wanted.last().copied());
            assert_eq!(seen, wanted, "{}: every step once, then the end", scene.id);
            let end = playing.state(now + MS * 5000);
            assert_eq!((&end.title, &end.service), (&scene.title, &scene.service));
            assert_eq!((end.playing, end.at_ms, &end.caption), (false, scene.duration_ms, &scene.steps.last().unwrap().caption));
        }
    }

    #[test]
    fn a_pause_keeps_the_place() {
        let start = Instant::now();
        let mut playing = playing("normal", start);
        playing.pause(start + MS * 1500);
        playing.pause(start + MS * 4000);
        assert_eq!((playing.state(start + MS * 90_000).at_ms, playing.next_in(start)), (1500, None));
        assert!(!playing.follow(start + MS * 90_000));
        let again = start + MS * 90_000;
        playing.play(again);
        playing.play(again + MS * 100);
        let state = playing.state(again + MS * 500);
        assert_eq!((state.playing, state.at_ms), (true, 2000), "pressing play twice changes nothing");
    }

    #[test]
    fn a_computer_that_slept_goes_straight_to_the_step_that_is_due() {
        let start = Instant::now();
        let mut playing = playing("normal", start);
        let last = playing.scene.steps.last().unwrap().at_ms;
        assert!(playing.follow(start + MS * (last + 1)));
        assert_eq!(playing.step().at_ms, last);
    }

    #[test]
    fn play_at_the_end_and_restart_begin_again() {
        let play = |playing: &mut Playing, now| assert!(playing.play(now), "it says that it started over");
        for again in [play, Playing::restart] {
            let start = Instant::now();
            let mut playing = playing("normal", start);
            let end = start + MS * 1_000_000;
            playing.follow(end);
            again(&mut playing, end);
            let state = playing.state(end + MS);
            assert_eq!((state.playing, state.at_ms, playing.step().at_ms), (true, 1, 0));
        }
    }
}
