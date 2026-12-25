use std::sync::{Arc, Mutex};

use serde_json::json;
use tauri::async_runtime::block_on;

use crate::contracts::registry::ResetHeader;

use super::rest::rest_ms;
use super::testing::{FakeClock, START_MS};
use super::*;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

fn at(mono_ms: i64) -> Moment {
    Moment { wall_ms: START_MS + mono_ms, mono_ms }
}

fn place(budget: &str) -> Place {
    Place { budget: budget.to_owned(), owner: Owner::Connection("c1".to_owned()) }
}

fn logs() -> Place {
    place("supabase.logs")
}

fn limits() -> Limits {
    Limits::new(Table::built_in().unwrap())
}

/// Asks once without standing in line any longer.
fn goes(limits: &mut Limits, place: &Place, share: Share, now_ms: i64) -> bool {
    let ticket = limits.join(place, share).unwrap();
    let went = limits.ask(&ticket, now_ms) == Answer::Go;
    limits.leave(&ticket);
    went
}

fn count(limits: &mut Limits, place: &Place, share: Share, now_ms: i64) -> usize {
    (0..200).take_while(|_| goes(limits, place, share, now_ms)).count()
}

fn refuse(limits: &mut Limits, place: &Place, now_ms: i64) {
    limits.answered(place, 429, now_ms, None, None, at(now_ms));
}

// ── The table ─────────────────────────────────────────────

fn table(change: impl Fn(&mut serde_json::Value)) -> Result<Table, TableError> {
    let mut file = json!({ "schemaVersion": 1, "note": "", "budgets": [
        { "name": "a", "limitPerMin": 10, "limitPer": "budget", "capPerMin": 8, "resetHeader": "none", "scope": "", "evidence": "measured",
          "shares": { "pulse": 1, "detail": 2, "backfill": 4, "demand": 1 } }] });
    change(&mut file);
    Table::parse(&file.to_string())
}

#[test]
fn a_table_with_a_mistake_is_refused() {
    assert!(table(|_| ()).is_ok());
    assert!(matches!(table(|file| file["budgets"][0]["capPerMin"] = json!(0)), Err(TableError::BadCap(_))));
    assert!(matches!(table(|file| file["budgets"][0]["capPerMin"] = json!(11)), Err(TableError::BadCap(_))));
    assert!(matches!(table(|file| file["budgets"][0]["shares"]["demand"] = json!(2)), Err(TableError::BadShares(_))));
    assert!(matches!(table(|file| file["budgets"][0]["shares"] = json!({ "pulse": 1 })), Err(TableError::BadShares(_))));
    let twice = table(|file| {
        let first = file["budgets"][0].clone();
        file["budgets"].as_array_mut().unwrap().push(first);
    });
    assert!(matches!(twice, Err(TableError::Twice(_))));
    assert!(matches!(Table::parse("{"), Err(TableError::Unreadable(_))));
}

#[test]
fn an_unknown_budget_is_refused() {
    assert_eq!(limits().join(&place("nobody"), Share::Detail), Err(UnknownBudget("nobody".to_owned())));
}

// ── Counting ──────────────────────────────────────────────

#[test]
fn the_cap_holds_in_every_sixty_seconds_and_not_only_per_clock_minute() {
    let mut limits = limits();
    let usage = place("supabase.usage");
    assert_eq!(count(&mut limits, &usage, Share::Detail, 30_000), 4);
    assert_eq!(count(&mut limits, &usage, Share::Detail, 89_999), 0);
    assert_eq!(count(&mut limits, &usage, Share::Detail, 90_000), 4, "exactly 60 seconds later is allowed");
}

#[test]
fn says_when_the_next_request_fits() {
    let mut limits = limits();
    let metrics = place("supabase.metrics");
    assert!(goes(&mut limits, &metrics, Share::Detail, 0));
    assert!(goes(&mut limits, &metrics, Share::Detail, 10_000));
    let ticket = limits.join(&metrics, Share::Detail).unwrap();
    assert_eq!(limits.ask(&ticket, 20_000), Answer::Wait { until_ms: 60_000 });
    assert_eq!(limits.ask(&ticket, 60_000), Answer::Go);
    assert_eq!(limits.ask(&ticket, 200_000), Answer::Wait { until_ms: i64::MAX }, "a ticket counts for one request");
}

#[test]
fn budgets_and_owners_are_counted_apart() {
    let mut limits = limits();
    let project =
        |project: &str| Place { budget: "supabase.metrics".to_owned(), owner: Owner::Project { connection: "c1".to_owned(), project: project.to_owned() } };
    assert_eq!(count(&mut limits, &project("p1"), Share::Detail, 0), 2);
    assert_eq!(count(&mut limits, &project("p2"), Share::Detail, 0), 2);
    assert_eq!(count(&mut limits, &place("supabase.metrics"), Share::Detail, 0), 2);
    assert_eq!(count(&mut limits, &place("supabase.usage"), Share::Detail, 0), 4);
}

