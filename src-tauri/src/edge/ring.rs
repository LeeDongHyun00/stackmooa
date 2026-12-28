//! From the counted hour of a place to its ring: which ticks there are, how long they are, what failed and what was never read.
//! The rules are those of the rings on the map (src/features/town/ring.ts). Here a minute is little more than a pixel wide, so the ticks lie side by side as one band.
//! The hour ends where a clock has its minute now, and an empty piece parts now from an hour ago.

use std::f32::consts::TAU;

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::values::{Color, RIM, RING};
use crate::contracts::common::IsoTime;
use crate::contracts::screen::{CountedHour, HomeSnapshot};

const MINUTE_MS: i64 = 60_000;
const MINUTES: usize = 60;
/// The empty piece is as wide as so many minutes.
const GAP: usize = 4;
/// What failed is shown from this share on. A single failure is an everyday thing, so it has to be at least half of its minute.
const FAILED_SHARE: f32 = 0.05;
const FAILED_ALONE: f32 = 0.5;
/// A tick is at most this much longer or shorter than an ordinary one.
const BEND: f32 = 0.59;
/// The edge follows the hour, not every single minute: so many minutes on both sides count too.
const AROUND: usize = 4;

/// Lengths in parts of an ordinary tick
const NOBODY: f32 = 0.3;
const FAILED_FROM: f32 = 0.5;
const FAILED_TO: f32 = 1.6;
const HOLLOW: f32 = 1.1;

const DOTS: f32 = 24.0;
const DOT: f32 = 1.25;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Not read yet, but it can still come
    NotYet,
    /// Read, and nobody came
    Nobody,
    /// Read, and somebody came. 1 is an ordinary minute.
    Came { length: f32 },
    /// More than a few of those who came met a failure.
    Failed { length: f32 },
    /// Not read, and it never will be. The run of such minutes it belongs to
    Lost { from: usize, to: usize },
}

