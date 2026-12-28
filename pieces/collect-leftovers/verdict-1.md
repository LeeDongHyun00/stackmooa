# collect-leftovers: verdict 1

**PASS for `b48b33ef49dbf09050a490d8d75700660a0b9fef`, as soon as its two runs are green** (52206076548 and 52206076503; both were still running when this was written). If one turns red, this is no PASS.

Judged by an AI (Claude Opus 5.6), with one new reviewer of the same model. Every answer was made up.

**The same goes for the pieces below it.** `36b982d` is called "passed" in the submission, but verdict 3 of `collect-vercel` waits for its runs, 52204553895 and 52204553685, and they are not through. What `50a376c`, `07f0f39` and `36b982d` add was compared: only `main`, the one line of the test and the generated file. Nobody has to look at them again.

## What holds

| Promise | Seen |
|---|---|
| 1. Functions from the log | Its question leaves `OPTIONS` out (read). After 77 minutes without the log the missing minutes were filled in half an hour (tried). |
| 2. Without the log, not known | 403, 500 and 429, from the start and after it had been well: SB-6 says why each time, and the number goes away (tried). |
| 3. Right time of an outage | Its test covers two hours, both ways, with errors and with silence. |
| 4. Read seldom, in time | Six starts in twelve hours: advisors once with a right clock and with one nine hours off, either way. An hour without internet at the start: the same (tried). |
| 5. Tidying waits | Without a date from the provider nothing is tidied (read, with its tests). |
| 6. A foreign row hides nothing | Two failed ones between two foreign rows: both told once, OP-1 "format changed". A restart and a good list tell nothing twice (tried). |

No key and no name gets into a log or an error (read).

## To do before release

1. **Something on the way can tell the time.** If a firewall or a web filter answers instead of the provider, the app knows it (`BlockedOnTheWay`), but still takes its date and calls it sure. If that clock is wrong, outages get a wrong time and old records may be put together too early, for good. It takes a filter that opens the encrypted line and a wrong clock, so it doesn't stop the piece. A date should only count if the provider wrote the answer (read; `hear` in `watch.rs`).
2. **"Look again" says that "Logs" is still missing without having asked.** Somebody adds the permission, presses the button and reads that it is missing. It goes away by itself within minutes. It was so for the other items of the log, but now Edge Functions depend on it alone (read; `PROBES` in `connect/check.rs`).

## Can wait

1. **No test notices if the date of a "no" is thrown away.** I took it out of `hear`, and all 136 tests of `collect` stayed green, because the status page puts the clock right there as well. Missing is a test in which only errors come.
2. The difference of the clocks is measured with the answer but used after all repeats. If the clock is set in between, it is wrong until the next answer (read).
3. With a refused key and after a restart nothing is ever tidied, and nothing says so. Little new is written then (read).
4. A call without a readable status counts as one that didn't fail. Whether the log has such rows is not known (read).

## No fault, but to know

Records written by the older code of this branch would mix counts with and without `OPTIONS`, and an average with a p95, in one series. `main` has never had that code and nothing is released, so nobody has such records. It stays that way only if no version with `supabase.function_stats` is given to anybody.

## Not checked

The real service, the age of the date of real status pages, and what a real filter answers.
