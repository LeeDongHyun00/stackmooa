# home-rust: submission 2

Branch `feat/home-rust`, commit `3c583c4`, [PR 33](https://github.com/LeeDongHyun00/stackmooa/pull/33). Risk: high.

GitHub: complete run [52273604410](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52273604410), green. Breaks on purpose [52273604417](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52273604417), green.

## What is different

Only commit `2c30891` is new, about 120 program lines. After it comes the merge of `main` with `signs-of-life`; only the design pages conflicted.

| Point of verdict 1 | Done | Test |
|---|---|---|
| 1, a project nobody read | Every connected project is on the map with its places before anybody has read it. They count as not read, with their reason, also in "X of Y". A key that is refused from the start opens its problem. | `home/tests.rs`: `a_connected_project_that_nobody_could_read_is_missed`; `home-data.test.ts`: "a connected project that nobody could read yet is missed…" (no row and four reasons), compared with the app |
| 2, rules that are off | Each of the 33 belongs to a line of what the app doesn't see: 13 new lines in both languages and in the README. The line about database errors no longer claims what only those rules would see. | `rules/mod.rs`: `what_a_rule_that_is_off_would_see_is_told_as_not_seen`, for both directions |
| 3, the clock set back | An outage that begins later than now stays as it is and is not told until the clock gets there. No stretch ends before it begins, and storing one twice is no error. | `home/tests.rs`: `a_clock_that_is_set_back_during_an_outage_stops_nothing` (5 and 20 minutes, with a restart); `home-data.test.ts`: "a clock that is set back during an outage…" |

With the old code in place, both new tests in `home/tests.rs` fail as the verdict describes. Four breaks on purpose were added for points 1 and 3.

Promise 5 was wrong and is corrected. The tables are not carried over, as decided. `02-data-format.md` says what is lost, and that the screen that asks has to say it first.

## Not checked

- Nothing was tried with a real service, and no window shows the picture yet.
- The model has no test of the clock through the comparison, because the comparison can't go back in time. The app has its own.
- The time of a picture was not measured again.

## Open, to do before release

From verdict 1, not part of this repair:

- A failure hidden while something can't be read: built in `home-facts`.
- A problem that is open only because its place can't be read vanishes if its row can't be understood. The same goes for `holdWhen`.
- If `judge` runs before `alive` after sleep, the night counts as an outage.
- After starting over, the answer to "no data" is dropped too early. No window asks about starting over yet, so nobody tells the user what is lost.
- All points under "can wait" are unchanged.
