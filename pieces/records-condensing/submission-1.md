# records-condensing: submission 1

- Branch `feat/records-condensing`, commit `5f96c5482041470b66b3c95e91c24db9c620d6a6`. It contains `main` at `67f571c`, `feat/redact` as submitted and `feat/local-records` as submitted. Merged after both.
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/18
- GitHub: https://github.com/LeeDongHyun00/stackmooa/actions/runs/51774945071 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/51774945101 (still running when this was written)

## What is different

Old records become longer cells, what is too old goes, lists of objects are stored, and masked log lines can be kept (`log_sample`, promised by `records` 26). Nothing calls any of it yet, so the app looks and behaves as before.

What is new against the two branches below it is in `src-tauri/src/store/`: `condense.rs`, `tidy.rs`, `objects.rs`, `samples.rs`, and what reading, taking in, removing and the model need for it.

## The tests for the promises that matter most

| | tests in `src-tauri/src/store/` |
|---|---|
| 1 to 3 | `every_length_is_kept_as_long_as_it_should_be`, `condensing_changes_no_sum_no_average_and_no_highest_value`, `a_piece_that_fails_leaves_everything_as_it_was` |
| 4 | `tidying_that_is_killed_again_and_again_ends_up_the_same` (a real process) |
| 5, 6 | `a_condensed_cell_doesnt_claim_more_than_was_read` |
| 7, 8 | `it_doesnt_matter_how_late_values_are_cut_into_batches`, `late_values_that_never_stop_are_folded_after_a_week`, `a_half_hour_is_kept_only_if_most_of_it_was_read_and_is_made_anew_when_more_comes` |
| 9 to 11 | `what_is_too_old_goes_and_what_goes_on_stays`, `half_hours_go_after_35_days`, `a_line_goes_after_seven_days`, `a_clock_that_was_far_ahead_deletes_nothing` |
| 12 | `a_disk_that_fills_up_while_tidying_loses_nothing`, `a_tidying_stops_as_soon_as_batches_wait` |
| 13 to 15 | `the_table_of_usual_values_says_what_reading_says`, `a_batch_and_a_tidying_can_overtake_each_other`, `a_new_series_doesnt_inherit_how_far_a_removed_one_was` |
| 16 to 19 | `an_empty_list_an_unread_one_and_an_old_one_are_told_apart` |
| 21 | the tests of `records`. `the_store_answers_like_the_model` now compares lists of objects too, and one test about skipped lists became one about the skipped map. The model comparison does not tidy; what tidying may change is compared in `condense_tests.rs` with a store that never tidied |
| 22 | the type `Redacted`, and `a_masked_line_is_kept_for_a_service_that_exists` |

On this PC: all engine tests (409), and the store tests again after the last merge (99), clippy, fmt. `a_tidying_stops_as_soon_as_batches_wait` and `a_line_goes_after_seven_days` were seen failing first.

**Late values (promise 7).** They wait beside the longer cell. Until they are condensed, a question gets for each stretch whichever of the two knows more seconds, never both added up.

**Speed (promise 20).** `cargo test --release --lib store::measure -- --ignored --nocapture`, once on this PC while its owner may have used it: 120 series over 90 days, 1,180,800 points, 35 MB.

| | time | meanwhile, at most |
|---|---|---|
| tidying for the first time | 4.6 s | the sums of an hour of all 120 series: 30 ms |
| tidying after a day | 2.5 s | the same: 26 ms |
| tidying after a day without values | 4.4 s | one collection: 43 ms |

Without tidying, one collection took 13 ms at most and the sums of an hour of all series 23 ms (25 ms while something was written).

## Could not be checked

- A really full disk and a power cut: the tests limit the number of pages and kill the process.
- macOS.

## Known weaknesses

- Nobody calls `Store::tidy` yet. The piece that starts the collectors has to do it, about every hour and after the start.
- Three limits come from the tables and stand under "Not promised" or in the pull request: missing minutes of an hour that was condensed already, one row for an object that came back, and no lowest value for a time older than 48 hours.
