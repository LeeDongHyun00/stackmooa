# vault-leftovers: submission 1

- Branch `fix/vault-leftovers`, commit `344b90d`, contains `main` at `d47e870`
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/15

## What is different, and how to see it

The storage of tokens (`src-tauri/src/secrets/`) no longer leaves an entry in the vault that nobody knows of: not after a failed save, and not when the caller goes away before, during or after a save. No command uses the vault yet, so the app looks and behaves as before. What changed shows only in the tests: `cargo test --lib secrets::`.

Against the real vault of Windows, about 25 seconds: `cargo test --lib saves_given_up_at_any_moment -- --ignored --nocapture`. It prints how often each moment was hit.

## Checks

| check | result |
|---|---|
| install, ci commands, typecheck, lint, fmt, build, audit, clippy | pass |
| window tests | 118 pass |
| engine tests | 151 pass, 1 ignored (the long one above, run by itself) |
| installer | builds |
| window | 165 frames a second, nothing moves that should not |
| scenes, random, timing | pass on GitHub (Windows) for exactly this commit, not run on this PC |
| GitHub, Windows and macOS | all 12 pass |

- The common command ran with `--only`, without scenes, random and timing: other work kept the PC busy.
- One test was renamed: `is_over_when_the_clock_goes_back` is now `is_over_when_the_clock_goes_far_back`, because a step of up to 5 seconds no longer counts (promise 11). None was removed.

## Promises

"Broken" says how many ways of breaking the promise were tried, and how many of them made a test fail. Each break was one change in a copy of the code.

| | tests | broken |
|---|---|---|
| 1 | `a_failed_save_leaves_no_entry_behind`, `removes_the_entry_of_a_failed_save_as_soon_as_the_store_works_again` | 3 of 3 |
| 2 | `skips_a_read_nobody_waits_for_any_more` (it holds saves, reads, removals and a cleaning) | 1 of 1 |
| 3 | `an_entry_whose_name_nobody_got_goes_again` | 1 of 1 |
| 4 | `an_entry_whose_name_nobody_read_goes_again` | 1 of 1 |
| 5 | the tests of 3 and 4 for an AI key; `saves_given_up_at_any_moment_leave_nothing_in_the_real_vault` for the real vault | 1 of 1 |
| 6 | `an_entry_whose_name_was_read_stays`, and most tests with the real vault | 1 of 1 |
| 7 | `a_token_leaves_no_trace`, `a_short_name_has_the_kind_and_the_start_of_the_id` | 4 of 4 |
| 8 | `skips_a_read_nobody_waits_for_any_more` | 3 of 3 |
| 9 | `goes_on_after_a_leftover_that_could_not_be_removed`, `counts_the_leftovers_that_could_not_be_removed` | 2 of 2 |
| 10 | `removes_nothing_without_the_complete_list`, `removes_only_what_no_row_refers_to` | 4 of 4 |
| 11 | `is_over_when_the_clock_goes_far_back` | 2 of 2 |
| 12 | `nobody_else_gets_the_token_while_it_is_being_saved`, `hands_the_token_and_its_provider_over_for_one_successful_save`, `is_over_after_ten_minutes`, `tells_an_unknown_check_from_an_old_one` | 4 of 4 |
| 13 | `asks_a_store_that_refuses_only_once_and_says_why`, `says_why_the_store_cannot_be_used` | 2 of 2 |
| 14 | `only_the_same_value_counts_as_saved`, `never_says_saved_or_removed_when_the_change_is_lost`, `waits_long_enough_to_see_a_change_that_is_lost_a_moment_later` | 4 of 4 |
| 15 | `takes_any_number_of_schemes_away` | 1 of 1 (the test program itself ends) |
| 16 | `a_token_leaves_no_trace`, `never_shows_the_value` | 3 of 3 |
| 17 | the end of every test with the real vault | 1 of 1 |

38 breaks in all, every one noticed.

**The long test (promise 5).** 10 callers, 40 rounds each, two saves in a round, seed 20261225; every caller goes away after a random time of up to 450 ms. It passed 19 of 19 times. The last run, on this commit: 710 saves given up, of which 198 had not begun, 258 were running and 254 were answered but not read. Another 90 got their name. The numbers differ a little from run to run, because the vault does not always take the same time; the test fails below 600, or below 20 for any of the three moments. Before the repair it failed.

## Could not be checked

- A locked vault and a refused dialog of the real system, on both systems: stand-ins only.
- The long test on macOS. The short tests pass there with the real keychain.

## Known weaknesses

- What "Not promised" says: an AI key can stay if the save, the removal and the app all fail one after the other.
- Windows itself can lose or bring back an entry when several writers change the vault at the same moment and one of them stalls: a change already confirmed to somebody else is then overwritten. Found with ten writers at once, in 2 of about 30 runs, and there entries came back that had been removed. The app changes the vault from one thread only, one change after the other, so it does not do this to itself; another program could. The long test therefore lets its own ten callers change the vault in turn. An entry that comes back this way is found by the cleaning, except an AI key.
- Whoever repeats the breaks: taking the pause away (14) and nesting the calls (15) leave entries named `StackMooa/test-…` in the vault, because the first loses removals and the second ends the program before it can tidy up. Mine were removed by name.
- `BeingSaved` and `Saved` have no text of their own yet; they reach the window as `error.internal`. The command that saves a checked token has to answer both itself.