/// One minute of the ring
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tick {
    kind: Kind,
    /// It was not there in the picture before.
    is_new: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hour {
    place: String,
    read_ms: i64,
    /// Where the first minute begins, in turns from the top
    zero: f32,
    ticks: Vec<Tick>,
    is_unread: bool,
}

/// What the ring can say about the requests
#[derive(Debug, Clone, PartialEq)]
pub enum Ring {
    Hour(Hour),
    /// Requests are not counted here.
    Rim,
    /// They are counted, and the first ones are on their way. Also where there is no service to count for.
    Dots,
}

/// Colours of the ring
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inks {
    pub now: Color,
    /// An hour ago
    pub old: Color,
    pub failed: Color,
    pub lost: Color,
}

impl Ring {
    /// The hour of the place that the headline speaks of. `ahead_min`: how far the clock of this PC is ahead of UTC
    pub fn of(snapshot: &HomeSnapshot, ahead_min: i64, before: &Self) -> Self {
        let glance = &snapshot.glance;
        let Some(hour) = glance.ring.as_ref().and_then(|place| glance.hours.iter().find(|hour| hour.place == *place)) else { return Self::Rim };
        let is_unread = glance.unread.iter().any(|one| one.place == hour.place);
        match Hour::of(hour, is_unread, ahead_min, before) {
            Some(hour) if hour.ticks.iter().any(|tick| tick.kind != Kind::NotYet) => Self::Hour(hour),
            Some(_) => Self::Dots,
            None => Self::Rim,
        }
    }

    /// The place can't be read now.
    pub fn is_unread(&self) -> bool {
        matches!(self, Self::Hour(hour) if hour.is_unread)
    }

    pub fn has_new(&self) -> bool {
        matches!(self, Self::Hour(hour) if hour.ticks.iter().any(|tick| tick.is_new))
    }

    /// The colour at a distance from the middle and a turn from the top. `grown`: how far the new ticks have come out, 0 to 1
    pub fn color_at(&self, far: f32, turn: f32, grown: f32, inks: &Inks) -> Option<Color> {
        match self {
            Self::Hour(hour) => hour.color_at(far, turn, grown, inks),
            Self::Rim => ((far - RING.middle()).abs() <= RIM / 2.0).then_some(inks.now),
            Self::Dots => {
                let aside = ((turn * DOTS).fract() - 0.5) / DOTS * TAU * far;
                (aside.hypot(far - RING.middle()) <= DOT).then_some(inks.lost)
            }
        }
    }
}

impl Hour {
    /// None if its times can't be read.
    fn of(hour: &CountedHour, is_unread: bool, ahead_min: i64, before: &Ring) -> Option<Self> {
        let step_ms = i64::from(hour.step_sec) * 1000;
        let wide = usize::try_from(step_ms / MINUTE_MS).ok().filter(|wide| (1..=MINUTES).contains(wide))?;
        // With one value an hour that is the newest hour that was counted, which at a full hour is the second of the two.
        let skipped = if wide == MINUTES { hour.requests.iter().rposition(Option::is_some).unwrap_or(0) } else { 0 };
        let first_ms = ms(&hour.start)? + i64::try_from(skipped).ok()? * step_ms;
        let read_ms = ms(&hour.read_to)?;
        let read_before = match before {
            Ring::Hour(before) if before.place == hour.place.0 => before.read_ms,
            _ => i64::MAX,
        };
        let shown = MINUTES / wide;
        let requests: Vec<_> = hour.requests.iter().skip(skipped).take(shown).copied().collect();
        let usual = usual_of(hour, &requests, wide);
        let ticks = requests.iter().enumerate().flat_map(|(index, count)| {
            let end_ms = first_ms + i64::try_from(index + 1).unwrap_or(i64::MAX / step_ms) * step_ms;
            let failed = hour.failed.get(skipped + index).copied().flatten().unwrap_or(0);
            let kind = match *count {
                None if end_ms > read_ms && !is_unread => Kind::NotYet,
                None => Kind::Lost { from: 0, to: 0 },
                Some(0) => Kind::Nobody,
                Some(count) if is_failure(failed, count) => Kind::Failed { length: length_of(count, usual) },
                Some(count) => Kind::Came { length: length_of(count, usual) },
            };
            std::iter::repeat_n(Tick { kind, is_new: end_ms > read_before && !matches!(kind, Kind::NotYet | Kind::Lost { .. }) }, wide)
        });
        let ticks = joined(&if wide == 1 { evened(&ticks.collect::<Vec<_>>()) } else { ticks.collect() });
        let minute = (first_ms / MINUTE_MS + ahead_min).rem_euclid(60);
        Some(Self { place: hour.place.0.clone(), read_ms, zero: minute as f32 / MINUTES as f32 + turns(GAP as f32), ticks, is_unread })
    }

    fn color_at(&self, far: f32, turn: f32, grown: f32, inks: &Inks) -> Option<Color> {
        let along = (turn - self.zero).rem_euclid(1.0) * (MINUTES + GAP) as f32;
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "it lies between 0 and 64")]
        let index = along as usize;
        let tick = self.ticks.get(index)?;
        let up = (far - RING.inner) / RING.thick;
        let is_within = |from: f32, to: f32| (from..=if tick.is_new { to * grown } else { to }).contains(&up);
        let aged = || inks.old.mixed(inks.now, (index as f32 + 0.5) / MINUTES as f32);
        match tick.kind {
            Kind::NotYet => None,
            Kind::Nobody => is_within(0.0, NOBODY).then(aged),
            Kind::Came { length } => is_within(0.0, length).then(aged),
            Kind::Failed { .. } if is_within(FAILED_FROM, FAILED_TO) => Some(inks.failed),
            Kind::Failed { length } => is_within(0.0, length.min(FAILED_FROM)).then(aged),
            Kind::Lost { from, to } => {
                let aside = turns((along - from as f32).min(to as f32 - along)) * TAU * far;
                let edge = aside.min(up * RING.thick).min((1.0 - up) * RING.thick);
                (0.0..=HOLLOW).contains(&edge).then_some(inks.lost)
            }
        }
    }
}

fn turns(minutes: f32) -> f32 {
    minutes / (MINUTES + GAP) as f32
}

