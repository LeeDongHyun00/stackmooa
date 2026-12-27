//! What time it is for the provider. The clock of this PC can be wrong by hours, in both directions, and everything that is read
//! and stored goes by the time of whoever wrote it.

use crate::budget::Moment;

/// A clock that is wrong by less than this does no harm: a minute is asked about that long after it ended.
pub const SLACK_MS: i64 = 60_000;
/// Without an answer for so long the clock of this PC has to do.
const PATIENCE_MS: i64 = 60_000;

#[derive(Debug, Clone, Copy)]
struct Heard {
    /// How far the clock of this PC is ahead, negative if it is behind
    ahead_ms: i64,
    /// Between the clock of this PC and the one that never jumps. If it changes, somebody set the clock.
    apart_ms: i64,
}

#[derive(Debug, Default)]
pub struct Hands {
    heard: Option<Heard>,
    /// Since when nobody has told the time, on the clock that never jumps
    waiting_since_ms: Option<i64>,
}

impl Hands {
    /// An answer came. `ahead_ms`: the difference, if the answer carried a date
    pub fn hear(&mut self, ahead_ms: Option<i64>, now: Moment) {
        let before = self.ahead_ms(now).unwrap_or(0);
        let ahead_ms = ahead_ms.filter(|ahead| (ahead - before).abs() >= SLACK_MS).unwrap_or(before);
        *self = Self { heard: Some(Heard { ahead_ms, apart_ms: apart_ms(now) }), waiting_since_ms: None };
    }

    /// Now, on the clock of the provider. As long as nobody told it, on the one of this PC.
    pub fn right(&self, now: Moment) -> Moment {
        Moment { wall_ms: now.wall_ms - self.ahead_ms(now).unwrap_or(0), ..now }
    }

    /// Whether the time can be used for what can't be asked again. False until the first answer after the start or after somebody
    /// set the clock, but not for ever: the provider may be down.
    pub fn are_set(&mut self, now: Moment) -> bool {
        if self.ahead_ms(now).is_some() {
            return true;
        }
        now.mono_ms - *self.waiting_since_ms.get_or_insert(now.mono_ms) >= PATIENCE_MS
    }

    fn ahead_ms(&self, now: Moment) -> Option<i64> {
        self.heard.filter(|heard| (apart_ms(now) - heard.apart_ms).abs() < SLACK_MS).map(|heard| heard.ahead_ms)
    }
}

fn apart_ms(now: Moment) -> i64 {
    now.wall_ms - now.mono_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * SLACK_MS;
    const NOW: Moment = Moment { wall_ms: 1_796_083_200_000, mono_ms: 5000 };

    #[test]
    fn a_wrong_clock_is_put_right_in_both_directions() {
        for ahead in [2 * HOUR, -2 * HOUR] {
            let mut hands = Hands::default();
            assert_eq!(hands.right(NOW), NOW);
            hands.hear(Some(ahead), NOW);
            assert_eq!(hands.right(NOW), Moment { wall_ms: NOW.wall_ms - ahead, ..NOW });
            hands.hear(None, NOW);
            hands.hear(Some(ahead + 5000), NOW);
            assert_eq!(hands.right(NOW).wall_ms, NOW.wall_ms - ahead, "an answer that took a few seconds moves nothing");
        }
    }

    #[test]
    fn nobody_waits_for_ever_to_be_told_the_time() {
        let mut hands = Hands::default();
        let later = |ms| Moment { wall_ms: NOW.wall_ms + ms, mono_ms: NOW.mono_ms + ms };
        assert_eq!([0, 59_999, 60_000].map(|ms| hands.are_set(later(ms))), [false, false, true]);
        hands.hear(None, later(60_000));
        assert!(hands.are_set(later(HOUR)));
        assert!(!hands.are_set(Moment { wall_ms: NOW.wall_ms, ..later(HOUR) }), "somebody set the clock");
    }

    #[test]
    fn a_difference_of_seconds_is_none() {
        let mut hands = Hands::default();
        hands.hear(Some(59_000), NOW);
        assert_eq!(hands.right(NOW), NOW);
    }

    #[test]
    fn what_was_known_is_over_once_somebody_sets_the_clock() {
        let mut hands = Hands::default();
        hands.hear(Some(2 * HOUR), NOW);
        let set = Moment { wall_ms: NOW.wall_ms - 2 * HOUR + 5000, mono_ms: NOW.mono_ms + 5000 };
        assert_eq!(hands.right(set), set);
        hands.hear(Some(300), set);
        assert_eq!(hands.right(set), set);
    }
}
