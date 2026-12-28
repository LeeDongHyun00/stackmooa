# model-faults: verdict 2

**PASS** for `e6e4d85113b1b33c0206e330501a0292c9088628`.

Judged by an AI (Claude Opus 5.6). Only the point that stopped verdict 1, the repair and its tests were looked at. The repair stays within that point, so no new reviewer read it. Tried with the model itself and made-up values.

## The point that stopped it

| What was read | Before | Now |
|---|---|---|
| An hour as one value with 30 or 100 of 120 failed, then live minutes | a card that spoke of the whole hour and left the failures out, `ok` | "still collecting" for seven minutes, then the card names only the minutes that were read; tried at every minute until the hour lay outside |
| Failures only by the hour, requests by the minute | failures left out, `ok` | "could not be checked", at each of the 65 minutes tried |
| 10, 47, 48, 55, 57, 58 or 59 of 60 minutes read without a failure; the value of the hour knows 30 | `ok` from 48 minutes on | 30 of 120 failed, each time |

The three breaks on purpose for this (`mutants.ts`) are noticed on GitHub. The Rust store is changed in the same way and is compared with the model there.

## What holds

GitHub: complete run 52127506072 and breaks on purpose 52127505974, both for this commit, green. The other promises were judged in verdict 1. The commit also brings in `main`; that was not judged again.

## Can wait

1. In the first row the headline stays calm for the rest of the hour, although 100 of 120 requests failed shortly before. The card says for how long it was read, but nobody learns that there were failures. It is named in the submission. It gets important if a collector ever gives hourly values and live ones for the same place.
2. The eight points of verdict 1.

## Not checked

A real service. The Rust side was read, not run again.