// ── Shares ────────────────────────────────────────────────

#[test]
fn every_share_ends_where_it_should() {
    let alone = |share: Share| count(&mut limits(), &logs(), share, 0);
    assert_eq!(alone(Share::Pulse), 5, "its own and those of the backfill");
    assert_eq!(alone(Share::Detail), 6, "its own and those of the backfill");
    assert_eq!(alone(Share::Backfill), 4);
    assert_eq!(alone(Share::Demand), 1);
}

#[test]
fn a_full_backfill_leaves_the_others_their_own_share() {
    let mut limits = limits();
    assert_eq!(count(&mut limits, &logs(), Share::Backfill, 0), 4);
    assert_eq!(count(&mut limits, &logs(), Share::Pulse, 0), 1);
    assert_eq!(count(&mut limits, &logs(), Share::Detail, 0), 2);
    assert_eq!(count(&mut limits, &logs(), Share::Demand, 0), 1);
}

#[test]
fn borrowed_requests_count_as_the_backfills() {
    let mut limits = limits();
    assert_eq!(count(&mut limits, &logs(), Share::Pulse, 0), 5);
    assert_eq!(count(&mut limits, &logs(), Share::Backfill, 0), 0);
    assert_eq!(count(&mut limits, &logs(), Share::Detail, 0), 2);
}

#[test]
fn a_waiting_pulse_gets_the_next_free_place_of_the_backfill() {
    let mut limits = limits();
    assert_eq!(count(&mut limits, &logs(), Share::Backfill, 0), 4);
    assert!(goes(&mut limits, &logs(), Share::Pulse, 30_000));
    assert_eq!(count(&mut limits, &logs(), Share::Detail, 30_000), 2);
    let backfill = limits.join(&logs(), Share::Backfill).unwrap();
    let detail = limits.join(&logs(), Share::Detail).unwrap();
    let pulse = limits.join(&logs(), Share::Pulse).unwrap();
    assert_eq!(limits.ask(&pulse, 40_000), Answer::Wait { until_ms: 60_000 });
    assert!(matches!(limits.ask(&backfill, 60_000), Answer::Wait { .. }));
    assert!(matches!(limits.ask(&detail, 60_000), Answer::Wait { .. }));
    assert_eq!(limits.ask(&pulse, 60_000), Answer::Go);
    assert!(matches!(limits.ask(&backfill, 60_000), Answer::Wait { .. }));
    assert_eq!(limits.ask(&detail, 60_000), Answer::Go);
    assert_eq!(limits.ask(&backfill, 60_000), Answer::Go);
}

#[test]
fn without_shares_the_backfill_lets_ordinary_requests_go_first() {
    let mut limits = limits();
    let usage = place("supabase.usage");
    let backfill = limits.join(&usage, Share::Backfill).unwrap();
    let ordinary = limits.join(&usage, Share::Detail).unwrap();
    assert!(matches!(limits.ask(&backfill, 0), Answer::Wait { .. }));
    assert_eq!(limits.ask(&ordinary, 0), Answer::Go);
    assert_eq!(limits.ask(&backfill, 0), Answer::Go);
}

#[test]
fn a_backfill_gets_one_place_where_the_cap_is_small() {
    for (cap, most) in [(1, 1), (2, 1), (3, 1), (4, 2), (5, 2)] {
        let table = table(|file| {
            file["budgets"][0]["capPerMin"] = json!(cap);
            file["budgets"][0]["shares"] = json!(null);
        });
        assert_eq!(count(&mut Limits::new(table.unwrap()), &place("a"), Share::Backfill, 0), most, "{cap}");
    }
}

#[test]
fn without_shares_the_backfill_leaves_half_for_requests_that_come_later() {
    let mut limits = limits();
    let usage = place("supabase.usage");
    assert_eq!(count(&mut limits, &usage, Share::Backfill, 0), 2);
    assert_eq!(count(&mut limits, &usage, Share::Detail, 1), 2);
}

#[test]
fn one_place_of_the_status_pages_is_kept_for_the_look() {
    let pages = place(STATUS_PAGES);
    for share in [Share::Detail, Share::Pulse, Share::Demand, Share::Backfill] {
        let mut limits = limits();
        assert_eq!(count(&mut limits, &pages, share, 0), 1, "{share:?}");
        // Somebody stands in line and doesn't keep the look from going.
        let waiting = limits.join(&pages, share).unwrap();
        assert_eq!(limits.ask(&waiting, 1), Answer::Wait { until_ms: MINUTE });
        assert_eq!(count(&mut limits, &pages, Share::Look, 1), 1, "{share:?}");
    }
    // The cap counts for the look too, and what it took is gone for the others.
    let mut limits = limits();
    assert_eq!(count(&mut limits, &pages, Share::Look, 0), 2);
    assert_eq!(count(&mut limits, &pages, Share::Detail, 0), 0);
    assert_eq!(count(&mut limits, &pages, Share::Detail, MINUTE), 1);
}

