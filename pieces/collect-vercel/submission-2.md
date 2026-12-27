# collect-vercel: submission 2

- **Piece:** `collect-vercel`. Builder: connect. Risk: middle.
- **Branch:** `feat/collect-vercel`, **commit** `6e81e116ff7940f9771cfcf3be9c6a9a4503b77f`. It stands on `collect-supabase`.
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/29
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52128108257 and 52128108252 (breaks on purpose). Still running when this was written.

## What changed since submission 1

This paper first named `652ff1a`. `6e81e11` only takes in the three repairs of `collect-supabase` (`2046f9a`).

- The run of submission 1 was red: a 404 for the details of a deployment had another meaning than everywhere else. It has the usual one again.
- `collect-supabase` was taken in: nothing is subtracted from the log.
- **The parsers were tried on the shapes of real answers.** The measured answers were kept without their values: only names, types and lengths are left. `src-tauri/src/collect/read/tests/samples.rs` builds answers from them with made-up values. It runs only where that folder is (`STACKMOOA_SAMPLES`), so GitHub skips it; on the PC it passed. The site without functions is read as one without functions, the live deployment comes from the project, and 20 deployments that wait are one message.

## What is different

About 300 lines of program over `collect-supabase`. The same loop reads Vercel projects: the project, its deployments, its domains, the details of the live deployment, and Vercel's status page. New is `src-tauri/src/collect/read/vercel.rs`.

In the collector files: the list of projects is only asked for while connecting, domains are read up to 100 at once, and the status page is read at the address that also tells when trouble ended.

## Promises

Tests are in `src-tauri/src/collect/read/tests/vercel.rs` (V) and `src-tauri/src/collect/tests.rs` (T).

| Promise | Test |
|---|---|
| 1 | V: `another_live_deployment_is_told_once_and_one_that_comes_back_is_recognised`, `a_time_nobody_knows_is_not_made_up` |
| 2 | V: `a_failed_deployment_is_told_and_one_for_a_preview_is_not`, `many_that_wait_are_one_message_and_it_ends` |
| 3 | T: `a_new_deployment_nobody_could_look_at_is_not_one_without_functions`; V: `no_functions_is_not_the_same_as_not_known`, `functions_that_are_missing_once_are_looked_for_again`; T: `a_site_without_functions_is_read_and_looks_healthy` |
| 4 | V: `only_a_domain_vercel_could_not_verify_is_told_and_none_is_called_fine`; T: `a_new_deployment_is_looked_at_and_its_functions_are_not_called_well` |
| 5 | V: `only_what_is_needed_is_taken_from_the_project` |
| 6 | V: `trouble_no_visitor_can_notice_is_left_out` |
| 7 | T: `a_refused_vercel_key_is_said_everywhere_and_not_used_again` |

## Not checked

- All values in the tests are made up, after the documentation and what was measured on 2026-12-27. That a live deployment outside the 20 newest is found follows from asking the project; the shapes can't show it. Nobody has seen the answer for a site with functions, a failed deployment, a rollback or planned jobs. The list of deployments has not been asked for with `target=production` yet; without the filter it was.

## Known weaknesses

- Planned jobs are not read. No rule and no place in the app uses them yet.
- If a rollback happens while the app is off, its time is the time the app noticed it.
- A deployment that failed and was followed by more than 20 other production deployments while the app was off is missed.
- The names of domains stand in the progress of the collector, so that the look from outside knows where to look.
- Which parts of the status page a visitor can't notice is a list in the program. A part with a new name is told.
- Functions stay "not checked yet" until `vercel-stream`.
