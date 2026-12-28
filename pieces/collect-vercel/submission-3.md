# collect-vercel: submission 3

- **Piece:** `collect-vercel`. Builder: connect. Risk: middle.
- **Branch:** `feat/collect-vercel`, **commit** `0f4bbfc3d30b4b0be6ed814152fd782eb693a5b5`. It stands on `collect-supabase` (`70c24c9`, submission 3).
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/29
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52199957990 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/52199957970. Still running when this was written; nothing more is pushed to this branch until they are through.

## A newer commit since this paper was first sent

Nothing of this piece itself changed. `main` and the newer `collect-supabase` were taken in. The runs of the commit named before (`5827d67`) had the same three failed parts as `collect-read`, for the same reason.

## What changed since submission 2

The repairs of `collect-read` and `collect-supabase` were taken in. Tests are in `src-tauri/src/collect/tests.rs` (T) and `src-tauri/src/collect/read/tests/vercel.rs` (V).

| Point of verdict 2 | Now | Test |
|---|---|---|
| 1. "No functions" when the project can't be read | It counts only while both the project and the details of its live deployment do, and every look at the project says so anew. | T: `a_site_is_without_functions_only_as_long_as_its_project_can_be_read`, `a_refused_vercel_key_is_said_everywhere_and_not_used_again` (now also AP-4) |
| 2. Live deployment missing | If one was live before, the answer is an error, and the old one stays remembered. | V: `a_live_deployment_that_is_missing_from_the_answer_is_not_forgotten`; T: `a_project_whose_live_deployment_went_missing_is_not_called_read` |
| 3. Rows without the target | Any row that is not `production` makes the list unread. So does a finished one in an unknown sub-state. | V: `a_failed_deployment_is_told_and_a_list_with_others_is_not_read`, `a_finished_deployment_in_a_state_nobody_knows_is_not_passed_over` |

From "can wait":

- A clock that is behind no longer makes many events of one. T: `a_failed_deployment_is_one_event_also_with_a_clock_that_is_behind`
- A project that was never deployed has a line for AP-4. T: `of_a_project_that_was_never_live_nobody_knows_whether_it_has_functions`
- The general test for wrong shapes also runs for the project, its deployments and its domains.

Trouble on Vercel's status page stays open while the page lists it, also if its parts change. V: `trouble_that_is_still_listed_stays_open_when_its_parts_change`

## Promises

The table of submission 2 still holds, with the tests above. For promise 2: a preview is not asked for, and a list that holds one is not read.

## Not checked

As in submission 2. Above all, the filter `target=production` has still not been tried on a real answer. If it does nothing, OP-1 will say that the answer has another shape.

## Known weaknesses

- If somebody deletes the live deployment without another one taking its place, OP-1 stays "another shape" until something is live again.
- The rest of "can wait" is open, and the weaknesses of submission 2 still hold.