#[test]
fn a_share_nobody_gave_a_place_never_goes() {
    let mut limits = limits();
    let look = limits.join(&logs(), Share::Look).unwrap();
    assert_eq!(limits.ask(&look, 0), Answer::Wait { until_ms: i64::MAX });
}

#[test]
fn whoever_came_first_goes_first_and_leaving_makes_room() {
    let mut limits = limits();
    for place in [place("supabase.usage"), logs()] {
        let first = limits.join(&place, Share::Detail).unwrap();
        let second = limits.join(&place, Share::Detail).unwrap();
        assert!(matches!(limits.ask(&second, 0), Answer::Wait { .. }));
        limits.leave(&first);
        assert_eq!(limits.ask(&second, 0), Answer::Go);
    }
}

// ── Being told to slow down ───────────────────────────────

#[test]
fn reads_both_reset_formats_and_retry_after_first() {
    let unix = |seconds: i64| (START_MS / 1000 + seconds).to_string();
    let rest = |after: Option<&str>, reset: Option<&str>, kind| rest_ms(after, reset, kind, START_MS);
    assert_eq!(rest(None, Some("37"), ResetHeader::SecondsLeft), 37_000);
    assert_eq!(rest(None, Some(&unix(37)), ResetHeader::UnixSeconds), 37_000);
    assert_eq!(rest(Some("5"), Some("37"), ResetHeader::SecondsLeft), 5_000);
    assert_eq!(rest(Some("Thu, 24 Dec 2026 00:00:20 GMT"), Some("37"), ResetHeader::SecondsLeft), 20_000);
    assert_eq!(rest(Some("soon"), Some("37"), ResetHeader::SecondsLeft), 37_000);
}

#[test]
fn rests_a_minute_when_the_time_is_useless_and_never_more_than_an_hour() {
    let long_ago = (START_MS / 1000 - 5).to_string();
    let rest = |after: Option<&str>, reset: Option<&str>, kind| rest_ms(after, reset, kind, START_MS);
    for (after, reset, kind) in [
        (None, None, ResetHeader::SecondsLeft),
        (None, None, ResetHeader::UnixSeconds),
        (None, Some("0"), ResetHeader::SecondsLeft),
        (None, Some("-3"), ResetHeader::SecondsLeft),
        (None, Some(""), ResetHeader::SecondsLeft),
        (None, Some("a minute"), ResetHeader::UnixSeconds),
        (None, Some(long_ago.as_str()), ResetHeader::UnixSeconds),
        (Some("Wed, 23 Dec 2026 00:00:00 GMT"), None, ResetHeader::SecondsLeft),
        (None, Some("37"), ResetHeader::None),
    ] {
        assert_eq!(rest(after, reset, kind), MINUTE, "{after:?} {reset:?} {kind:?}");
    }
    for (after, reset, kind) in [
        (Some("86400"), None, ResetHeader::SecondsLeft),
        (Some("99999999999999999999999999"), None, ResetHeader::SecondsLeft),
        (None, Some("9223372036854775807"), ResetHeader::UnixSeconds),
        (None, Some("4000000000"), ResetHeader::UnixSeconds),
    ] {
        assert_eq!(rest(after, reset, kind), HOUR, "{after:?} {reset:?} {kind:?}");
    }
}

#[test]
fn each_budget_reads_the_reset_header_of_its_provider() {
    let mut limits = limits();
    let vercel = place("vercel.default");
    let unix = (START_MS / 1000 + 20).to_string();
    limits.answered(&vercel, 429, 0, None, Some(&unix), at(0));
    limits.answered(&logs(), 429, 0, None, Some("20"), at(0));
    assert_eq!((limits.rest_left_ms(&vercel, 0), limits.rest_left_ms(&logs(), 0)), (20_000, 20_000));
}

#[test]
fn a_refusal_rests_the_whole_budget_and_no_other() {
    let mut limits = limits();
    limits.answered(&logs(), 429, 0, Some("90"), None, at(0));
    for share in Share::ALL {
        assert!(!goes(&mut limits, &logs(), share, 89_999), "{share:?}");
    }
    assert_eq!(limits.rest_left_ms(&logs(), 30_000), 60_000);
    assert!(goes(&mut limits, &logs(), Share::Pulse, 90_000));
    assert!(goes(&mut limits, &place("supabase.default"), Share::Detail, 0));
}

#[test]
fn a_shorter_rest_does_not_end_a_longer_one() {
    let mut limits = limits();
    limits.answered(&logs(), 429, 0, Some("300"), None, at(0));
    limits.answered(&logs(), 429, 0, Some("1"), None, at(10));
    assert_eq!(limits.rest_left_ms(&logs(), 10), 300_000 - 10);
}

