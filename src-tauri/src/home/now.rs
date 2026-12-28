//! What may be said about right now, wherever it is said: in the small window, and later in the tray. It repeats the headline of the home screen, and it takes "fine" back as soon as nobody can know it any more.

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::contracts::common::{IsoTime, Message, StatusReason};
use crate::contracts::ingest::SourceKind;
use crate::contracts::screen::{HomeSnapshot, Tone};

/// A new picture of the own service comes at least once a minute. An older one tells nothing about now (the same as in src/hooks/useHome.ts).
const OLD_PICTURE_MS: i64 = 180_000;
/// The oldest of the readings that the answer needs (the same as STALE_SEC in src/features/today/monitorContent.ts)
const OLD_READING_MS: i64 = 600_000;
/// A clock that is wrong by less than this is not told apart from age.
const CLOCK_SLACK_MS: i64 = 120_000;

pub const NOT_NOW: &str = "connect.home.late";
pub const WAITING: &str = "connect.home.waiting";
pub const NOTHING: &str = "tray.no_service";
pub const NOT_ALL_READ: &str = "headline.unknown";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Fine,
    /// Something is worth a look. Failures may be among it, so it never looks fine.
    Changed,
    Warning,
    Failing,
    /// Nobody knows how it is.
    Unknown,
    /// No service is connected.
    Nothing,
    /// Made-up data. It says nothing about the person's own service.
    Demo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Truth {
    pub state: State,
    pub sentence: Message,
}

/// What there is to judge
pub enum Seen<'a> {
    /// No service is connected and no demo runs.
    Nothing,
    /// Nothing has come yet, or what is stored can't be read.
    NoPicture,
    Picture(&'a HomeSnapshot),
}

/// The time around the picture, on the clock of this PC
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    pub now_ms: i64,
    /// How long ago this picture came, on a clock that nobody can set back
    pub came_ago_ms: i64,
    /// When the PC last woke up while the app was on
    pub woke_ms: Option<i64>,
}

pub fn judge(seen: &Seen<'_>, moment: Moment) -> Truth {
    let snapshot = match seen {
        Seen::Nothing => return truth(State::Nothing, NOTHING),
        Seen::NoPicture => return truth(State::Unknown, WAITING),
        Seen::Picture(snapshot) => snapshot,
    };
    let state = match snapshot.mode {
        // The times in a demo are those of its story.
        SourceKind::Demo => State::Demo,
        SourceKind::Live if !is_of_now(snapshot, moment) => return truth(State::Unknown, NOT_NOW),
        SourceKind::Live => match snapshot.headline.tone {
            Tone::Calm if !is_all_read(snapshot) => return truth(State::Unknown, NOT_ALL_READ),
            Tone::Calm => State::Fine,
            Tone::Change => State::Changed,
            Tone::Warning => State::Warning,
            Tone::Critical => State::Failing,
            Tone::Unknown | Tone::Starting => State::Unknown,
        },
    };
    Truth { state, sentence: snapshot.headline.message.clone() }
}

fn truth(state: State, key: &str) -> Truth {
    Truth { state, sentence: Message::new(key) }
}

/// Both the picture and what it was made from are of now, and from after the PC woke up. A time that can't be read is not of now.
fn is_of_now(snapshot: &HomeSnapshot, moment: Moment) -> bool {
    let skew_ms = i64::from(snapshot.monitor.clock_skew_sec.unwrap_or(0)) * 1000;
    let now = moment.now_ms - skew_ms;
    let (Some(made), Some(read)) = (ms(&snapshot.as_of), snapshot.monitor.last_checked_at.as_ref().and_then(ms)) else { return false };
    let is_new = |at: i64, most: i64| (-CLOCK_SLACK_MS..=most).contains(&(now - at));
    let is_after_waking = moment.woke_ms.is_none_or(|woke| made.min(read) >= woke - skew_ms);
    moment.came_ago_ms <= OLD_PICTURE_MS && is_new(made, OLD_PICTURE_MS) && is_new(read, OLD_READING_MS) && is_after_waking
}

/// A key that ran out, a lost connection or a provider that does not answer counts even where the headline does not need the place.
fn is_all_read(snapshot: &HomeSnapshot) -> bool {
    let is_cut_off = |reason: &StatusReason| {
        matches!(
            reason,
            StatusReason::TokenExpired
                | StatusReason::TokenInvalid
                | StatusReason::NetworkDown
                | StatusReason::BlockedOnTheWay
                | StatusReason::ProviderError
                | StatusReason::Timeout
                | StatusReason::PcSleep
                | StatusReason::QuotaExceeded
                | StatusReason::RateLimited
        )
    };
    snapshot.glance.unread.is_empty()
        && snapshot.monitor.counts.unavailable == 0
        && !snapshot.states.iter().filter_map(|one| one.reason.as_ref()).any(is_cut_off)
}

