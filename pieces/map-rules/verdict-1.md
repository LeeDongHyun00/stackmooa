# map-rules, with demo-data in it: verdict 1

**FAIL** for commit `4e2c0c733f357b4084e5ea723f791c9a30292585`, compared with `main` at `e2d590eadea4b0307cdaab2af84d1e9d21529482`.

The map itself holds: silence, order and parts take nothing away. Four cases stop the piece. In three of them something reads as fine that is not or was not read; in one the wrong place gets the failures.

## GitHub

- Passed: scenes (`map.test.ts` included), timing, wording, generated files, dependencies.
- **Failed: the job of the app,** at `two_callers_at_once_both_get_what_they_asked_for` in `secrets/tests/system.rs`: an entry removed from the real vault was there again. This piece does not touch that code, and `vault-leftovers` changes that test. It does not count against this piece. But the installer was skipped after it, so the next submission needs a green run.
- Still running when this was written: random situations and the mutants.
- No test is gone. One was renamed ("refused" instead of "failed"). `selftest` has 62 tests (38 on `main`), `scenes-review` 92 (38), `map.test.ts` is new.

## Code review

One reviewer, "monitoring rules and their data". The reviewer is AI, Claude Opus 5.6, and so is the verifier. The four points below were made to happen by the verifier with the submitted engine.

## What stopped the piece, the largest first

1. **Realtime turns everybody away, and nothing says so** (must-keep 4; promise 17). `lib/from-provider.ts`, `fromGatewayLog` leaves the refused requests of Realtime out; `lib/card.ts`, `cardNotes` then counts every request as an opening.
   - See it: an hour with 4 requests a minute to Realtime, all answered with 4xx. The place has health `ok`, its text says 240 requests, the card says it was opened 240 times, the road is `measured` and not failing.
   - Why: after a change of key no chat or live view works, and the app counts 240 successes. The blind spot in the texts speaks of missing alerts, not of a false count.
2. **Failures of a Flutter app are put down to the functions** (blames the wrong one; promise 10). `registry/roads.json`, `callers`, and the query in `collectors/supabase-logs.json` know React Native and Swift, but not Flutter.
   - See it: a project with Edge Functions and a Flutter app, 10 requests a minute to the Data API, half of them fail. The caller becomes `unknown`. The road Edge Functions → Data API is painted as failing with 50 %, and there is no road from the users at all.
   - The label is in Supabase's public code: `supabase_common` of `supabase-flutter` writes `framework=flutter`. Look at the other official libraries for phones too, the one for Kotlin first.
3. **Storage is `ok` for up to an hour while its log can't be read** (must-keep 4; demo-data 4). `registry/items.json`: SB-1, the status of the project, is the main item of Storage and Realtime, but their numbers come from the log.
   - See it: the permission for logs is gone, the status of the project can still be read. The Data API says "can't check". Storage keeps health `ok` with the numbers of the part of the hour that was read, and becomes `unknown` only when the whole hour is unread.
   - `main` has the same main item, but this is the piece that promises to repair it. `lost-connection` misses it because it cuts everything at once.
4. **A failed health check of the app erases a user's failure** (must-keep 4). `lib/from-provider.ts`, `ownRequests`: request, failure and refusal of a check are each looked for on their own, up to a minute away.
   - See it: the check gave up at second 30, the log has its request in minute 0 without a 5xx. In minute 1 a user's unlabelled request gets a 500. Result: requests `[0, 1]`, failures `[0, 0]`.
   - At its worst: one failing request of a user every other minute, and a check a minute that the app gave up on. Login then shows 30 requests and no failure, and no problem opens. With checks that got an answer, "requests are failing" opens.
   - A failure must not be taken from a step from which no request was taken. When the log does not show whose failure it was, it is safer to leave it with the users.

## Can wait

Made to happen:

- A PC clock that is 90 s off counts as right (`lib/clock.ts` lets 120 s through), but a check is looked for only 60 s around its time. It then counts as a user, and login is "in use" for good (promise 22).
- One failure in 50 requests: the place says "50 requests in the last hour" without the failure (demo-data 11). `lib/home.ts`, `requestSummary` returns before it.
- "There are no functions" never gets old (promise 7). If the one look at a new deployment fails, functions stay off the map until their first log line.

Named by line, not tried:

- A time in the future stays in the memory of the map for good (`lib/map.ts`, `widen` and `addRead`).
- `FunctionStats[]` cannot say that one function was not read; the sum then counts as measured. To be settled before the collector is written.
- `checkRoads` does not notice a missing road.
- `contracts/ingest.ts` names a field `lookBackSec` that `roads.json` does not have.

`main` has these too, and they do not count here. They should be settled before the Rust engine is written:

- **With statistics by the hour, failures vanish 15 minutes later.** 120 calls of Edge Functions in one hour, 30 failed: at the full hour the place says so, and no problem opens. At a quarter past it is `ok` and `clear` with "no requests", while its road is still red with 25 %. `lib/world.ts`, `readMetric` gives 0 where the cell is longer than the window. How long the provider's cells are has not been confirmed.
- Two reads of the same database errors count the duplicates twice and can hide the others (`lib/verdict.ts`, `sumOf`); not tried.
- A single finer cell pushes a whole longer one out (`lib/world.ts`, `cells`); not tried.

## Not checked

- **No jury has seen what changes on the bare screen.** It will see it as part of `home`.
- The labels of the callers in a real log, and any real answer of a provider.
- Whether all 226 mistakes are caught: the mutants were still running.
- The differences listed for promise 26 were not compared again.
- Rust collectors and store: they do not exist yet.