/// While the usual isn't learned, a minute is held against the others in which somebody came. Below one request there is no more or less.
fn usual_of(hour: &CountedHour, requests: &[Option<u32>], wide: usize) -> f32 {
    let came: Vec<f32> = requests.iter().flatten().filter(|count| **count > 0).map(|count| *count as f32).collect();
    #[expect(clippy::cast_possible_truncation, reason = "nobody counts that many requests a minute")]
    let learned = hour.usual_per_minute.filter(|_| hour.is_as_usual).map(|usual| usual as f32 * wide as f32);
    learned.unwrap_or_else(|| came.iter().sum::<f32>() / came.len().max(1) as f32).max(1.0)
}

/// Few requests more or less are no news, so a rare tick is pulled towards the ordinary length.
fn length_of(count: u32, usual: f32) -> f32 {
    let calmer = 2.0 * usual.sqrt();
    1.0 + ((count as f32 + calmer) / (usual + calmer) - 1.0).clamp(-BEND, BEND)
}

fn is_failure(failed: u32, count: u32) -> bool {
    let share = failed as f32 / count as f32;
    if failed > 1 { share > FAILED_SHARE } else { share >= FAILED_ALONE }
}

fn evened(ticks: &[Tick]) -> Vec<Tick> {
    let length_at = |index: usize| match ticks[index].kind {
        Kind::Came { length } => Some(length),
        _ => None,
    };
    let evened = |(index, tick): (usize, &Tick)| {
        let Kind::Came { .. } = tick.kind else { return *tick };
        let near: Vec<f32> = (index.saturating_sub(AROUND)..=(index + AROUND).min(ticks.len() - 1)).filter_map(length_at).collect();
        Tick { kind: Kind::Came { length: near.iter().sum::<f32>() / near.len() as f32 }, ..*tick }
    };
    ticks.iter().enumerate().map(evened).collect()
}

/// Lost minutes beside each other are one hollow piece.
fn joined(ticks: &[Tick]) -> Vec<Tick> {
    let is_lost = |tick: &Tick| matches!(tick.kind, Kind::Lost { .. });
    let run = |(index, tick): (usize, &Tick)| {
        if !is_lost(tick) {
            return *tick;
        }
        let from = ticks[..index].iter().rposition(|one| !is_lost(one)).map_or(0, |last| last + 1);
        let to = ticks[index..].iter().position(|one| !is_lost(one)).map_or(ticks.len(), |next| index + next);
        Tick { kind: Kind::Lost { from, to }, ..*tick }
    };
    ticks.iter().enumerate().map(run).collect()
}