#[test]
fn the_interval_doubles_up_to_eight_times_and_comes_back_step_by_step() {
    let mut limits = limits();
    assert_eq!(limits.pace(&logs(), 0), Pace::Times(1));
    let paces: Vec<Pace> = (0..5)
        .map(|round| {
            refuse(&mut limits, &logs(), round * 10 * MINUTE);
            limits.pace(&logs(), round * 10 * MINUTE)
        })
        .collect();
    assert_eq!(paces, [1, 2, 4, 8, 8].map(Pace::Times));
    let last = 40 * MINUTE;
    let later = |ms: i64| limits.pace(&logs(), last + ms);
    assert_eq!([HOUR - 1, HOUR, 2 * HOUR, 3 * HOUR, 99 * HOUR].map(later), [8, 4, 2, 1, 1].map(Pace::Times));
}

#[test]
fn a_refusal_long_after_the_last_one_doubles_nothing() {
    let mut limits = limits();
    refuse(&mut limits, &logs(), 0);
    refuse(&mut limits, &logs(), 10 * MINUTE + 1);
    assert_eq!(limits.pace(&logs(), 10 * MINUTE + 1), Pace::Times(1));
}

#[test]
fn requests_refused_together_are_one_refusal() {
    let mut limits = limits();
    let default = place("supabase.default");
    for sent in 0..5 {
        limits.answered(&default, 429, sent, None, None, at(100 + sent));
    }
    assert_eq!(limits.pace(&default, 200), Pace::Times(1));
}

#[test]
fn a_402_from_the_logs_means_hourly_until_a_later_request_succeeds() {
    let mut limits = limits();
    limits.answered(&logs(), 402, 0, None, None, at(0));
    assert_eq!(limits.pace(&logs(), 9 * HOUR), Pace::Hourly);
    // These say nothing about the quota.
    for status in [429, 500, 503, 400, 401, 403, 404] {
        limits.answered(&logs(), status, HOUR, None, None, at(HOUR));
        assert_eq!(limits.pace(&logs(), HOUR), Pace::Hourly, "{status}");
    }
    limits.answered(&logs(), 200, 2 * HOUR, None, None, at(2 * HOUR));
    assert_ne!(limits.pace(&logs(), 2 * HOUR), Pace::Hourly);
    limits.answered(&place("supabase.default"), 402, 0, None, None, at(0));
    assert_eq!(limits.pace(&place("supabase.default"), 0), Pace::Times(1));
}

#[test]
fn the_request_sent_last_says_whether_the_quota_is_used_up() {
    let pace = |answers: [(u16, i64); 2]| {
        let mut limits = limits();
        for (status, sent) in answers {
            limits.answered(&logs(), status, sent, None, None, at(1000));
        }
        limits.pace(&logs(), 1000)
    };
    assert_eq!(pace([(402, 1), (200, 0)]), Pace::Hourly);
    assert_eq!(pace([(200, 1), (402, 0)]), Pace::Times(1));
    assert_eq!(pace([(402, 0), (200, 1)]), Pace::Times(1));
    // Sent in the same moment: the careful answer counts, whichever comes first.
    assert_eq!([pace([(402, 0), (200, 0)]), pace([(200, 0), (402, 0)])], [Pace::Hourly; 2]);
}

#[test]
fn says_beforehand_when_a_request_can_go() {
    // Whoever really stands in line goes at exactly that time.
    let waits = |limits: &mut Limits, place: &Place, share: Share, others: &[Share], from_ms: i64| {
        let said = limits.soonest(place, share, 0, from_ms);
        let (tickets, mut went) = (others.iter().map(|other| limits.join(place, *other).unwrap()).collect::<Vec<_>>(), Vec::new());
        let said_in_line = limits.soonest(place, share, 0, from_ms);
        let mine = limits.join(place, share).unwrap();
        let real = (0..=5 * MINUTE).step_by(500).find(|now_ms| {
            for (number, ticket) in tickets.iter().enumerate() {
                if !went.contains(&number) && limits.ask(ticket, *now_ms) == Answer::Go {
                    went.push(number);
                }
            }
            *now_ms >= from_ms && limits.ask(&mine, *now_ms) == Answer::Go
        });
        (said, said_in_line, real.unwrap())
    };
    let metrics = place("supabase.metrics");
    let full = |place: &Place, share: Share| {
        let mut limits = limits();
        while goes(&mut limits, place, share, 0) {}
        limits
    };
    assert_eq!(waits(&mut limits(), &metrics, Share::Detail, &[], 8000), (8000, 8000, 8000));
    assert_eq!(waits(&mut full(&metrics, Share::Detail), &metrics, Share::Detail, &[], 8000), (MINUTE, MINUTE, MINUTE));
    // Two in front take the two places of the next minute.
    let two = [Share::Detail, Share::Pulse];
    assert_eq!(waits(&mut full(&metrics, Share::Detail), &metrics, Share::Detail, &two, 8000), (MINUTE, 2 * MINUTE, 2 * MINUTE));
    // A backfill never goes before an ordinary request.
    assert_eq!(waits(&mut full(&metrics, Share::Detail), &metrics, Share::Detail, &[Share::Backfill; 2], 0), (MINUTE, MINUTE, MINUTE));
    // The logs: the own share is used up, that of the backfill isn't.
    let mut busy = limits();
    let own = (0..).take_while(|_| goes(&mut busy, &logs(), Share::Demand, 0)).count();
    assert!(own > 0);
    assert_eq!(waits(&mut busy, &logs(), Share::Demand, &[], 0), (MINUTE, MINUTE, MINUTE));
    assert_eq!(waits(&mut busy, &logs(), Share::Pulse, &[], 0).0, 0);
    let mut resting = limits();
    resting.answered(&metrics, 429, 0, Some("90"), None, at(0));
    assert_eq!(waits(&mut resting, &metrics, Share::Detail, &[], 8000), (90_000, 90_000, 90_000));
}

