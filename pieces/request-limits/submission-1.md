# request-limits: submission 1

- Branch `feat/request-limits`, commit `3fdee89`, contains `main` at `d47e870`
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/12

## What is different, and how to see it

Two new parts of the engine: `src-tauri/src/budget/` counts requests against the limits, `src-tauri/src/net/` reads from the two providers and can do nothing else. Nothing in the app calls them yet, so the app looks and behaves as before. What they do shows only in their tests: `cargo test --lib budget::` and `cargo test --lib net::`.

New packages: `secrecy`, and `rcgen` for one test. `reqwest`, `rustls` and `flate2` were in the lock file already.

## Checks

| check | result |
|---|---|
| install, ci commands, typecheck, lint, fmt, build, audit, clippy | pass |
| window tests | 118 pass |
| engine tests | 255 pass, 0 ignored |
| installer | builds |
| window | opens and moves like `main` (165 frames a second, no console warning), see below |
| scenes, random | pass on this PC and on GitHub (Windows) |
| timing | passes on GitHub (Windows) for exactly this commit; not finished on this PC |
| GitHub, Windows | all pass |

- The common command was not run through in one piece. Other work kept the PC at 100 %, and after 50 minutes the timing tests had got almost no processor time. I ended it and ran everything but scenes, random and timing again with `--only`.
- In that second run the window did not open within 30 seconds, at 100 % load. Asked again with the same code of the command, `main` and this branch in turn, two times each, all four opened and passed. The branch changes nothing that runs at the start, but this is worth another look on a quiet PC.
- No test was renamed or removed.

## Promises

"Broken" says how many ways of breaking the promise were tried, and how many of them made a test fail. Each break was one change in a copy of the code.

| | tests | broken |
|---|---|---|
| 1 | `the_cap_holds_in_every_sixty_seconds_and_not_only_per_clock_minute`, `budgets_and_owners_are_counted_apart`, `many_at_once_through_the_gate_keep_the_cap` | 2 of 2 |
| 2 | `says_when_the_next_request_fits`, `the_cap_holds_in_every_sixty_seconds_…` | 1 of 1 |
| 3 | `every_share_ends_where_it_should`, `borrowed_requests_count_as_the_backfills`, `a_full_backfill_leaves_the_others_their_own_share` | 2 of 2 |
| 4 | `without_shares_the_backfill_lets_ordinary_requests_go_first`, `without_shares_the_backfill_leaves_half_for_requests_that_come_later` | 2 of 2 |
| 5 | the three tests in `budget/simulation.rs`, `a_waiting_pulse_gets_the_next_free_place_of_the_backfill` | 1 of 1 |
| 6 | `reads_both_reset_formats_and_retry_after_first`, `rests_a_minute_when_the_time_is_useless_and_never_more_than_an_hour`, `a_refusal_rests_the_whole_budget_and_no_other` | 3 of 3 |
| 7 | `the_interval_doubles_up_to_eight_times_and_comes_back_step_by_step`, `a_refusal_long_after_the_last_one_doubles_nothing`, `requests_refused_together_are_one_refusal` | 3 of 3 |
| 8 | `a_402_from_the_logs_means_hourly_until_another_answer_comes` | 1 of 1 |
| 9 | `the_gate_hands_out_a_snapshot_with_the_request_before_it_goes`, `restarting_again_and_again_never_gives_more_than_the_cap`, `restarting_all_day_long_stays_under_every_cap` | 2 of 2 |
| 10 | `a_restart_remembers_which_share_every_request_was_taken_from` (new), `a_restart_keeps_rests_and_slowdowns`, `a_snapshot_with_absurd_values_is_survived`, `saved_times_in_the_future_count_as_now` | 4 of 4 |
| 11 | `a_moved_clock_brings_a_new_snapshot_so_that_a_restart_gives_nothing_away`, `after_a_long_sleep_everything_is_free_again_but_no_more_than_the_cap` | 1 of 1 |
| 12 | `whoever_gives_up_waiting_does_not_block_the_others`, `whoever_leaves_the_line_wakes_the_others` | 2 of 2 |
| 13 | `the_build_has_no_way_to_send_anything_but_get`, `only_one_file_talks_to_the_providers` (both read the source) | 1 of 1 |
| 14 | `a_token_only_goes_to_its_own_host`, `the_real_clients_know_only_the_four_hosts_and_only_https`, `a_certificate_nobody_vouches_for_ends_the_connection`, `no_setting_and_no_variable_can_change_a_host` | 4 of 4 |
| 15 | `a_redirect_never_takes_the_token_along` | 1 of 1 |
| 16 | `the_allowed_paths_are_exactly_those_of_the_collector_files`, `neither_a_path_nor_a_value_can_change_the_address` | 3 of 3 |
| 17 | `a_question_about_a_project_names_the_project` | 1 of 1 |
| 18 | `eight_megabytes_pass_and_one_byte_more_does_not`, `a_gzip_bomb_is_dropped_before_it_unfolds` | 2 of 2 |
| 19 | `a_slow_answer_ends_with_its_time`, `an_endless_answer_ends_at_the_limit`, `a_cut_answer_is_repeated_and_then_the_providers_fault`, `what_cannot_be_unpacked_is_a_changed_format` | 3 of 3 |
| 20 | `repeats_twice_after_two_and_eight_seconds`, `repeats_nothing_else`, `every_try_takes_from_the_budget_and_waits_for_it`, `drops_a_repeat_that_would_run_into_the_next_regular_run`, `the_gate_gives_up_at_once_when_it_cannot_be_in_time` | 4 of 4 |
| 21 | `every_status_has_its_reason`, `a_401_is_about_the_token_whatever_the_file_says`, `a_403_names_the_missing_permissions` | 3 of 3 |
| 22 | the tests in `net/tests/offline.rs`, above all `a_lost_connection_is_never_the_providers_fault_whoever_asks_first` and `claims_nothing_when_the_status_pages_cannot_be_asked` | 3 of 3 |
| 23 | `a_failed_try_is_logged_with_id_status_reason_and_time_and_nothing_else`, `the_header_with_the_token_does_not_print_it`, `neither_token_nor_body_shows_in_what_is_printed` | 3 of 3 |
| 24 | `a_failed_try_is_logged_with_…`, `the_log_says_why_there_was_no_connection` | 2 of 2 |

54 breaks in all, every one noticed. Two of the breaks of 10 (a `look` that comes back as another share) are noticed only by the new test: before it, nothing looked at the saved share.

## Could not be checked

- Anything at the real providers: no request was sent to them. The places of `error.invalidToken` and `missing_permissions` follow their documents.
- A real sleep of the PC. The tests move the two clocks by hand. On Windows both clocks go on during sleep; that is taken from the documents.
- A real clock change by the user, and a real loss of internet. Both are stand-ins.
- macOS beyond GitHub's own run.

## Known weaknesses

- What "Not promised" says: a clock moved while the app is closed, and the slower interval, which is only reported.
- A first try waits for its place however long that takes, after a refusal up to an hour. The schedule, a later piece, must not start a run while the last one still waits.
- `status_pages` and `supabase.metrics` allow two requests a minute, so a third try there waits or is dropped.
- The caller has to call `Gate::check_clock` every few seconds and to store the snapshots. Until a later piece does so, promises 9 to 11 hold only for the code here.
