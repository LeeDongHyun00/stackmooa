# collect-read: submission 1

- **Piece:** `collect-read`, the first half of `collect-supabase`, cut off because the whole is too large for one piece. Builder: connect. Risk: high, because it decides what is a zero.
- **Branch:** `feat/collect-read`, **commit** `c0b04785f48374afeb5bcd375da9773e86530a3f`. It stands on `connect-keys` (`9c55e46`).
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/27
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52121287532 and 52121287558 (breaks on purpose). Still running when this was written.

## What is different

`src-tauri/src/collect/read/`: one parser for each answer of Supabase, about 1,650 lines of program over `connect-keys`. Each turns bytes into messages of the contract. They call nobody and store nothing, and until `collect-supabase` nothing calls them.

The query for requests is the one tried on a real log: it knows calls to Edge Functions and more callers. For it, the labels in judge's `docs/stage1/registry/roads.json` changed. The name of a constraint is asked for only with the error 23505.

## Promises

Tests are in `src-tauri/src/collect/read/tests/`.

| Promise | Test |
|---|---|
| 1 | `no_parser_takes_an_error_or_another_shape_for_nothing` |
| 2 | `every_parser_only_says_what_its_file_promises`, and the tests in `counted.rs` |
| 3 | `the_apps_own_checks_are_taken_out_and_do_not_make_sign_in_used`, `a_check_that_went_well_never_takes_a_failure`, `nothing_is_taken_out_before_a_check_shows_that_the_log_holds_them` |
| 4 | `what_a_visitor_typed_is_never_the_name_of_a_constraint`, `a_higher_version_is_a_new_deployment` |
| 5 | `a_check_the_provider_could_not_run_leaves_the_list_open` |
| 6 | `only_what_names_the_region_of_the_project_is_told`, `an_incident_is_open_until_the_page_says_when_it_ended`, `an_incident_that_was_open_never_stays_open_for_ever`, `trouble_in_the_region_lasts_from_the_first_look_to_the_last` |

## Not checked

- All answers in the tests are made up after the documentation and stage 0. None of these parsers has read an answer that came with a real key.
- The query for requests ran on a real log only through the provider's own page. The changed one for constraints has not run at all.
- No open incident has been seen on the status page. Its closed ones were looked at on 2026-12-27.

## Known weaknesses

- Whether the app's check of the sign-in service stands in the log is not known for sure. If it can't be told apart, it counts as a visitor.
- The length of a cell in the statistics of Edge Functions is not documented. It is read from the distance of the rows.
- An incident that names no region is not shown. About half of the last 25 named none.
- The page doesn't say which service a troubled part belongs to.
