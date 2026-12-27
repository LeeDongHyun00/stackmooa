# connect-keys: submission 2

- **Piece:** `connect-keys`. Builder: connect. Risk: high. It repairs the five points of verdict 1; the rest is as in submission 1.
- **Branch:** `feat/connect-keys`, **commit** `9c55e4649d561129dd17425f9862f360cf2b3099`
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/23
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52119209120 (the run before `main` was taken in, 52116349278 at `08c74a4`, is green)

## What is different

About 370 added lines, tests included, in `src-tauri/src/connect/` and `src-tauri/src/net/{provider,run}.rs`, and four new texts. One line of a file of judge changed: `scripts/stage1/home-data.test.ts`, where two made-up key names were added.

| Point of verdict 1 | Now | Test in `connect/tests.rs` |
|---|---|---|
| 1. A password was sent | Only what has the shape of a key of that provider is sent. Everything else is refused on the PC. | `a_password_or_the_key_of_something_else_never_leaves_the_pc` |
| 2. A key that no longer works counted as fine | A 401, or a key that is gone from the vault, marks the connection. No service is suggested while the list of a provider is unread. | `a_key_that_no_longer_works_is_not_called_fine_after_a_restart`, `a_key_that_is_gone_from_the_vault_is_not_called_fine`, `whoever_asks_at_the_same_time_hears_of_the_refusal_too` |
| 3. "Missing" although nobody answered | The look fails and says that nobody answered. Items that only Vercel has ask Vercel. | `a_provider_that_is_down_is_not_a_permission_that_is_still_missing`, `checking_again_what_only_vercel_has_asks_vercel` |
| 4. A silent line was "no answer" | After the time limit the app asks whether there is internet at all. | `a_line_that_swallows_everything_is_no_internet` |
| 5. An old key that begins with `sbp_fc` | It counts as one that may do everything. | `says_which_keys_can_change_things` |

From "can wait", point 1: the ten minutes of a check now begin with its answer.

**Promise 2 is worded anew:** a password of exactly 24 letters and digits in the field of Vercel can't be told from an older Vercel token and is sent to Vercel.

**Correction of submission 1:** if the data file vanishes, the keys stay in the vault.

**`main` with `old-data-file` was taken in** (the only thing after `08c74a4`). An older file doesn't say in `resource` whose a project is. When it is carried over, the provider is read from its connection (`store/copy.rs`). A project whose connection was lost is not guessed: it is left out, and the report says that something is missing. Tests in `store/builds_tests.rs`: `a_file_of_the_build_of_12_25_is_opened_with_everything_in_it`, `a_file_with_the_tables_of_an_earlier_build_goes_aside_and_what_the_user_set_up_is_carried_over`, `a_project_whose_connection_was_lost_is_reported`. Three tests of judge in that file name the second migration now.

## Not checked

- Nothing was tried with a real provider, the real vault with this piece, or in a real app window.
- The exact form of a Supabase key with chosen permissions is not in the documentation. The app accepts `sbp_` and at least 20 letters, digits, `-` or `_`.

## Known weaknesses

- If a line is silent, the answer takes up to 50 seconds instead of 40.
- Points 2 to 7 of "can wait" in verdict 1 are unchanged. Point 8 has changed: `KEY=sbp_…` is refused before anything is sent.
- The other weaknesses of submission 1 hold, except the corrected one.
