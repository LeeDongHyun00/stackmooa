# collect-read: submission 3

- **Piece:** `collect-read`, the parsers for Supabase. Builder: connect. Risk: high, because it decides what is a zero.
- **Branch:** `feat/collect-read`, **commit** `561e57cfdd2e498b152ab1a46fe1f222367e8b7a`. It holds `main` at `cf79693`.
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/27
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52199646196 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/52199646179. Still running when this was written.

## A newer commit since this paper was first sent

The Rust code of this piece is the same as in `d0ac4ab`. `main` was taken in, without a conflict. Three deliberate faults were dropped from `scripts/stage1/mutants.ts`, a file of `judge`, who was told: "a failed check of the app is a user's failure", "there are more failures than requests" and "a minute with only the app's check has a time". They aimed at code that went when nothing was subtracted from the gateway log any more. In the runs of the commit named before (`d0ac4ab`) the normal checks were green, and three of the eight parts with deliberate faults failed because of this.

## What changed since submission 2

All tests are in `src-tauri/src/collect/read/tests/`.

| Point of verdict 2 | Now | Test |
|---|---|---|
| 1. Unknown category | Only a finding with nothing but `PERFORMANCE` is left out. Any other unknown or empty category makes the whole list unread. | `a_finding_of_a_kind_nobody_knows_is_not_left_out_in_silence` |
| 2a. Rows about another time | If there are rows and none belongs to the time asked for, the answer is an error. | `rows_about_another_time_are_no_quiet_time`, `rows_about_another_time_do_not_mean_that_nobody_came` |
| 2b. Counts of five minutes | If every used minute lies on a step of five, no number is told, only who was used. | `counts_of_five_minutes_are_no_busy_minute_with_four_empty_ones` |
| 2c. Statistics of hours | The remembered minute no longer decides. If one or two rows could also be hours, the time they could reach over stays unknown. Three rows on full hours are read as hours. | `a_remembered_minute_does_not_make_minutes_of_hours`, `the_length_of_a_cell_is_read_from_the_answer` |
| 3. Unknown state | Health: `healthy: true` beside an unknown state is no yes, and the answer is an error unless a part is broken. A list with only unknown parts is an error. Backups: behind an unknown state the last one is unknown. | `a_state_nobody_knows_is_not_well`, `behind_a_backup_in_a_state_nobody_knows_an_older_one_is_not_the_last` |
| 4. Open incident | It stays open while the page lists it without an end, whatever its title says. One that left the page is closed; promise 6 now says so. The test that demanded the opposite was changed. | `an_incident_the_page_still_lists_is_open_whatever_its_title_says_now`, `an_incident_that_was_open_never_stays_open_for_ever` |

From "can wait": `message` or `errors` beside `result` is an error too, an unreadable time of a backup is no longer "no backups", and a finding keeps its key when another one goes (`a_finding_keeps_its_key_when_another_one_about_the_same_thing_goes`).

Two older tests were changed because they demanded what the verdict forbids: one took a single row at the edge for silence, one took a row on the full hour for a minute.

## Promises

The table of submission 2 still holds, with the tests above for 1, 2, 5 and 6.

## Not checked

As in submission 2: no parser has read the values of a real answer here, only the shapes, and no open incident has been seen on the page. The repairs were tried with made-up answers.

## Known weaknesses

- Found by measuring after this was sent: the provider's statistics of Edge Functions also count the browser's preflights (OPTIONS), and the log query leaves them out. So the total of requests is larger than what the callers add up to, and the share of failures comes out too low. Repair, in the follow-up piece: take the counts from the log and only the duration from the statistics.
- Somebody who calls exactly every five minutes looks like cells of five minutes. Then the plain counts say no number. The log, which carries the item, is not touched by this.
- If the length of a cell is not known, its count is put into its first minute and the rest stays unknown.
- The rest of "can wait" is open.
