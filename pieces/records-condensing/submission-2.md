# records-condensing: submission 2

Replaces submission 1, which had no verdict yet: `records` was repaired after its verdict 1, and this branch now has that repair.

- Branch `feat/records-condensing`, commit `e9eb9ae6bfa8c2496b4731fbba0bb08ef5919ff9`. It contains `main` at `257d769` (with `redact`) and `feat/local-records` as in its submission 2. Merged after `records`.
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/18
- GitHub: https://github.com/LeeDongHyun00/stackmooa/actions/runs/51777357055 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/51777356976 (still running when this was written)

## What is different from submission 1

Everything in `submission-1.md` still holds, except its commit and runs. New, in `src-tauri/src/store/`:

- The three repairs of `records`, with their tests.
- `metrics.rs`: whether the failures before a deployment were read goes by the seconds really read, not by the length of a condensed cell. No test of its own covers this with condensed cells.
- `removal.rs`: every series that goes takes its note about how far it was condensed along, also the series in memory while the disk is full, and one that a batch brings just before the service itself goes. `a_new_series_doesnt_inherit_how_far_a_removed_one_was` covers the plain case only; the other two have no test.

On this PC: the store tests (102), clippy, fmt, type check and lint. The speed was not measured again.
