# records, with store-leftovers: submission 1

- Branch `feat/local-records`, commit `86c7b0b8a8854297905348d43d09c60c9726cb4f`, contains `main` at `d8541c4`
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/14
- GitHub: all jobs passed, https://github.com/LeeDongHyun00/stackmooa/actions/runs/51770466655. The breaks on purpose were still running when this was written: https://github.com/LeeDongHyun00/stackmooa/actions/runs/51770466600

Two sets of promises: `pieces/records/promises.md` and `pieces/store-leftovers/promises.md`.

## What is different

**Records.** `src-tauri/src/store/` takes in what the collectors read, answers questions about it, and stays safe when the app is killed, the disk is full or the file is broken. No command and no screen uses it yet.

**Leftovers.** These change the app of today, though only when something is wrong:

- A database file of 0 bytes is refused as damaged. Before, the app went on with an empty one and said nothing.
- A setting that cannot be understood is no longer taken for one that was never stored. The app then does not register itself to start at login.
- "Switched off" is only answered for the start at login if that can be seen.
- The app log has the cause of a storage error.

## The tests for the promises that matter most

| records | tests in `src-tauri/src/store/` |
|---|---|
| 1, 4, 5 | `nothing_is_lost_or_doubled_when_the_app_is_killed_while_taking_in` (a real process, killed six times), `the_same_batch_twice_changes_nothing`, `a_cursor_is_only_stored_if_it_follows_the_stored_one` |
| 7, 8 | `the_store_answers_like_the_model`, and again with a disk that fills up halfway: all demo scenes and 60 random cases, more than 50,000 answers |
| 11 to 15 | `a_full_disk_is_bridged_in_memory_and_written_in_order_later`, `what_waits_longer_than_two_hours_is_given_up_and_counts_as_not_read`, `several_threads_lose_nothing_while_the_disk_fills_up_and_empties`, `other_trouble_is_told_as_what_it_is_and_what_waits_stays` |
| 17 to 21 | `a_file_that_is_refused_keeps_every_byte_and_its_wal`, `starting_over_keeps_what_the_user_set_up_and_puts_the_broken_file_aside`, `dying_while_starting_over_never_leaves_a_new_file_beside_an_old_wal`, `nothing_is_started_over_while_a_store_has_the_file_open` |
| 22, 23 | `secrets_stay_unknown_for_good_once_their_rows_were_lost`, `a_removal_that_stopped_halfway_never_answers_zero_for_a_label` |
| 25 | `an_error_never_tells_a_path_of_this_pc` |

| store-leftovers | tests, seen failing before the repair (except 5, which held already) |
|---|---|
| 1, 2 | `says_switched_off_only_if_that_can_be_seen`, `a_state_that_cannot_be_read_is_shown_as_off_and_logged` |
| 3 to 5 | `says_which_setting_it_cannot_understand_but_not_what_it_holds`, `registers_at_login_only_if_the_stored_wish_is_understood`, `one_setting_that_cannot_be_understood_leaves_the_others_alone` |
| 6 | `a_mark_about_lost_secrets_that_cannot_be_understood_counts_as_set` |
| 7, 8 | `a_file_of_no_bytes_is_refused_and_can_be_started_over` |
| 9 | `dying_while_the_first_file_is_made_leaves_no_half_one`, `a_new_file_takes_nothing_from_journals_of_a_file_that_is_gone` |
| 10 | `the_app_log_hears_the_cause_of_a_storage_problem` |

On this PC: all engine tests (346, and 4 left out unless asked for), clippy, fmt, type check and lint.

**The three differences to the model** (promise 8) are the ones listed there. The comparison corrects the first, leaves out averages over cells of different length, and never mixes half hours with hours; `a_split_span_of_which_nothing_was_read_is_unknown`, `an_average_weighs_cells_by_their_length` and `half_hours_only_count_where_no_hour_covers_the_time` hold them.

**Speed (promise 27).** `cargo test --release --lib store::measure -- --ignored --nocapture`, once on this PC while its owner may have used it: one collection 20 ms at most, the sums of an hour of all 120 series 43 ms, the same while something is written 33 ms at most, a question while old batches are given up 4 ms at most.

**`log_sample` (promise 26) is not in here.** Whichever of `redact` and `records` is merged second brings that function. Neither was in `main` when this was written, so it comes with `records-condensing`, which waits for both.

## Could not be checked

- A really full disk and a power cut: the tests limit the number of pages and kill the process.
- An unreadable state of the start at login in the real system: only the decision is tested, with the state handed in.
- macOS.

## Known weaknesses

- Quitting while the disk is full loses what waits in memory. Damage in the last bytes of the `-wal` goes unnoticed by SQLite.
- If the database file is gone but its `-wal` is still there, the `-wal` is deleted before a new file is made. SQLite did the same before; without its file nothing can be read from it.
- The switch for the start at login shows "off" when the state cannot be read: the contract has only on and off.
- The test for dying while starting over failed once under load, long ago, and never again. Moving a file has been tried again for half a second since then.
