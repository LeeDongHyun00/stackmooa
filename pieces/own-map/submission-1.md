# own-map: submission 1

- **Piece:** `own-map`, wiring and screens together. Builder: connect. Risk: high, for it is the first picture of a real service.
- **Branch:** `feat/own-map`, **commit** `6ece40fc7d37151fd1d24ca7af4b696d5672446b`
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/32
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52208735352 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/52208735354. Still running when this was written.
- **It stands on** `b48b33e` (`collect-leftovers`, verdict 1) and on `7185e0a` of judge's `feat/home-rust`, **which is not submitted yet**. What that commit brings is not part of this piece. New here are `244640c`, `7c64eb9`, `3f29ee6` and `6ece40f`.

## What is different

- `src-tauri/src/collect/picture.rs` is new. The loop calls `home::judge` through it, one at a time and never on an async thread.
- Before, every collector that touches an item decided whether it was read. The list of projects is read once, so the own map would have said "last checked 20 minutes ago" while all went well.
- The permission check goes by `readBy` too. A missing "Edge Functions" no longer marks SB-6: the log decides about it.
- From verdict 1 of `collect-leftovers`: point 1 to do before release is repaired (promise 6), and its first point that can wait has a test. For point 2, a new test shows that "Look again" does ask about "Logs", and that the item lacks nothing afterwards.

## Tests

In `src-tauri/src/collect/`: `tests.rs` (T), `picture.rs` (P), `coverage.rs` (C). In `src/`: `hooks/useHome.test.ts` (H), `features/connect/Connect.test.tsx` (W). `scripts/screen/screen.test.ts` (S).

| Promise | Test |
|---|---|
| 1 | P: `a_new_picture_comes_after_every_change_and_at_least_once_a_minute`; T: `what_was_read_becomes_the_picture_of_the_own_service`, `the_first_screen_waits_until_everything_it_needs_has_answered_or_failed` |
| 2 | P: `it_is_judged_on_the_clock_of_the_provider_and_the_window_learns_the_difference`, `the_day_begins_at_midnight_where_the_pc_is` |
| 3 | T: `the_own_picture_waits_behind_a_demo_and_is_there_again_right_after_it` |
| 4 | C: `who_only_helps_changes_nothing_about_an_item`, `an_item_is_read_once_all_its_parts_are` |
| 5 | T: `nothing_counts_as_read_once_the_connection_is_gone` |
| 6 | T: `errors_alone_put_a_clock_right_that_is_wrong_by_hours_but_make_nothing_sure` |
| 7 | H: "that there is no first picture yet is no failure for the first seconds"; W: "without a picture nothing is called fine" |
| 8 | S: "on every page of connecting nothing is wider than its place, and the buttons are in sight". That the strip is gone was only looked at. |
| 9 | S: "what was wrong in an old picture is in sight without scrolling, and the picture itself is gone" |

To look at it: `/preview.html?connect=own-late&demo=open-table&step=2&bar=off`, also with `own-map`, `own-waiting` and `own-failed`.

Run here: the Rust tests of `collect`, `connect` and `demo`, the model tests, the tests of the window's parts that changed, the two screen tests above, the type check. The rest runs on GitHub.

## Not checked

- The built app with a real key, and so the whole way from connecting to the own map in one go.
- That two threads meet exactly between a demo that starts and a picture that is finished. The lock is read, not tried.
- How long one judgement takes with a full database.

## Known weaknesses

- **Pressing in the own map does nothing useful yet:** the details of a place, folding and answering only work in the demo. Those commands are in judge's files.
- If the provider only sends errors and the clock of the PC is wrong by less than an hour, the clock of the PC is used. Before, the date of an error was enough.
- If nobody tells the time, the first picture comes after a minute. Until then the window says that the map can't be shown yet.
- If the app is closed within a second after a connection was taken away, what was read stays "read" until it is too old.
