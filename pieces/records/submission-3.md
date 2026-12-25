# records, with store-leftovers: submission 3

- Branch `feat/local-records`, commit `0010bbe6181d49091e7a68506f4dae437cbbe886`, contains `main` at `257d769`
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/14
- GitHub: https://github.com/LeeDongHyun00/stackmooa/actions/runs/51778816439 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/51778816457 (just begun when this was written)

`submission-2.md` holds unchanged. One commit is new, and it changes tests only: `src-tauri/src/secrets/tests/system.rs` and `traces.rs`.

GitHub was red for submission 2: `two_callers_at_once_both_get_what_they_asked_for` found an entry again that it had removed. Its two callers share one thread that changes the vault, so within that test nothing overlaps. Other tests wrote to the same real vault at the same time, and Windows can undo a finished change then. The tests that write to the real vault now take turns (`alone`).

**The cause is not proved.** On this PC the old tests did not fail in 25 runs of all vault tests, nor in 18 runs of this one, three at a time. The new ones did not fail in 12 runs, which says little for that reason. Clippy and fmt are clean, and no test entry was left in the vault.

`no_change_is_lost_while_others_change_their_entries` still overlaps with itself, on purpose, so it can in principle still meet the same thing.
