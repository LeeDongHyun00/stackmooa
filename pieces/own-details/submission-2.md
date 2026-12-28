# own-details: submission 2

- **Commit** `ce9820be5226cfb5d226ab35207375ede61d7c03`, branch `feat/own-details`, https://github.com/LeeDongHyun00/stackmooa/pull/44. Builder: connect. Risk: high.
- **GitHub:** complete run https://github.com/LeeDongHyun00/stackmooa/actions/runs/52300423330, breaks on purpose https://github.com/LeeDongHyun00/stackmooa/actions/runs/52300423365. Both had just begun when this was written.
- **It stands on `own-map`** (`e85c522`), which goes in first.
- **New since submission 1:** https://github.com/LeeDongHyun00/stackmooa/compare/0f0784b...ce9820b

## What stopped it

The time beside a value is now the time of that value. `newestFact` in `world.ts` finds the reading, and both `readFact` and `cardFacts` use it.
Test with fixed readings that arrive in the wrong order: `scenes.test.ts`, "an older reading that arrives after a newer one changes neither the value nor the time beside it". `moments_at_the_edge_of_a_time_are_judged_like_in_the_model` passes here with the seeds of 2026-12-28.

## The three small points

1. **A press tells that something stored could not be read.** `pressed` looks at what was left out before it writes and after it judged, and `Feed::note_left_out` keeps it for the window. Tests: `a_press_tells_that_something_stored_could_not_be_read` in `press.rs`, and the test of `has_unreadable` in `feed.rs`.
2. **An item no longer says "no problem" beside its open problem**, in the model and in the app. One verdict in the demo `deploy-regression` changes with it. Test: "while a problem is ending its item doesn't say that there is none".
3. **The two breaks have tests:** `a_picture_that_fails_after_a_press_is_no_error` and `a_value_that_is_not_read_any_more_is_not_the_current_one`, both in `press.rs`.

## Run here

All 438 tests of the model, type check, linters. 33 Rust tests: presses, pictures, `home::feed`, `card` and `trend`, the comparison over the demos, the tests of the home screen and the edges of a time. One of my new tests was too strict (a value read once a day is still current after three hours). It was corrected and run again with four others; the program did not change after the run of the 33.

## Still open

Points 4 to 6 before release, the points before a rule that asks a question is switched on, and "can wait", as in verdict 1. The known weaknesses of submission 1 stay.
