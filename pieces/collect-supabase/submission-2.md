# collect-supabase: submission 2

- **Piece:** `collect-supabase`, the second half: the loop. The parsers are `collect-read`. Builder: connect. Risk: high.
- **Branch:** `feat/collect-supabase`, **commit** `2046f9ac7fbe3978b7c70a58df07ded515f4dc2a`. It stands on `collect-read` (`4401640`).
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/28
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52127481713 and 52127481717 (breaks on purpose). Still running when this was written.

## What changed since submission 1

This paper first named `32cb0b0`. `2046f9a` adds three repairs that a review on the pull request asked for:

- A list of projects that was not read to its end is asked for again, so "try again" really tries. What is on the screen keeps its names (`connect/`, already in `main`). Tests: `a_list_that_was_not_read_to_its_end_is_asked_for_again`, `a_list_that_breaks_off_earlier_takes_no_project_away`.
- The window hears at once when collecting finds that a key no longer works. Test: `the_window_hears_that_a_key_was_refused_but_not_about_a_swapped_one`.
- A finding of the Advisors keeps its key when another one about the same table goes. Before, it looked solved and new again. Functions of one name now count as one finding. This fault is still in `collect-read` alone. Test: `a_finding_keeps_its_key_when_another_one_about_the_same_thing_goes`.

`collect-read` was taken in: nothing is subtracted from the log any more. The loop only remembers when it looked at the health, for the counts of `usage.api-counts`. Test: `a_look_of_the_apps_own_never_hides_somebody_who_signs_in`.

## What is different

About 1,400 lines of program over `collect-read`, in `src-tauri/src/collect/` and `src-tauri/src/connect/reading.rs`. Once a second the app looks what is due, asks, turns the answer into records with `Store::take_in`, and writes for each item whether it is being read. The limits stand in `budget`, as before. The loop also tells the records every minute that the app is on, and puts old records together every hour.

## Promises

Tests are in `src-tauri/src/collect/tests.rs`: the whole way from "it is due" to the records, with made-up answers and a clock moved by hand.

| Promise | Test |
|---|---|
| 1 | `a_provider_that_is_down_is_never_silence`, `another_shape_is_no_zero`, `an_answer_that_was_cut_off_is_asked_for_in_smaller_parts`, `a_pc_whose_clock_is_ahead_records_no_silence`, `answers_that_take_long_are_no_zeros_for_what_happened_meanwhile` |
| 2 | `everything_is_read_within_a_minute_and_says_so`, `a_missing_permission_is_named_and_the_rest_goes_on`, `a_part_of_so_many_functions_is_not_shown_as_all_of_them` |
| 3 | `no_minute_of_the_log_is_left_out_and_the_day_before_is_fetched`, `the_minutes_around_a_pause_are_counted_and_not_taken_for_silence`, `a_restart_goes_on_where_it_stopped` |
| 4 | `a_refused_key_is_not_used_again_and_every_item_says_why`, `an_answer_to_an_old_key_says_nothing_about_the_new_one`, `what_an_old_key_could_read_says_nothing_about_the_new_one`; in `reading.rs` `a_question_ends_once_its_key_no_longer_counts` |
| 5 | `everything_is_read_within_a_minute_and_says_so` |
| 7 | in `timing.rs` `a_failure_is_tried_again_soon_and_then_less_often` |

## Not checked

- No question of this loop has gone to a real Supabase, and nobody has let it run for a day.
- Promise 6 rests on `Store::take_in`. No test here makes storing fail.
- The query for constraint names was changed after the queries had been tried on a real log.

## Known weaknesses

- Nothing asks the rules for a new picture yet. That call comes with judge's function.
- The statistics of Edge Functions go back one hour, so their history begins with connecting. With more than 100 functions they are not read, and the item says "not checked yet".
- The counts per day have six whole days at first. The app's own checks are taken out of them by calculation.
- A clock that is wrong is only corrected if the answer carries a date.
- If the region disappears from the status page altogether, trouble noted there stays open, and the item says that it can't be read.
- The name of a project is only in the message about the map, which the records don't keep yet. A name can hold an e-mail address, so it has to be masked before it is stored.
