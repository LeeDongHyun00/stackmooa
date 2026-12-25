# records-condensing: submission 4

- Branch `feat/records-condensing`, commit `54f7d3e70d5ca5582cf34e8c088456278f5a7b16`. It contains `main` at `257d769` and `feat/local-records` as in its submission 3. Merged after `records`.
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/18
- GitHub: https://github.com/LeeDongHyun00/stackmooa/actions/runs/51780307976 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/51780307973 (just begun when this was written)

`submission-3.md` still holds, except its commit and runs. An automatic review on GitHub named three points: one was repaired there already (lists from the future), the other two are repaired now. Both faults are in `feat/local-records` as well. They are repaired only here, because nothing uses the store before both are merged.

| what was wrong | what is true now | test in `trouble_tests.rs`, seen failing before |
|---|---|---|
| While the disk is full, one batch of more than 200,000 values was held in memory whole, and everything that waited could go for it | It is given up alone and reported as lost; its cursor is not stored; with room it is stored as usual | `a_batch_that_is_too_large_to_wait_is_given_up_alone`, with and without others waiting |
| A lost gauge was reported one cell too late | From the start of its first cell to its last measurement | `a_lost_gauge_is_reported_for_the_time_before_it_was_measured` |

Promise 12 says the first of them.

On this PC: the store tests (109, with the comparison) before the last merge, which brought only the change of the vault tests; clippy and fmt after it.

**Known weakness:** if something else in a batch that is too large breaks the contract, the batch can be given up instead of refused while the disk is full.