// ── Restart, sleep, moved clocks ──────────────────────────

fn restart(limits: &Limits, saved_at: Moment, now: Moment) -> Limits {
    let text = serde_json::to_string(&limits.snapshot(saved_at)).unwrap();
    Limits::restore(Table::built_in().unwrap(), &serde_json::from_str(&text).unwrap(), now)
}

#[test]
fn restarting_again_and_again_never_gives_more_than_the_cap() {
    let usage = place("supabase.usage");
    let mut limits = limits();
    let mut sent = Vec::new();
    for second in 0..300 {
        // Every run starts its monotonic clock at zero.
        let now = Moment { wall_ms: START_MS + second * 1000, mono_ms: 0 };
        sent.extend((0..count(&mut limits, &usage, Share::Detail, 0)).map(|_| now.wall_ms));
        limits = restart(&limits, now, Moment { wall_ms: now.wall_ms + 1000, mono_ms: 0 });
    }
    for start in &sent {
        assert!(sent.iter().filter(|at| (*start..start + MINUTE).contains(at)).count() <= 4);
    }
    assert_eq!(sent.len(), 4 * 5, "and it doesn't stop asking either");
}

#[test]
fn a_restart_keeps_rests_and_slowdowns() {
    let mut limits = limits();
    refuse(&mut limits, &logs(), 0);
    limits.answered(&logs(), 429, MINUTE, Some("600"), None, at(MINUTE));
    limits.answered(&place("supabase.default"), 429, 0, None, None, at(0));
    let later = Moment { wall_ms: START_MS + 5 * MINUTE, mono_ms: 7 };
    let back = restart(&limits, at(MINUTE), later);
    assert_eq!(back.rest_left_ms(&logs(), 7), 6 * MINUTE);
    assert_eq!(back.pace(&logs(), 7), Pace::Times(2));
    assert_eq!(back.pace(&logs(), 7 + 56 * MINUTE), Pace::Times(1), "an hour after the refusal, not after the start");
    assert_eq!(back.rest_left_ms(&place("supabase.default"), 7), 0);

    let mut hourly = Limits::new(Table::built_in().unwrap());
    hourly.answered(&logs(), 402, 0, None, None, at(0));
    assert_eq!(restart(&hourly, at(0), at(HOUR)).pace(&logs(), HOUR), Pace::Hourly);
}

#[test]
fn a_restart_remembers_which_share_every_request_was_taken_from() {
    let pages = place(STATUS_PAGES);
    let cases = [
        (&pages, Share::Look, [(Share::Detail, 1), (Share::Look, 0)]),
        (&pages, Share::Detail, [(Share::Detail, 0), (Share::Look, 1)]),
        (&logs(), Share::Pulse, [(Share::Backfill, 4), (Share::Pulse, 0)]),
        (&logs(), Share::Demand, [(Share::Demand, 0), (Share::Backfill, 4)]),
        (&logs(), Share::Backfill, [(Share::Demand, 1), (Share::Backfill, 3)]),
    ];
    for (place, used, left) in cases {
        let mut limits = limits();
        assert!(goes(&mut limits, place, used, 0));
        let mut back = restart(&limits, at(0), Moment { wall_ms: START_MS + 1000, mono_ms: 0 });
        assert_eq!(left.map(|(share, _)| (share, count(&mut back, place, share, 0))), left, "{used:?}");
    }
}

#[test]
fn a_refusal_before_a_restart_still_counts_towards_the_second() {
    let mut limits = limits();
    refuse(&mut limits, &logs(), 0);
    let mut back = restart(&limits, at(0), at(9 * MINUTE));
    refuse(&mut back, &logs(), 9 * MINUTE);
    assert_eq!(back.pace(&logs(), 9 * MINUTE), Pace::Times(2));
}

#[test]
fn saved_times_in_the_future_count_as_now() {
    let mut limits = limits();
    let usage = place("supabase.usage");
    assert_eq!(count(&mut limits, &usage, Share::Detail, 0), 4);
    limits.answered(&logs(), 429, 0, Some("3600"), None, at(0));
    // The clock was set back by a year while the app was off.
    let now = Moment { wall_ms: START_MS - 365 * 24 * HOUR, mono_ms: 0 };
    let mut back = restart(&limits, at(0), now);
    assert_eq!(count(&mut back, &usage, Share::Detail, MINUTE - 1), 0);
    assert_eq!(count(&mut back, &usage, Share::Detail, MINUTE), 4);
    assert_eq!(back.rest_left_ms(&logs(), 0), HOUR, "never longer than the longest rest");
}

