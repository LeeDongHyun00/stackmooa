# edge-window: submission 1

- **Piece:** `edge-window`, the small window with its states and places. Builder: corner. Risk: high.
- **Branch:** `feat/edge-window` from `main` (`ee2c522`), **commit** `06af3d5`
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/36
- **GitHub, complete run:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52256309067, passed
- **GitHub, the real app:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52258211373. 51 checks each on Windows Server 2025 and Windows 11, with pictures. It runs from `trial/edge-real` (`42c4afc`), which is never merged: this commit plus the probe `trial/edge/probe.py`, a log line, and a demo picture passed off as an own service.
- About 1,800 lines of program and 850 of tests. New packages: `winsafe`, `ab_glyph`, `accesskit`, `accesskit_windows`; `png` for tests.

**The switch is off.** The colours and stored pictures are a first draft; the final look comes with `edge-ring`.

## Where to look

T = `edge/truth.rs`, S = `edge/small.rs`, P = `edge/place.rs`, W = `edge/wishes.rs`, D = `edge/draw.rs`, all in `src-tauri/src`. "Real" is the run with the real app.

| Promise | Test |
|---|---|
| 1 | Real: never active, on top, the other program keeps the keyboard, a click beside the ring goes below. D: `a_click_beside_the_plate_meets_nothing` |
| 2 | T: `says_what_the_home_screen_says`, `a_demo_never_looks_like_the_own_service`, `nothing_connected_and_nothing_come_yet_are_two_things` |
| 3 | T: `an_old_picture_is_not_fine`, `a_new_picture_of_old_readings_is_not_fine`, `a_key_that_ran_out_…`, `a_provider_that_does_not_answer_…`, `without_the_internet_it_is_not_fine`, `a_wrong_clock_is_put_right_…`. S: `takes_fine_back_when_no_more_pictures_come`, `takes_fine_back_as_soon_as_the_pc_wakes`, `notices_sleep_on_either_clock`, `a_picture_from_before_the_sleep_is_out_…`. W: `a_busy_store_keeps_nobody_waiting_…`. Real: "fine" went by itself after 180 s |
| 4 | S: `the_same_sentence_about_another_place_is_a_new_trouble`, `the_same_problem_that_opened_again_is_a_new_trouble`, `a_moment_without_knowing_…`, `whoever_opens_the_large_window_has_seen_the_trouble`. Real |
| 5 | P: `where_it_is_let_go_it_stays`, `goes_to_the_main_screen_while_its_own_is_away_and_comes_back`. Real: at the same place after a restart |
| 6 | `settings.rs`: `the_small_window_is_there_only_if_somebody_switched_it_on`. S: `hides_in_full_screen_and_when_switched_off`. Real, also that it stays through the start menu, the search and Alt+Tab |
| 7 | P: `stands_at_the_bottom_right_above_the_taskbar_at_every_scale`, `follows_a_taskbar_at_every_side`. Real: the scale changed to 100, 125, 150 and 175 % while it ran; Explorer started again |
| 8 | `edge/voice.rs`: `is_one_button_that_says_the_whole_sentence`. Real: found and pressed through UI Automation |
| 9 | S: `the_hand_jumps_with_the_requests_…`, `nothing_moves_for_those_who_do_not_want_it`. Real: 0.04 to 0.26 % of a core with 35 requests a minute in three runs, 0 to 0.39 % while still. One tick of that clock is 0.04 or 0.08 % |

## Changed outside `edge/`

`home/feed.rs`: `picture()` and `newest()`, agreed with judge. The setting `edgeWindow` with its switch, texts and contract, agreed with connect. One line in `app.rs`. The design pages are built again from the texts.

## Run here

The Rust tests of `edge`, clippy and fmt on this commit. Those of the settings and the feed on `77b848a`, since when only a test was added. The window's type check, lint and `App.test.tsx`, and the check of the stage 1 papers, ran before the switch went off by default, which changed Rust only.

## Not checked

- **No real service has ever fed it.** On `main` only the demo publishes a picture; the rules for "fine" are tested with demo pictures that were changed.
- Several real screens, and 200 % on a real screen: only the placing and the drawing are tested. A PC that really sleeps: only the clocks.
- Narrator itself. Only what it asks Windows for.
- A drawing that Windows refuses: hiding and trying again was only read.

## Known weaknesses

- **It stays above a film on its own screen while another window is in front.** Only the window in front is asked. Guessing at the others could hide the ring for good.
- **One press got lost** in an earlier real run on Windows 11, seconds after Explorer was started again. The log shows that no mouse message reached the small window. The run before and the run after passed. The cause is not known.
- A missing permission, or an answer whose format changed, on a place that the headline doesn't need does not take "fine" back: it does what the home screen does.
- `edge/` answers no question of Windows that would need unsafe code, so a refused `WM_GETOBJECT` gets 0.
