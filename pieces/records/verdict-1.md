# records, with store-leftovers: verdict 1

**FAIL** for commit `86c7b0b8a8854297905348d43d09c60c9726cb4f`.

GitHub is green for exactly this commit, with the breaks on purpose. One reviewer (AI, Claude Opus 5.6) read the code against the promises, without the submission. The verifier (the same model) made each of the three points below happen with the submitted code, in a build of its own with made-up values.

## What stopped it

All three answer 0 for something nobody has read (promises 7 and 23, must-keep point 4).

1. **A span shorter than the newest cell is 0** (`metrics.rs`, `metric`: `if to - from < newest.step`, then `Known(0.0)` for a count).
   - Errors read up to 11:58, a deployment at 12:00, asked for the errors after it: `Known(0.0)`. Nobody has looked yet.
   - An hour cell with 50 errors, asked for the last 10 minutes: `Known(0.0)`.
   - The reference model says "unknown" here since `home-data`. The comparison with the model of this branch cannot find it, because the old model has the same mistake.
2. **The share before is 0 if the failures were never read** (`metrics.rs`, `share_before`). Requests read for two hours, `http.server_errors` never: `Known(0.0)`. The same if the errors were read only for the last 30 minutes, and the question is about the time before. A rule then says "nothing failed before the deployment" and blames the deployment. Whether the failures were read in that time has to be asked, as `metric` does for a label.
   - The model has the same gap (`readShareBefore` in `scripts/stage1/lib/world.ts`), also in `home-data`. That file belongs to the window's builder. The repair here does not have to wait: name it as a difference to the model until the model follows.
3. **A batch that arrives while a service is being removed can leave a wrong 0** (`removal.rs`, `remove_service`). The series without labels goes, a batch brings it back and adds 5 to the label `/orders`, then the label goes, and the app is stopped. Asked for `/orders` in that minute: `Known(0.0)`. The verifier took these steps one after the other; the lock is free between them. The test for a removal that stopped halfway has no batch in between.

## Can wait

- **If the database file is gone and its `-wal` is still there, the `-wal` is deleted**, as the submission says. Seen: 8 KB gone, no line about it, and `secret_refs` answers `Known([])`, "every other secret belongs to nothing". Putting it aside, and setting the mark for lost secrets, has to come before anything deletes secrets by that list.
- Start at login on Windows: a mark "off" of the user hides an entry for all users, so "switched off" is answered although Windows still starts the app (`autostart/windows.rs`, `judge`). Each of the two places should be judged by itself.
- Starting over does not carry over places the user has moved, problems the user has folded or roads the user has hidden, and does not say so. Nothing writes them yet; it has to come with the first that does.
- A `stale_after` far in the future is taken in, and the place would look fine after its collector has stopped. A limit has to come before the first real collector.
- `quality` belongs to the whole series: one measured batch turns weeks of estimates into measured ones, and no reader gets to see it.
- A database whose first page cannot be read answers with a general error, and starting over fails each time (likely, not tried).
- If data waits because the disk is full and writing then fails for another reason, the minutes count as "app was off".
- Promise 13 says 2 hours; what is older than 1 hour 50 goes along with it. The time for one collection (promise 27) is printed, not tested.
- Files put aside and backups still hold the history of a removed service. The user should be told.

## Not checked

- A full disk, a damaged disk and a power cut in reality; macOS.
- The speed was not measured again.
- Promise 26 comes with `records-condensing`.
