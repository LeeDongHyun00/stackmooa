# engine-leftovers: submission 1

Branch `fix/engine-leftovers`, commit `315e0b6d44ad70b3253d1cec6f9161c04d9fd577`, [PR 19](https://github.com/LeeDongHyun00/stackmooa/pull/19). It contains `main` (7d2163e), `feat/records-condensing` (54f7d3e), `feat/home-data` (ed825b2) and `fix/player-tests-store` (47a250b), so the PR shows their changes too. Its own: `git log 315e0b6d44ad70b3253d1cec6f9161c04d9fd577 --not origin/main origin/feat/records-condensing origin/feat/home-data`.

Complete run on GitHub: 51783919180, 51783919113, still running when this was written.

## The tests that prove what matters most

| Promise | Test |
|---|---|
| 1 | `asks_as_often_as_the_file_of_the_collector_says`, `no_collector_wants_more_tries_than_there_are_waits` |
| 2 | `the_key_of_the_chosen_ai_counts_among_the_secrets_in_use`, `secrets_stay_unknown_for_good_once_their_rows_were_lost` |
| 3 | `what_a_lost_file_left_goes_aside_and_its_secrets_count_as_unknown`, `dying_while_the_leftovers_go_aside_forgets_nothing` |
| 4 | `a_file_whose_first_page_is_damaged_can_always_be_started_over`: one byte after the other of the first 112. Without the repair it stops at byte 47 |
| 5 | `a_part_that_cannot_be_read_is_only_damage_if_the_system_says_so` |
| 6 | `minutes_that_could_not_be_written_are_not_time_switched_off`, `the_first_minutes_count_from_the_start_even_if_nothing_could_be_written_then` |
| 7 | `a_batch_with_one_bad_item_is_refused_as_a_whole` |
| 8 | `one_place_switched_off_does_not_hide_the_other` |
| 9 | `a_recording_gives_the_window_its_size_and_every_way_out_gives_the_old_place_back`, now also from a corner |
| 10 | `an_event_keeps_the_source_it_was_given`, `a_place_nobody_tried_to_read_has_no_beginning`, the comparison with the model |

## Different from before

- The status pages are asked once and not again, as their files say.
- The store no longer checks the source of an event against its id: the contract says that nobody reads it from there.

## Could not be checked

- A disk that is really damaged. The test only covers the error numbers and that a sound file is not called broken.
- Entries in the registry for all users: only the judging is tested, with made-up entries. The window of a recording was not looked at on a real screen. macOS.

## Known weaknesses

- If the app ends while writing still fails, those minutes count as off at the next start. Nobody can know better.
- If the database file is gone and left nothing behind, that looks like a first start, and the list of secrets in use is empty and "known".
- If the clock is set back by a lot, a reading taken before that can count as good for longer than three days.

## Stays out

- No test notices if the window is not shown after an update the person clicked (`install_with`). Not part of this order; it stays in the list for later.
- `Store::tidy` has to be called about every hour. It comes with the first real collector: nothing runs hourly yet.
