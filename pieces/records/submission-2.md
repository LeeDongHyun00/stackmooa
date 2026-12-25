# records, with store-leftovers: submission 2

- Branch `feat/local-records`, commit `8b6efe8da3b18a01c7d3333fa6ad6e7d7291b52e`, contains `main` at `257d769`
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/14
- GitHub: https://github.com/LeeDongHyun00/stackmooa/actions/runs/51777067471 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/51777067467 (still running when this was written)

Only what stopped the piece in verdict 1 is repaired, and `main` is taken in. Everything else is as in `submission-1.md`.

## The three points

All tests are in `src-tauri/src/store/` and were seen failing before the repair.

| point | what is true now | test |
|---|---|---|
| 1 | A span shorter than the newest cell is unknown (`metrics.rs`, `metric`) | `a_span_shorter_than_a_cell_is_unknown`: both examples of the verdict |
| 2 | A share before is unknown unless its failures were read for at least 80 % of the time in which the requests were read (`share_before`). Failures that come only with a label do not count as read | `a_share_before_is_unknown_where_the_failures_were_not_read`: never read, only the last 30 minutes, half of the time, one long cell that only touches the time, only a label |
| 3 | Removing looks up before every single step which series goes next, in the same turn as deleting it. So a label only goes, or stays alone, when no series without labels is there (`removal.rs`) | `a_batch_in_the_middle_of_a_removal_leaves_no_zero_for_a_label`: asks after every step |

The test for point 3 also found the same fault while the disk is full: the batch then waits in memory and made the label 0 from there. That is repaired too, and the test runs both ways.

## Promise 8

It now names five differences to the model instead of three; the two new ones are points 1 and 2. In the comparison:

- Point 1 is corrected before comparing, as the split was already.
- For point 2 the model itself adds up how long failures and requests were read. Where cells of different length leave that open, the question is left out: that is about four of ten questions about a share. The test above covers what is left out only with its own examples.

## What came with `main`

Its schema wants to know for every value how long it was really read (`known_sec`): the whole length of the cell here. `records-condensing` uses it. The test about skipped parts and the comparison follow the new form of the map.

On this PC: the store tests (78, with the comparison), clippy, fmt, type check and lint. The speed of promise 27 was not measured again; removing now does one more small lookup for each series, reading a share up to two more readings.

## Could not be checked, known weaknesses

As in `submission-1.md`. The points under "Can wait" in verdict 1 are left as they are.
