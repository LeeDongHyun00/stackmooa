# vault-leftovers: submission 2

- Branch `fix/vault-leftovers`, commit `a78a8cb`, contains `main` at `e2d590e`
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/15
- GitHub: all jobs passed, https://github.com/LeeDongHyun00/stackmooa/actions/runs/51766371746

## The points of verdict 1

The tests for 1 to 3 failed before the repair, with the numbers the verdict gives. Two did not: `an_entry_that_stays_keeps_none_of_the_others` guards the new stop at the first refusal, and `a_token_leaves_no_trace` already looked for such a line.

| | now | test |
|---|---|---|
| 1 | One listing decides what goes and what counts. An entry nobody got the name of counts as removed or failed like any other, also an AI key. | `a_cleaning_counts_the_entries_nobody_got_the_name_of`, `only_the_same_value_counts_as_saved` |
| 2 | Five refused saves ask the store once each. After a refused save nothing else is asked until a save goes through or somebody cleans. If an entry clings while saving works, each save asks for one such entry at most and begins with another one the next time. | `a_store_that_refuses_every_save_is_asked_once_for_each`, `an_entry_that_stays_keeps_none_of_the_others` |
| 3 | A cleaning without the list removes these entries too, and still answers `ListUnknown`. If the store refuses then, the answer is an error. Promise 10 says it this way now. | `removes_the_entry_of_a_failed_save_as_soon_as_the_store_works_again` |
| 4 | The log names the entry as soon as a save fails, not only after a failed removal. The comment and "Not promised" name the case that is left: the app ends between the write and the answer. | `a_token_leaves_no_trace` |
| 5 | Promise 14 and the comment at `Sure` say 150 ms. | |

One question more is left on purpose: if the value was written and only reading it back is refused, its removal is tried once at once. The entry is known to be there, and an AI key would stay for good if the app ended (`a_failed_save_leaves_no_entry_behind`).

## Checks on this PC

All tests of `secrets` (57), clippy, fmt. The long test with the real vault of Windows passed: 711 saves given up (193 before they began, 264 while they ran, 254 after the answer), nothing left. No test was removed or renamed.

## Could not be checked

As in submission 1: a locked vault and refused dialogs of the real systems, and macOS. The known weaknesses there still hold. The points "for later pieces" are not touched.