fn ms(at: &IsoTime) -> Option<i64> {
    let moment = OffsetDateTime::parse(&at.0, &Rfc3339).ok()?;
    i64::try_from(moment.unix_timestamp_nanos() / 1_000_000).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::common::NodeId;
    use crate::contracts::screen::UnreadPlace;
    use crate::demo::tests::{first_screen, scenes};

    const MINUTE_MS: i64 = 60_000;

    fn iso(ms: i64) -> IsoTime {
        IsoTime(OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).unwrap().format(&Rfc3339).unwrap())
    }

    /// The picture was made 20 seconds ago from readings of a minute ago.
    fn usual() -> (HomeSnapshot, Moment) {
        let now_ms = 1_800_000_000_000;
        let mut screen = first_screen();
        screen.mode = SourceKind::Live;
        screen.as_of = iso(now_ms - 20_000);
        screen.monitor.last_checked_at = Some(iso(now_ms - MINUTE_MS));
        (screen, Moment { now_ms, came_ago_ms: 20_000, woke_ms: None })
    }

    fn state(screen: &HomeSnapshot, moment: Moment) -> State {
        judge(&Seen::Picture(screen), moment).state
    }

    fn after(change: impl FnOnce(&mut HomeSnapshot, &mut Moment)) -> State {
        let (mut screen, mut moment) = usual();
        assert_eq!(state(&screen, moment), State::Fine, "fine before the change");
        change(&mut screen, &mut moment);
        state(&screen, moment)
    }

    #[test]
    fn says_what_the_home_screen_says() {
        let tones = [
            (Tone::Calm, State::Fine),
            (Tone::Change, State::Changed),
            (Tone::Warning, State::Warning),
            (Tone::Critical, State::Failing),
            (Tone::Unknown, State::Unknown),
            (Tone::Starting, State::Unknown),
        ];
        for (tone, wanted) in tones {
            let (mut screen, moment) = usual();
            screen.headline.tone = tone;
            let said = judge(&Seen::Picture(&screen), moment);
            assert_eq!((said.state, said.sentence), (wanted, screen.headline.message), "{tone:?}");
        }
    }

    #[test]
    fn nothing_connected_and_nothing_come_yet_are_two_things() {
        let moment = usual().1;
        assert_eq!(judge(&Seen::Nothing, moment), truth(State::Nothing, NOTHING));
        assert_eq!(judge(&Seen::NoPicture, moment), truth(State::Unknown, WAITING));
    }

    #[test]
    fn a_demo_never_looks_like_the_own_service() {
        for scene in scenes() {
            for step in scene.steps {
                let screen = HomeSnapshot { headline: step.expected.headline, ..first_screen() };
                assert_eq!(state(&screen, usual().1), State::Demo);
            }
        }
    }

    #[test]
    fn an_old_picture_is_not_fine() {
        assert_eq!(after(|screen, moment| screen.as_of = iso(moment.now_ms - OLD_PICTURE_MS - 1)), State::Unknown);
        assert_eq!(after(|_, moment| moment.came_ago_ms = OLD_PICTURE_MS + 1), State::Unknown, "also when the clock was set back meanwhile");
    }

    #[test]
    fn a_new_picture_of_old_readings_is_not_fine() {
        assert_eq!(after(|screen, moment| screen.monitor.last_checked_at = Some(iso(moment.now_ms - OLD_READING_MS - 1))), State::Unknown);
        assert_eq!(after(|screen, _| screen.monitor.last_checked_at = None), State::Unknown);
        assert_eq!(after(|screen, _| screen.monitor.last_checked_at = Some(IsoTime("yesterday".to_owned()))), State::Unknown);
    }

    #[test]
    fn a_pc_that_just_woke_is_not_fine_until_somebody_has_read_again() {
        assert_eq!(after(|_, moment| moment.woke_ms = Some(moment.now_ms)), State::Unknown, "the picture is from before");
        assert_eq!(after(|_, moment| moment.woke_ms = Some(moment.now_ms - 30_000)), State::Unknown, "the readings are from before");
        assert_eq!(after(|_, moment| moment.woke_ms = Some(moment.now_ms - MINUTE_MS)), State::Fine, "both are from after");
    }

    #[test]
    fn a_key_that_ran_out_is_not_fine_even_if_the_headline_is_calm() {
        for reason in [StatusReason::TokenExpired, StatusReason::TokenInvalid, StatusReason::QuotaExceeded] {
            assert_eq!(after(|screen, _| screen.states[0].reason = Some(reason)), State::Unknown, "{reason:?}");
        }
    }

    #[test]
    fn a_provider_that_does_not_answer_is_not_fine_even_if_the_headline_is_calm() {
        for reason in [StatusReason::BlockedOnTheWay, StatusReason::ProviderError, StatusReason::Timeout] {
            assert_eq!(after(|screen, _| screen.states[0].reason = Some(reason)), State::Unknown, "{reason:?}");
        }
    }

    #[test]
    fn without_the_internet_it_is_not_fine() {
        assert_eq!(after(|screen, _| screen.states[0].reason = Some(StatusReason::NetworkDown)), State::Unknown);
        assert_eq!(after(|screen, _| screen.monitor.counts.unavailable = 1), State::Unknown);
        let unread = UnreadPlace { place: NodeId("site".to_owned()), reason: StatusReason::Timeout, since: None };
        assert_eq!(after(|screen, _| screen.glance.unread.push(unread)), State::Unknown);
    }

    #[test]
    fn a_wrong_clock_is_put_right_and_a_picture_from_the_future_is_not_believed() {
        let fast = 3600;
        let by_clock = |screen: &mut HomeSnapshot, moment: &Moment, told: Option<i32>| {
            screen.as_of = iso(moment.now_ms - i64::from(fast) * 1000 - 20_000);
            screen.monitor.last_checked_at = Some(screen.as_of.clone());
            screen.monitor.clock_skew_sec = told;
        };
        assert_eq!(after(|screen, moment| by_clock(screen, moment, Some(fast))), State::Fine);
        assert_eq!(after(|screen, moment| by_clock(screen, moment, None)), State::Unknown);
        assert_eq!(after(|screen, moment| screen.as_of = iso(moment.now_ms + CLOCK_SLACK_MS + 1)), State::Unknown);
    }

    /// A trouble that nobody can see any more is not told as if it were now.
    #[test]
    fn an_old_trouble_is_unknown_too() {
        let old = after(|screen, moment| {
            screen.headline.tone = Tone::Critical;
            moment.came_ago_ms = OLD_PICTURE_MS + 1;
        });
        assert_eq!(old, State::Unknown);
    }
}
