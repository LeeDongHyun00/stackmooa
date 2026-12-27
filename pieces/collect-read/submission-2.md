# collect-read: submission 2

- **Piece:** `collect-read`, the first half of `collect-supabase`, cut off because the whole is too large for one piece. Builder: connect. Risk: high, because it decides what is a zero.
- **Branch:** `feat/collect-read`, **commit** `4401640c2e16efff155d5dec26a083f13444ec74`, with `main` (`ffe18fc`) taken in.
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/27
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52124841547 and 52124841367 (breaks on purpose). Still running when this was written.

## What changed since submission 1

- **Nothing is subtracted from the log any more.** The app's own check stands there under the name of Supabase's own tool, and the query leaves that name out. Submission 1 took one real sign-in away for each check. From the counts of `usage.api-counts` the checks are still taken out. This also changed judge's `roads.json`, `from-provider.ts`, its tests, one line in `mutants.ts` and two papers.
- **The parsers were tried on the shapes of real answers.** The measured answers were kept without their values: only names, types and lengths are left. `src-tauri/src/collect/read/tests/samples.rs` builds answers from them with made-up values. It runs only where that folder is (`STACKMOOA_SAMPLES`), so GitHub skips it; on the PC it passed.

## What is different

`src-tauri/src/collect/read/`: one parser for each answer of Supabase, about 1,550 lines of program over `connect-keys`. Each turns bytes into messages of the contract. They call nobody and store nothing, and until `collect-supabase` nothing calls them.

The query for requests is the one tried on a real log: it knows calls to Edge Functions and more callers. For it, the labels in judge's `docs/stage1/registry/roads.json` changed. The name of a constraint is asked for only with the error 23505.

## Promises

Tests are in `src-tauri/src/collect/read/tests/`.

| Promise | Test |
|---|---|
| 1 | `no_parser_takes_an_error_or_another_shape_for_nothing` |
| 2 | `every_parser_only_says_what_its_file_promises`, and the tests in `counted.rs` |
| 3 | `nothing_is_taken_out_for_the_apps_own_checks`, `recent_counts_become_one_series_for_each_place`, `a_check_is_found_near_its_minute_and_takes_nothing_from_the_others` |
| 4 | `what_a_visitor_typed_is_never_the_name_of_a_constraint`, `a_higher_version_is_a_new_deployment` |
| 5 | `a_check_the_provider_could_not_run_leaves_the_list_open` |
| 6 | `only_what_names_the_region_of_the_project_is_told`, `an_incident_is_open_until_the_page_says_when_it_ended`, `an_incident_that_was_open_never_stays_open_for_ever`, `trouble_in_the_region_lasts_from_the_first_look_to_the_last` |

## Not checked

- No parser has read the values of a real answer, only the shapes. So how a real answer writes a time, the name of a place or a state is known from the measuring notes, not from a test. Shapes are there for the list of projects, the health, the plan and the five log queries. For the rest (counts, statistics, disk, backups, advisors, metrics) there is no new one.
- The sample that was thought to be cut (`limit-1000`) has only 530 rows. The two with 1,000 rows are read as cut.
- The changed query for constraints has not run on a real log.
- No open incident has been seen on the status page. Its closed ones were looked at on 2026-12-27.

## Known weaknesses

- Found after this was sent: a finding of the Advisors changes its key when another one about the same table goes. It is repaired in `collect-supabase` (`2046f9a`), which stands on this piece.
- The app on another PC also adds to the counts of `usage.api-counts`. Those can't be told apart.
- The length of a cell in the statistics of Edge Functions is not documented. It is read from the distance of the rows.
- An incident that names no region is not shown. About half of the last 25 named none.
- The page doesn't say which service a troubled part belongs to.
