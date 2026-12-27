# collect-vercel: submission 3

- **Piece:** `collect-vercel`. Builder: connect. Risk: middle.
- **Branch:** `feat/collect-vercel`, **commit** `36ce2dc752b4d9ff8755422dcc6e46973d7857c9`. It stands on `collect-supabase` (`a4f5d6b`).
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/29
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52130610311 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/52130610130. Still running when this was written.

This replaces submission 2, which was not judged yet. What that paper says still holds, except for the following.

## What changed since submission 2

The repairs of `collect-read` and `collect-supabase` were taken in. The faults their verdicts name were looked for here too, and three were found:

| Fault | Now | Test |
|---|---|---|
| "No functions" stayed when the project could no longer be read | It counts only while both the project and the details of its live deployment do | `a_site_is_without_functions_only_as_long_as_its_project_can_be_read` in `collect/tests.rs` |
| A finished deployment in an unknown sub-state was passed over | The answer is an error | `a_finished_deployment_in_a_state_nobody_knows_is_not_passed_over` in `read/tests/vercel.rs` |
| Trouble still listed ended when the page named other parts | It stays open while the page lists it | `trouble_that_is_still_listed_stays_open_when_its_parts_change` in `read/tests/vercel.rs` |

They belong to the promises 3, 7 and 6.
