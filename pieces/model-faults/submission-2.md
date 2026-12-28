# model-faults: submission 2

Branch `feat/model-faults`, commit `e6e4d85113b1b33c0206e330501a0292c9088628`, [PR 25](https://github.com/LeeDongHyun00/stackmooa/pull/25). It stands on `main` (`ffe18fc`). Risk: middle.

GitHub: complete run [52127506072](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52127506072), green. Breaks on purpose [52127505974](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52127505974), green.

## What is different since submission 1

Verdict 1 failed promise 3: failures that only the value of a longer span knows were left out, and the app said that all is well.

- **An hour that sticks out of the last hour (rows 2 and 3):** `lastHour` in `unread.ts` no longer counts it as read, because the sum does not hold it. The card then speaks only of the time that was read.
- **Failures by the hour, requests by the minute:** new `missesFailures` in `unread.ts`. The card says that it can't be checked.
- **Finer cells that missed something (row 4):** `replaced` in `world.ts` now lets the longer count win if anything is missing in the finer ones and its value is larger than their sum. The rule in `02-data-format.md` is changed with it. The Rust store does the same (`cells.rs`, `condense.rs`).

## Promises

| Promise | Test in `scripts/stage1/home-data.test.ts` |
|---|---|
| 3 | "an hour in one value that sticks out of the last hour is not counted as read" |
| 3 | "failures of an hour are told although most of its minutes were read and show none" |
| 3 | "requests are not said to be fine while their failures come only by the hour" |
| 3 | "a few minutes seen live do not hide the hour they are part of" (changed) |

All four fail on the code of submission 1. The other promises have the tests named there. `store::model::the_store_answers_like_the_model` puts the same questions to the Rust store.

## Not checked

- Nothing here was tried with a real service. How long the spans of Edge Functions are is not confirmed.

## Known weaknesses

- In rows 2 and 3 the headline can still be calm: the card says for how long it was read, and the failures of the older hour are not told as such.
- The eight points under "Can wait" of verdict 1 are not done.
- The rules look at ten minutes. Where a provider gives one value an hour, `a-10.failing-now` can never judge. The place itself shows its failures, but no finding opens.