fn ms(at: &IsoTime) -> Option<i64> {
    let moment = OffsetDateTime::parse(&at.0, &Rfc3339).ok()?;
    i64::try_from(moment.unix_timestamp_nanos() / 1_000_000).ok()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::contracts::common::NodeId;
    use crate::demo::tests::first_screen;

    const INKS: Inks = Inks { now: Color(0, 0, 0, 1.0), old: Color(100, 100, 100, 1.0), failed: Color(255, 0, 0, 1.0), lost: Color(0, 0, 255, 1.0) };

    fn at(minute: i64) -> IsoTime {
        // 2026-01-01, 5:00 UTC
        IsoTime(OffsetDateTime::from_unix_timestamp(1_767_243_600 + minute * 60).unwrap().format(&Rfc3339).unwrap())
    }

    /// An hour from 5:00 to 6:00 in which 10 requests a minute are usual
    pub fn hour_of(requests: Vec<Option<u32>>) -> CountedHour {
        CountedHour {
            place: NodeId("a".to_owned()),
            start: at(0),
            step_sec: 60,
            failed: requests.iter().map(|one| one.map(|_| 0)).collect(),
            requests,
            read_to: at(60),
            usual_per_minute: Some(10.0),
            is_as_usual: true,
        }
    }

    pub fn minutes(value: impl Fn(usize) -> Option<u32>) -> Vec<Option<u32>> {
        (0..60).map(value).collect()
    }

    fn ticks_of(hour: &CountedHour, is_unread: bool) -> Vec<Kind> {
        Hour::of(hour, is_unread, 0, &Ring::Dots).unwrap().ticks.into_iter().map(|tick| tick.kind).collect()
    }

    fn length(kind: Kind) -> f32 {
        let (Kind::Came { length } | Kind::Failed { length }) = kind else { panic!("nobody came: {kind:?}") };
        length
    }

    /// What is seen in the middle of a minute, from the inner edge outwards
    fn seen(hour: &CountedHour, minute: f32, up: f32) -> Option<Color> {
        let ring = Hour::of(hour, false, 0, &Ring::Dots).unwrap();
        ring.color_at(RING.inner + up * RING.thick, ring.zero + turns(minute + 0.5), 1.0, &INKS)
    }

    #[test]
    fn a_busy_time_is_longer_a_quiet_one_shorter_and_none_leaves_the_plate() {
        let ticks = ticks_of(&hour_of(minutes(|i| Some([10, 20, 5, 1_000_000][i / 15]))), false);
        assert_eq!(length(ticks[3]), 1.0);
        assert!(length(ticks[22]) > 1.0 && length(ticks[37]) < 1.0);
        assert!(length(ticks[59]) <= 1.0 + BEND);
    }

    #[test]
    fn nobody_came_not_yet_and_never_read_are_three_different_things() {
        let hour = CountedHour { read_to: at(57), ..hour_of(minutes(|i| if (3..6).contains(&i) || i >= 57 { None } else { Some(0) })) };
        let ticks = ticks_of(&hour, false);
        assert_eq!((ticks[0], ticks[4], ticks[58]), (Kind::Nobody, Kind::Lost { from: 3, to: 6 }, Kind::NotYet));
        assert_eq!(ticks_of(&hour, true)[58], Kind::Lost { from: 57, to: 60 }, "what is missing isn't on its way while the place can't be read");
        assert!(seen(&hour, 0.0, 0.15).is_some() && seen(&hour, 0.0, 0.6).is_none(), "low");
        assert_eq!((seen(&hour, 4.0, 0.05), seen(&hour, 4.0, 0.5)), (Some(INKS.lost), None), "hollow");
        assert_eq!(seen(&hour, 58.0, 0.1), None, "empty");
    }

    #[test]
    fn only_minutes_in_which_a_share_failed_break_out_of_the_ring() {
        let mut hour = hour_of(minutes(|i| Some(if i == 2 { 100 } else { 10 })));
        assert!((0..60).all(|minute| seen(&hour, minute as f32, 1.4).is_none()), "nothing is made up");
        for (minute, failed) in [(1, 5), (2, 2), (3, 1)] {
            hour.failed[minute] = Some(failed);
        }
        let red: Vec<usize> = (0..60).filter(|minute| seen(&hour, *minute as f32, 1.4) == Some(INKS.failed)).collect();
        assert_eq!(red, [1]);
        let alone = CountedHour { failed: minutes(|i| Some(u32::from(i == 9))), ..hour_of(minutes(|i| Some(u32::from(i % 9 == 0)))) };
        assert_eq!(seen(&alone, 9.0, 1.4), Some(INKS.failed), "the only request of a minute");
    }

    #[test]
    fn a_few_requests_are_ordinary_also_before_the_usual_is_known() {
        for usual_per_minute in [None, Some(0.05)] {
            let hour = CountedHour { usual_per_minute, ..hour_of(minutes(|i| Some(u32::from([5, 20, 44].contains(&i))))) };
            assert_eq!([5, 20, 44].map(|minute| length(ticks_of(&hour, false)[minute])), [1.0; 3]);
        }
    }

    #[test]
    fn nothing_is_held_against_a_usual_that_the_hour_is_not_known_to_keep_to() {
        let half = hour_of(minutes(|_| Some(5)));
        assert!(length(ticks_of(&half, false)[0]) < 1.0);
        assert_eq!(length(ticks_of(&CountedHour { is_as_usual: false, ..half }, false)[0]), 1.0);
    }

    #[test]
    fn now_stands_where_a_clock_has_its_minute() {
        // It ends at 6:20 or, where the clock is half an hour ahead, at 6:50.
        for (ahead_min, end) in [(0, 20.0 / 60.0), (540, 20.0 / 60.0), (330, 50.0 / 60.0)] {
            let hour = CountedHour { start: at(20), read_to: at(80), ..hour_of(minutes(|_| Some(10))) };
            let ring = Hour::of(&hour, false, ahead_min, &Ring::Dots).unwrap();
            let far = RING.inner + 1.0;
            assert!(ring.color_at(far, end - 0.005, 1.0, &INKS).is_some(), "{ahead_min}");
            assert!(ring.color_at(far, end + 0.005, 1.0, &INKS).is_none(), "{ahead_min}: here is the gap");
            assert!(ring.color_at(far, end + turns(4.0) + 0.005, 1.0, &INKS).is_some(), "{ahead_min}: an hour ago");
        }
    }

    #[test]
    fn coarser_times_fill_the_same_ring_and_of_two_hours_the_newest_counted_is_shown() {
        let five = CountedHour { step_sec: 300, ..hour_of(vec![Some(50); 12]) };
        assert_eq!(ticks_of(&five, false), [Kind::Came { length: 1.0 }; 60]);
        let hours = |requests: [Option<u32>; 2], read: i64| CountedHour { step_sec: 3600, read_to: at(read), ..hour_of(requests.to_vec()) };
        assert_eq!(length(ticks_of(&hours([Some(600), None], 60), false)[0]), 1.0);
        let failing = CountedHour { failed: vec![Some(0), Some(300)], ..hours([Some(600), Some(600)], 120) };
        assert_eq!(ticks_of(&failing, false), [Kind::Failed { length: 1.0 }; 60]);
    }

    #[test]
    fn a_minute_that_was_just_read_comes_out_and_the_others_stand() {
        let before = Ring::Hour(Hour::of(&hour_of(minutes(|_| Some(10))), false, 0, &Ring::Dots).unwrap());
        assert!(!before.has_new(), "the first picture simply stands there");
        let next = CountedHour { start: at(1), read_to: at(61), ..hour_of(minutes(|_| Some(10))) };
        let ring = Hour::of(&next, false, 0, &before).unwrap();
        assert_eq!(ring.ticks.iter().filter(|tick| tick.is_new).count(), 1);
        let seen = |minute: f32, grown: f32| ring.color_at(RING.inner + 0.8 * RING.thick, ring.zero + turns(minute), grown, &INKS).is_some();
        assert_eq!([seen(59.5, 0.0), seen(59.5, 1.0), seen(58.5, 0.0)], [false, true, true]);
        let other = CountedHour { place: NodeId("b".to_owned()), ..next };
        assert!(!Ring::Hour(Hour::of(&other, false, 0, &before).unwrap()).has_new(), "another place is another ring");
    }

    #[test]
    fn what_was_not_read_never_comes_out() {
        let hour = |start: i64| CountedHour { start: at(start), read_to: at(40), ..hour_of(minutes(|i| (i < 40).then_some(10))) };
        let before = Ring::Hour(Hour::of(&hour(0), true, 0, &Ring::Dots).unwrap());
        assert!(before.is_unread() && !Ring::Hour(Hour::of(&hour(0), true, 0, &before).unwrap()).has_new());
    }

    #[test]
    fn a_place_without_counts_has_a_rim_and_one_that_waits_has_dots() {
        let mut snapshot = first_screen();
        assert!(matches!(Ring::of(&snapshot, 0, &Ring::Dots), Ring::Hour(_)));
        snapshot.glance.hours = vec![CountedHour { read_to: at(-9), ..hour_of(vec![None; 60]) }];
        snapshot.glance.ring = Some(NodeId("a".to_owned()));
        assert_eq!(Ring::of(&snapshot, 0, &Ring::Dots), Ring::Dots);
        snapshot.glance.ring = None;
        assert_eq!(Ring::of(&snapshot, 0, &Ring::Dots), Ring::Rim);
    }

    #[test]
    fn what_makes_no_sense_draws_no_hour() {
        for (step_sec, start) in [(0, at(0)), (7200, at(0)), (60, IsoTime("yesterday".to_owned()))] {
            assert_eq!(Hour::of(&CountedHour { step_sec, start, ..hour_of(minutes(|_| Some(1))) }, false, 0, &Ring::Dots), None);
        }
        let empty = Hour::of(&hour_of(Vec::new()), false, 0, &Ring::Dots).unwrap();
        assert_eq!(empty.color_at(RING.middle(), 0.3, 1.0, &INKS), None);
    }
}
