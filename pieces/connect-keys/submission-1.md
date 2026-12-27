# connect-keys: submission 1

- **Piece:** `connect-keys`. Builder: connect. Risk: high.
- **Branch:** `feat/connect-keys`, **commit** `8b7d3259f3f22445b8df8f5dbae1c4c8ec05523d`
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/23
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52110509353

## What is different

The Rust side of connecting: check, keep, swap and remove a key, find the projects, begin and remove a service, its settings, and what each missing permission means. The new code is in `src-tauri/src/connect/`, with its commands in `src-tauri/src/commands/`. No screen uses it yet; that is `connect-screens`.

About 1,900 changed lines of program, more than the 1,500 of the README. Cutting it would have left keys that can be kept but not removed.

**Files of judge that changed:** `migrations/0002_disconnected_projects.sql` (a draft, so that a project outlives its connection; judge was told and has not answered yet), `store/mod.rs`, `store/setup.rs` and its tests (new), `store/tests.rs`, `store/trouble_tests.rs`, a comment in `store/removal.rs`, `contracts/schema.sql`. `old-data-file` touches the same files: whoever is merged second adapts.

## Promises

Tests are in `src-tauri/src/connect/tests.rs` unless named otherwise. They run against a server of their own with made-up keys.

| Promise | Test |
|---|---|
| 1 | `a_saved_key_is_in_the_vault_and_only_its_name_in_the_file` |
| 2 | `keys_that_open_everything_are_refused_before_anything_is_sent` |
| 3 | `a_row_that_can_not_be_written_leaves_no_key_behind`, `a_vault_that_refuses_or_hangs_keeps_nothing_and_the_same_check_works_later` |
| 4 | `removing_goes_vault_first_and_the_project_comes_back_under_its_old_name`; `store/setup_tests.rs`: `a_file_of_the_first_version_keeps_its_projects_and_who_they_belong_to` |
| 5 | `a_removed_service_leaves_no_key_and_no_record_and_can_be_made_again` |
| 6 | `a_swapped_key_keeps_the_service_and_leaves_no_old_key`, `an_answer_that_comes_too_late_changes_nothing` |
| 7 | `missing_and_could_not_be_checked_are_two_different_things`, `what_was_tried_in_one_organization_is_not_said_of_another`, `a_new_key_brings_its_own_permissions` |
| 8 | `no_internet_no_answer_and_nobody_knows_are_told_apart_and_blame_no_key`, `a_key_that_was_revoked_is_not_passed_over_in_silence` |
| 9 | `nothing_is_called_read_or_fine_before_it_was`, `a_missing_permission_stands_at_its_items_until_a_new_look_finds_it` |
| 10 | no test of its own: `net` sends only GET, as before |

## Not checked

- Nothing was tried with a real provider or in a real app window.
- How Vercel pages its list of projects and how it tells the last day of a token are taken from its documentation only.

## Known weaknesses

- A key that has run out gets the same answer as a wrong one, so the app names both.
- A Vercel token for the full account perhaps lists only the projects of the personal account, and the list still counts as whole.
- If the disk fails right after the key was taken from the vault, its row stays. Removing it again clears it.
- If an old copy of the data file is put back, a key that was swapped since could be cleaned away as one without a row.
- If the data file vanishes between two starts, the app begins anew and clears away the keys nobody belongs to: they have to be made again.
- Every check begins with a fresh count of requests, so a rest that the provider asked for is not kept when the check is repeated at once.
- After a restart without a service, missing permissions read "not checked yet" until the next look.
- `home_subscribe` answers `not_found` for a real service until judge's function for the picture exists.