#[test]
fn a_snapshot_with_absurd_values_is_survived() {
    let bucket = |budget: &str, ms: i64| BucketSnapshot {
        place: place(budget),
        sent: vec![SavedRequest { at_ms: ms, share: Share::Pulse }; 50],
        rest_until_ms: Some(ms),
        slowdown: Some(SavedSlowdown { steps: 255, last_refusal_ms: ms }),
        hourly: false,
    };
    for ms in [i64::MIN, -1, i64::MAX] {
        let snapshot = Snapshot { buckets: vec![bucket("supabase.logs", ms), bucket("gone.budget", ms)] };
        let mut limits = Limits::restore(Table::built_in().unwrap(), &snapshot, at(0));
        assert!(limits.rest_left_ms(&logs(), 0) <= HOUR);
        assert_eq!(limits.pace(&place("gone.budget"), 0), Pace::Times(1), "a budget this version doesn't know is left out");
        assert!(goes(&mut limits, &logs(), Share::Pulse, HOUR));
    }
}

#[test]
fn saved_slowdowns_and_requests_are_put_in_order() {
    let usage = place("supabase.usage");
    let sent = [40_000, 10_000, 30_000, 20_000].map(|ms| SavedRequest { at_ms: START_MS + ms, share: Share::Detail }).to_vec();
    let slowdown = Some(SavedSlowdown { steps: 255, last_refusal_ms: START_MS });
    let snapshot = Snapshot { buckets: vec![BucketSnapshot { place: usage.clone(), sent, rest_until_ms: None, slowdown, hourly: false }] };
    let mut limits = Limits::restore(Table::built_in().unwrap(), &snapshot, at(50_000));
    assert_eq!(limits.pace(&usage, 50_000), Pace::Times(8), "never more than eight times");
    let ticket = limits.join(&usage, Share::Detail).unwrap();
    assert_eq!(limits.ask(&ticket, 50_000), Answer::Wait { until_ms: 70_000 }, "the oldest makes room first");
}

#[test]
fn moving_the_wall_clock_changes_nothing_while_the_app_runs() {
    let mut limits = limits();
    let usage = place("supabase.usage");
    assert_eq!(count(&mut limits, &usage, Share::Detail, 0), 4);
    limits.answered(&logs(), 429, 0, Some("120"), None, at(0));
    for moved in [-24 * HOUR, 24 * HOUR] {
        let now = Moment { wall_ms: START_MS + 1000 + moved, mono_ms: 1000 };
        let saved = limits.snapshot(now);
        let requests = saved.buckets.iter().find(|bucket| bucket.place == usage).unwrap();
        assert!(requests.sent.iter().all(|request| request.at_ms == now.wall_ms - 1000), "the ages stay right");
        assert_eq!(limits.rest_left_ms(&logs(), now.mono_ms), 119_000);
        // A restart with the moved clock gives nothing away.
        let mut back = Limits::restore(Table::built_in().unwrap(), &saved, now);
        assert_eq!(count(&mut back, &usage, Share::Detail, 1000), 0);
    }
}

#[test]
fn after_a_long_sleep_everything_is_free_again_but_no_more_than_the_cap() {
    let usage = place("supabase.usage");
    let used_up = || {
        let mut limits = limits();
        assert_eq!(count(&mut limits, &usage, Share::Detail, 0), 4);
        limits.answered(&usage, 429, 0, Some("60"), None, at(0));
        limits
    };
    // Windows: the monotonic clock went on during the sleep.
    assert_eq!(count(&mut used_up(), &usage, Share::Detail, 8 * HOUR), 4);
    // macOS: it stood still, so the wait goes on where it stopped.
    let mut limits = used_up();
    assert_eq!(count(&mut limits, &usage, Share::Detail, 1), 0);
    assert_eq!(count(&mut limits, &usage, Share::Detail, MINUTE), 4);
}

// ── The gate ──────────────────────────────────────────────

type Kept = Arc<Mutex<Vec<Snapshot>>>;

fn gate() -> (Arc<Gate>, Arc<FakeClock>, Kept) {
    let (clock, kept) = (Arc::new(FakeClock::new()), Kept::default());
    let keep = Arc::clone(&kept);
    let gate = Gate::new(limits(), clock.clone(), Box::new(move |snapshot| keep.lock().unwrap().push(snapshot.clone())));
    (Arc::new(gate), clock, kept)
}

fn heard(status: u16) -> Heard {
    Heard { status, ..Heard::default() }
}

#[test]
fn the_gate_hands_out_a_snapshot_with_the_request_before_it_goes() {
    let (gate, _, kept) = gate();
    block_on(gate.pass(&logs(), Share::Pulse, None)).unwrap();
    let kept = kept.lock().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].buckets[0].sent, [SavedRequest { at_ms: START_MS, share: Share::Pulse }]);
}

