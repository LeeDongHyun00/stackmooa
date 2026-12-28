# signs-of-life: submission 2

- **Piece:** `signs-of-life`. Builder: connect. Risk: high.
- **Branch:** `feat/signs-of-life` on `main` (`ee2c522`), **commit** `655f022`
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/34
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52254869012 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/52254869122. Still pending when this was written. On `5976d98` one Rust test of 750 was red: `every_collector_of_the_files_gets_an_address` took the braces of a pattern in the question for a placeholder nobody had filled in. `655f022` changes only this test.
- New since submission 1: `4542247` (texts) `f321540` (this repair) and `5976d98` (one point of "Can wait", see below).

## What stopped it

L = `src-tauri/src/collect/life_tests.rs`, R = `src-tauri/src/collect/read/tests/life.rs`.

| Point | Now | Test |
|---|---|---|
| 1 | Only a project with a connection counts. Without one `life_today` gives null. | L: `after_a_change_of_project_only_the_new_one_counts` |
| 2 | Five minutes become one cell only if none of them is still missing or will be asked about again (`Reach::open`). So a part cut off a five loses nothing either. | L: `whatever_happens_in_between_every_save_counts_once`: a save every minute, 12 runs with sleeps, restarts and failures in any order. R: `minutes_that_will_be_asked_about_again_stay_minutes` |
| 3 | New field `isLastKnown`: whether everything after `lastAt` was read, as far as `readTo`. If false, a later one may be missing. | L: `a_last_one_is_only_the_last_if_all_after_it_was_read` (63 hours) |

With the old behaviour put back, each of these tests fails.

## To do before a screen shows it

| Point | Now | Test |
|---|---|---|
| Save before midnight | Whatever the log shows around it can explain a rise, on both sides of midnight | L: `a_save_before_midnight_is_not_written_elsewhere_after_it` |
| `only_changes` | Carries `callsFunctions`. The cases are explained in `ipc.ts` too. | L: `five_cases_are_told_apart` |
| `isByServer` | About today. If none was today, about the day before the last one. | R: `a_table_only_a_server_writes_to_now_says_so_although_a_person_did_before` |
| `removed` | The contract says that these are requests and that nobody knows whether they met a row | only read |
| After an update | An old reach without `fromMs` counts from the look back on, after its next answer | `spans.rs`: `what_an_older_version_wrote_counts_from_the_look_back_on` |
| Memory that can't be read | Not known at first, then the day is read anew | L: `what_can_not_be_read_any_more_is_no_quiet_day` |

## Also done from "Can wait"

Over 500 names: what there is no room for now sets `someMissing`, and calls of functions make room before anything that is shown. R: `what_there_is_no_room_for_is_said_to_be_missing`.

## Run here

The Rust tests of `collect::` (177, on `5976d98`) and `contracts::` (on `f321540`), clippy, fmt, the type check of the window, the check of the stage 1 papers. One more reviewer read the repair.

## Known weaknesses

- **`isByServer` can be false although only a server wrote today:** if one answer covers both sides of midnight and a person wrote before it. The answer says only that a person was among them, not when.
- If the clock is set back by more than an hour, up to four minutes can count twice.
- Everything else under "Can wait" in verdict 1 is as it was, and so are the weaknesses in submission 1, except those repaired here.
- A table the person chose stays chosen after a change of project, also if the new one has no such table.
