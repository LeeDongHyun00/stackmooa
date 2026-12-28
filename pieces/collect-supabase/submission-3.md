# collect-supabase: submission 3

- **Piece:** `collect-supabase`, the loop that reads Supabase. Builder: connect. Risk: high.
- **Branch:** `feat/collect-supabase`, **commit** `70c24c96f8a59cb0b44c5485ad8966463ee9d2ba`. It stands on `collect-read` (`561e57c`, submission 3).
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/28
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52199792583 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/52199792531. Still running when this was written; nothing more is pushed to this branch until they are through.

## A newer commit since this paper was first sent

`main` and the newer `collect-read` were taken in. Three deliberate faults were dropped from `scripts/stage1/mutants.ts`, a file of `judge`, who was told: "a failed check of the app is a user's failure", "there are more failures than requests" and "a minute with only the app's check has a time". They aimed at code that went when nothing was subtracted from the gateway log any more. In the runs of the commit named before (`a4f5d6b`) the normal checks were green, and three of the eight parts with deliberate faults failed because of this.

One repair is new, from a comment on a pull request. When a look at the health had to be repeated before an answer came, only one request was counted as the app's own, and the others looked like visitors. Now all that may have got through count; those that were refused or never had a connection don't. Tests: `a_look_that_had_to_be_repeated_is_no_visitor_either` in `collect/tests.rs`, `an_answer_says_how_many_tries_before_it_may_have_got_through` in `net/tests.rs`, `only_what_may_have_got_through_counts_as_carried_out` in `net/run.rs`.

## What changed since submission 2

Tests are in `src-tauri/src/collect/tests.rs`, unless another file is named.

| Point of verdict 2 | Now | Test |
|---|---|---|
| 1. "Does not apply" | It counts only as long as the answer it rests on does: read with this key, not failed for sure, not grown old. One missed answer changes nothing. | `what_does_not_apply_ends_with_the_answer_it_rests_on` (same key and swapped key), `one_missed_answer_does_not_bring_back_what_does_not_apply` |
| 2. Clock behind | One small part, `hands.rs`, puts the time right in both directions. | `a_pc_whose_clock_is_wrong_reads_the_same_as_one_that_is_right`: 10 minutes, 2 hours and 25 hours, ahead and behind |
| 3. Clock put right | Everything goes by the right time: facts, lists, coverage, `take_in`, the minute's sign of life, tidying. | `facts_and_lists_count_at_once_after_a_wrong_clock_was_put_right`, `trouble_on_the_status_page_begins_at_the_right_time_after_a_restart_with_a_wrong_clock`, `an_empty_answer_about_a_day_the_log_no_longer_keeps_is_no_silence` |
| 4. Log and plain counts | Once the log has answered, the plain counts are never asked or stored again. Where they were written before, the log reads that stretch in minutes and replaces them. | `a_timeout_of_the_log_does_not_bring_back_the_plain_counts`, `once_the_log_answers_it_replaces_what_the_plain_counts_said` |

The two missing tests:

- Promise 6: `what_was_read_is_not_remembered_if_it_could_not_be_stored`
- Promise 4: `a_first_failure_with_a_new_key_is_not_covered_by_what_the_old_one_read`

Five things were broken on purpose, one at a time: the memory moves on, the old key's looks stay, "does not apply" without asking, a clock behind ignored, the plain counts come back. The tests noticed each.

From "can wait": when the records refuse, the loop now asks less and less often.

One older test was changed: `a_pc_whose_clock_is_ahead_records_no_silence` now sets the clock right as a person would. The tests ask the records with `Watch::time`.

## Promises

The table of submission 2 still holds, with the tests above for 1, 2, 4 and 6.

## Not checked

- An earlier build of this loop (`6e81e11`, before these repairs) ran for a few minutes against a real service: every answer was understood, and all counts but the one named below were right. The repaired one has not, and nobody has let it run for a day.
- The wrong clocks were tried with a clock moved by hand, not with the one of a PC.

## Known weaknesses

- Found by measuring after this was sent: the provider's statistics of Edge Functions also count the browser's preflights (OPTIONS), and the log query leaves them out. So the total of requests is larger than what the callers add up to, and the share of failures comes out too low. Repair, in the follow-up piece: take the counts from the log and only the duration from the statistics.
- Whoever asks the records about now has to use `Watch::time`. Nobody does yet; the call of the rules comes with judge's function.
- Without an answer that carries a date, the clock of the PC has to do. After a start, tidying and the status page wait up to a minute for one.
- Where plain counts were written by an earlier build, the log doesn't know that stretch. No such build was ever given to anybody.
- The rest of "can wait" is open, and the weaknesses of submission 2 about functions, counts per day, the region and the name still hold.
