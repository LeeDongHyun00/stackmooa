# vault-leftovers: verdict 2

**PASS** for commit `a78a8cb066c447d08bb0108dae7eb65544fb775d`, which contains `main` at `e2d590eadea4b0307cdaab2af84d1e9d21529482`.

Only the five points of verdict 1 and their tests were looked at again. The verifier, an AI (Claude Opus 5.6), read every changed line and ran nothing on the PC. No new reviewer: the repair stays with the points.

## GitHub

All jobs passed for exactly this commit. Engine tests: 153 passed and 1 left out unless asked for (`main`: 136). Compared by name, no test is gone. One of `main` has another name because promise 11 changes what it holds; submission 1 says so.

The test left out is the long one with the real vault. The builder reports that it passed for this repair (711 saves given up, nothing left). It was not repeated here; the verifier ran it three times for submission 1.

## The points

| point of verdict 1 | now | test |
|---|---|---|
| 1. "failed: 0" although an entry stays | One listing decides what goes and what counts, AI keys nobody got the name of included (`vault.rs`, `remove_leftovers`, `is_leftover`) | `a_cleaning_counts_the_entries_nobody_got_the_name_of` has the case of the verdict: `failed: 2`, and `removed: 2` once the store lets go |
| 2. A refusing store is asked more often each time | After a refused save nothing else is asked until a save goes through or somebody cleans (`took_last`) | `a_store_that_refuses_every_save_is_asked_once_for_each`: 1, 1, 1, 1, 1 instead of 2 to 6 |
| 3. Cleaning without the list does not try again | It removes the entries nobody got the name of and still answers `ListUnknown` | `removes_the_entry_of_a_failed_save_as_soon_as_the_store_works_again`, third case |
| 4. A comment says more than the code does | The log names the entry when the save fails. The comment and "Not promised" name the case that is left | read |
| 5. Promise 14 without its limit | 150 ms stand in the promise and at `Sure` | read |

The new promises 10 and 13 are weaker than the old ones in words only: nothing goes that somebody could know the name of, and the one question more after a refused read is there so that no AI key stays.

## Can wait

- A cleaning without the list that could not remove an entry answers `ListUnknown` and says so only in the log. That claims nothing false, but whoever shows the answer should not read "nothing was there" into it.
- The list "for later pieces" of verdict 1 still holds.

## Not checked

As in verdict 1: real dialogs and a locked keychain of macOS, a locked vault of Windows, other programs that change the vault for a long time. Start time and processor share are measured once, for `home`.