#[test]
fn the_gate_hands_out_a_snapshot_when_a_rest_begins_and_not_for_every_answer() {
    let (gate, _, kept) = gate();
    let pass = block_on(gate.pass(&logs(), Share::Pulse, None)).unwrap();
    gate.heard(&logs(), pass, &heard(200));
    assert_eq!(kept.lock().unwrap().len(), 1);
    gate.heard(&logs(), pass, &heard(429));
    assert_eq!(kept.lock().unwrap()[1].buckets[0].rest_until_ms, Some(START_MS + MINUTE));
}

#[test]
fn a_moved_clock_brings_a_new_snapshot_so_that_a_restart_gives_nothing_away() {
    for moved in [2 * HOUR, -2 * HOUR] {
        let (gate, clock, kept) = gate();
        let usage = place("supabase.usage");
        for _ in 0..4 {
            gate.try_pass(&usage, Share::Detail).unwrap();
        }
        clock.advance(1000);
        clock.move_wall(1000);
        gate.check_clock();
        assert_eq!(kept.lock().unwrap().len(), 4, "a second is no move");
        clock.move_wall(moved);
        gate.check_clock();
        gate.check_clock();
        assert_eq!(kept.lock().unwrap().len(), 5, "once per move");
        let newest = kept.lock().unwrap().last().unwrap().clone();
        let mut back = Limits::restore(Table::built_in().unwrap(), &newest, Moment { mono_ms: 0, ..clock.now() });
        assert_eq!(count(&mut back, &usage, Share::Detail, MINUTE - 1001), 0);
        assert_eq!(count(&mut back, &usage, Share::Detail, MINUTE - 1000), 4);
        // A request that has to wait looks as well.
        clock.move_wall(moved);
        assert_eq!(gate.try_pass(&usage, Share::Detail), Err(NoPass::TooLate));
        assert_eq!(kept.lock().unwrap().len(), 6);
    }
}

#[test]
fn the_clock_of_this_pc_runs_as_fast_as_time_does() {
    use std::time::{Duration, Instant, SystemTime};
    let clock = SystemClock::new();
    let wall = || i64::try_from(SystemTime::UNIX_EPOCH.elapsed().unwrap().as_millis()).unwrap();
    let (began, wall_before) = (Instant::now(), wall());
    let first = clock.now();
    assert!((wall_before..=wall()).contains(&first.wall_ms), "UTC in milliseconds");
    block_on(async { clock.sleep(60).await });
    let slept = began.elapsed();
    let inner = Instant::now();
    std::thread::sleep(Duration::from_millis(60));
    let least = i64::try_from(inner.elapsed().as_millis()).unwrap() + 60;
    let second = clock.now();
    let most = i64::try_from(began.elapsed().as_millis()).unwrap() + 1;
    assert!(slept >= Duration::from_millis(60), "{slept:?}");
    // One millisecond for rounding
    assert!((least - 1..=most).contains(&(second.mono_ms - first.mono_ms)), "{first:?} {second:?} {least} {most}");
}

#[test]
fn the_gate_waits_until_there_is_room() {
    let (gate, clock, _) = gate();
    let metrics = place("supabase.metrics");
    block_on(async {
        for _ in 0..3 {
            gate.pass(&metrics, Share::Detail, None).await.unwrap();
        }
    });
    assert_eq!(clock.now().mono_ms, MINUTE);
}

#[test]
fn the_gate_gives_up_at_once_when_it_cannot_be_in_time() {
    let (gate, clock, _) = gate();
    let metrics = place("supabase.metrics");
    block_on(async {
        gate.pass(&metrics, Share::Detail, None).await.unwrap();
        gate.pass(&metrics, Share::Detail, None).await.unwrap();
        assert_eq!(gate.pass(&metrics, Share::Detail, Some(MINUTE)).await, Err(NoPass::TooLate));
        assert_eq!(gate.try_pass(&metrics, Share::Detail), Err(NoPass::TooLate));
        assert_eq!(clock.slept(), Vec::<i64>::new());
        assert!(gate.pass(&metrics, Share::Detail, Some(MINUTE + 1)).await.is_ok());
        assert_eq!(gate.pass(&metrics, Share::Detail, Some(MINUTE)).await, Err(NoPass::TooLate), "the time is over already");
    });
}

#[test]
fn whoever_gives_up_waiting_does_not_block_the_others() {
    // Real time: the third waits for a minute and is dropped, the last must not wait for it.
    let gate = Gate::new(limits(), Arc::new(SystemClock::new()), Box::new(|_| ()));
    let usage = place("supabase.usage");
    block_on(async {
        for _ in 0..3 {
            gate.pass(&usage, Share::Detail, None).await.unwrap();
        }
        let refused = gate.pass(&usage, Share::Detail, None).await.unwrap();
        gate.heard(&usage, refused, &heard(429));
        let given_up = tokio::time::timeout(std::time::Duration::from_millis(20), gate.pass(&usage, Share::Detail, None)).await;
        assert!(given_up.is_err());
    });
    let later = gate.clock().now().mono_ms + MINUTE;
    let mut limits = gate.into_limits();
    assert!(goes(&mut limits, &usage, Share::Detail, later));
}

