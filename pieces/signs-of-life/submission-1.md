# signs-of-life: submission 1

- **Piece:** `signs-of-life`. Builder: connect. Risk: high.
- **Branch:** `feat/signs-of-life` from `main` (`ee2c522`), **commit** `4542247`
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/34
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52245741903 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/52245741981. Queued when this was written. In the run of the commit before (`156b7d7`) the measuring of the screens failed once: the reload connection of the dev server was refused in the middle of it.
- About 900 changed lines without the test files.

Records and contract only: no words, no screen. No migration: everything is kept with the collector.

## Where to look

L = `src-tauri/src/collect/life_tests.rs` (own server, whole way), R = `src-tauri/src/collect/read/tests/life.rs` (one answer).

| Promise | Test |
|---|---|
| 1 | L: `a_day_is_read_once_and_then_only_what_is_new`, `today_begins_at_midnight_of_this_pc` |
| 2 | L: `a_restart_or_a_short_sleep_changes_no_count`, `a_new_day_begins_with_nothing_known_also_after_the_pc_slept`. R: `minutes_that_are_asked_about_again_count_once`, `old_minutes_become_steps_and_no_count_is_lost` |
| 3 | L: `five_cases_are_told_apart` (with a counter that falls), `what_was_not_read_is_not_known`, `another_key_says_nothing_until_it_was_used`. `spans.rs`: `a_day_that_began_before_the_look_back_is_not_whole` |
| 4 | L: `a_rise_that_a_sign_in_or_an_upload_explains_says_nothing_about_saving`, `a_rise_says_nothing_while_the_log_of_the_sign_ins_is_not_read`. `read/tests/metrics.rs`: `the_counter_of_written_rows_tells_when_it_rose` |
| 5 | L: `calls_of_functions_are_never_shown_as_acts`. R: `a_code_by_sms_is_no_new_account`. The refreshed token is dropped in the question: only read |
| 6 | R: `a_name_that_could_be_an_id_or_an_address_never_gets_in`, `a_flood_of_names_fills_nothing_up`. That no name gets into the log: only read |
| 7 | L: `the_person_chooses_the_table_and_the_choice_stays`. R: `the_table_most_people_save_into_is_shown`, `a_table_that_is_written_beside_others_is_not_shown`, `the_choice_stands_for_days` |
| 8 | L: `the_questions_that_find_trouble_go_first`, `opening_the_window_asks_at_once_unless_it_was_just_asked`, `looking_again_and_again_does_not_ask_what_just_failed`, `a_past_that_takes_too_long_is_not_known_and_gets_shorter` |
| 9 | L: `two_hundred_rows_are_said_to_be_too_many`. R: `as_many_rows_as_there_can_be_mean_that_some_are_missing` |
| 10 | `read/tests/counted.rs`: `every_way_to_sign_in_is_asked_about_when_sign_ins_are_refused` holds only the question to it |

## Changed in judge's files

`src-tauri/src/store/setup_tests.rs`: one new field, because the compiler asks for it. With judge's yes also the text `rule.sb-5.login-failures.impact` in both languages and the note of `auth.login_failures` in `registry/vocabulary.json`; the design pages are built again from them.

## Run here

291 Rust tests of the touched parts, clippy, fmt, the check of the stage 1 papers. The type check of the window. The Rust tests and clippy ran on `156b7d7`; since then only texts changed. The complete run is on GitHub.

## Not checked

- Nothing was asked of a real service. Of all kinds only a sign-in with an ID token, refreshed tokens and calls were ever seen in a real log. The collector is marked `assumed`.
- How a refused sign-in looks in the log. The shape of such a line is **assumed**: none was seen yet. The rule stays off until stage 5, with its level and `notify` as they were.

## Known weaknesses

- **"Now" and midnight come from the clock of the PC.** If it is wrong by more than some minutes, `life_today` says "not known" for too long, or takes an old reading for a new one. `own-map` brings the clock of the provider to the commands. Whichever of the two lands second uses it here.
- The counter also rises for a code that was sent and not used, and for a job that calls the data API through `pg_net`, which the question leaves out. The contract names the first, not the second.
- The question lets a few names out that only the app then turns into "(other)", such as an id in capital letters.
- A part of the past that failed is told as "not read yet", without the reason.