/// A clock on which nobody ever finishes sleeping
struct StillClock(FakeClock);

impl Clock for StillClock {
    fn now(&self) -> Moment {
        self.0.now()
    }

    fn sleep(&self, _: i64) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::pending())
    }
}

#[test]
fn whoever_leaves_the_line_wakes_the_others() {
    let clock = Arc::new(StillClock(FakeClock::new()));
    let gate = Gate::new(limits(), clock.clone(), Box::new(|_| ()));
    let usage = place("supabase.usage");
    let moment = std::time::Duration::from_millis(20);
    block_on(async {
        for _ in 0..4 {
            gate.pass(&usage, Share::Detail, None).await.unwrap();
        }
        let mut in_front = Box::pin(gate.pass(&usage, Share::Detail, None));
        assert!(tokio::time::timeout(moment, in_front.as_mut()).await.is_err());
        clock.0.advance(MINUTE);
        // There is room now, but somebody stands in front.
        let mut behind = Box::pin(gate.pass(&usage, Share::Backfill, None));
        assert!(tokio::time::timeout(moment, behind.as_mut()).await.is_err());
        drop(in_front);
        // Nothing but the leaving can wake it. The time is only there so that a failure doesn't hang.
        let woken = tokio::time::timeout(std::time::Duration::from_secs(5), behind).await;
        assert!(woken.is_ok_and(|pass| pass.is_ok()));
    });
}

#[test]
fn a_refusal_wakes_those_who_wait_in_vain() {
    let gate = Gate::new(limits(), Arc::new(StillClock(FakeClock::new())), Box::new(|_| ()));
    let usage = place("supabase.usage");
    block_on(async {
        let mut last = None;
        for _ in 0..4 {
            last = Some(gate.pass(&usage, Share::Detail, None).await.unwrap());
        }
        // In time now, but not after a rest of ten minutes.
        let mut waiting = Box::pin(gate.pass(&usage, Share::Detail, Some(2 * MINUTE)));
        assert!(tokio::time::timeout(std::time::Duration::from_millis(20), waiting.as_mut()).await.is_err());
        gate.heard(&usage, last.unwrap(), &Heard { retry_after: Some("600".to_owned()), ..heard(429) });
        let told = tokio::time::timeout(std::time::Duration::from_secs(5), waiting).await;
        assert_eq!(told.unwrap(), Err(NoPass::TooLate));
    });
}

#[test]
fn whoever_stands_behind_somebody_does_not_ask_without_a_pause() {
    let (gate, clock, _) = gate();
    let usage = place("supabase.usage");
    let in_front = gate.stand_for_tests(&usage);
    block_on(async {
        assert_eq!(gate.pass(&usage, Share::Detail, Some(1000)).await, Err(NoPass::TooLate));
    });
    assert_eq!(clock.slept(), [250; 4]);
    drop(in_front);
}

#[test]
fn a_second_in_line_knows_when_a_borrowed_place_comes_free() {
    let mut limits = limits();
    let at = |limits: &mut Limits, share, ms| assert!(goes(limits, &logs(), share, ms));
    for ms in 0..4 {
        at(&mut limits, Share::Backfill, ms);
    }
    at(&mut limits, Share::Detail, 10_000);
    at(&mut limits, Share::Detail, 10_000);
    let first = limits.join(&logs(), Share::Detail).unwrap();
    let second = limits.join(&logs(), Share::Detail).unwrap();
    for ticket in [&first, &second] {
        assert_eq!(limits.ask(ticket, 20_000), Answer::Wait { until_ms: MINUTE });
    }
}

#[test]
fn many_at_once_through_the_gate_keep_the_cap() {
    let (gate, _, kept) = gate();
    let usage = place("supabase.usage");
    let passes: Vec<i64> = block_on(async {
        let ask = |_| {
            let (gate, usage) = (Arc::clone(&gate), usage.clone());
            tauri::async_runtime::spawn(async move { gate.pass(&usage, Share::Detail, None).await.unwrap().at.mono_ms })
        };
        let tasks: Vec<_> = (0..20).map(ask).collect();
        let mut passes = Vec::new();
        for task in tasks {
            passes.push(task.await.unwrap());
        }
        passes
    });
    for start in &passes {
        assert!(passes.iter().filter(|at| (*start..start + MINUTE).contains(at)).count() <= 4);
    }
    // Snapshots arrive in order, so the last one kept is the truth.
    let newest = kept.lock().unwrap().iter().map(|snapshot| snapshot.buckets[0].sent.last().unwrap().at_ms).collect::<Vec<_>>();
    assert!(newest.is_sorted());
}
