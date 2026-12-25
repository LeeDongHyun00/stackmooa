# request-limits: verdict 1

**FAIL** for commit `3fdee89f5d2a15933ce35bf92b55adb611d86e17`, which contains `main` at `d47e8706cbf485613dd012662a7246867c8665aa`.

One promise that matters most in this app does not hold: with the internet gone, the app can blame the provider for a minute (22). A second one holds only in part (20). The rest is in good shape: counting, tokens, sizes and restarts held against everything tried.

## Checks against `main`

The submitted commit in a checkout of its own.

| check | `main` | this commit |
|---|---|---|
| install, ci commands, typecheck, lint, audit, build, fmt, clippy, validate, generated files | pass | pass |
| window tests | 118 | 118 |
| engine tests | 136 | 255 |
| installer | builds | builds |
| selftest / scenes / random / release scripts | 38 / 154 / 13 / 6 | 38 / 154 / 13 / 6 |
| program, installer (KB) | 17025, 5695 | 17023, 5694 |

Timing and cargo-deny were read on GitHub, where all jobs passed for exactly this commit. The mutants are not needed: no file they look at changed.

No jury: nothing is visible. The start was not measured, and this verdict does not need it. The program did not grow, because nothing calls the new code yet, so the cost of these two parts shows only in the piece that connects them.

## Promises

24 breaks of 22 promises (all but 5 and 13), one at a time, chosen by the verifier. The tests noticed 23. Not noticed: letting a backfill use the whole cap where the cap is 2 or 3 (promise 4). No collector with a backfill has such a cap today, so this changes nothing in the app.

## Code review

Two reviewers, each alone: "networks and the limits of APIs" and "security and failures". The reviewers are AI, Claude Opus 5.6, and so is the verifier. Both found point 1 on their own, and named it first. Points 1, 2, 4 and 5 were made to happen by the verifier with tests of the submitted code; 3 and 6 are named by line.

## To fix, the largest first

1. **A lost connection is called the provider's fault, for up to a minute (promise 22).** `net/internet.rs`, `recently`: an answer of a status page counts as "the internet works" for 60 seconds, also when everything has failed since.
   - See it: let `status.supabase` be answered once, then let every server hang up. Move the clock 5 s and ask `supabase.projects`, `vercel.projects`, then `supabase.projects` three more times, all repeats on. All five end with `provider_error`, at 15, 25, 35, 45 and 55 s, after three tries each. The pages are not asked again.
   - Why it matters: the app says "Supabase has a failure" while the Wi-Fi is off. Three collectors read the pages every 5 minutes while the window is open, so a line that drops falls into such a minute one to three times out of five.
   - `asks_the_status_pages_once_a_minute_at_most` fixes this behaviour as wanted. No test goes from "a page answered" to "the line is gone".
   - An answer from before the failed try proves nothing about it. When there is no place left to ask again, nobody knows, and then the caller should be able to tell "nobody knows" from "the provider's fault". Today `None` and `Some(true)` look the same in `run.rs`.
2. **A repeat that cannot go in time is dropped only after the wait (promise 20: "at once, without waiting").** `net/run.rs`, `next_try`: only the delay is compared with the next run. The budget is asked after the sleep.
   - See it: `supabase.metrics` (cap 2 a minute), answers 503, next run in 60 s. Two tries, then 8 s of sleep for a third that cannot go. If the second answer names `Retry-After: 50`, the useless wait is 50 s.
   - The question whether the internet works comes after that wait. If the line is back by then, a lost line is reported as `provider_error`.
3. **A clear answer waits for somebody else's question.** `net/run.rs`, in `run`: `works` is asked for every failure, also for a 401. In `net/internet.rs` it first waits for the lock and for requests under way, and only then sees that an answer came. That can take many seconds. When the try itself brought an answer, there is nothing to find out.
4. **An older answer ends the hourly pace (promise 8).** `budget/limits.rs`, `answered`. See it: two log requests go out, the later one gets a 402, then the earlier one a 503. The pace goes from hourly back to normal. A 5xx or a 429 says nothing about the quota, and neither does a request sent before the 402.
5. **A 403 that is not from the provider's API becomes `missing_permission`.** See it: a 403 with an HTML page, as a firewall sends it, for Supabase and for Vercel. The person makes new tokens in vain. The code is already more careful when the body breaks off. This needs a decision, not necessarily a change.
6. **Headers can be printed (promise 23).** `Heard` in `budget/gate.rs` and `Broken` in `net/http.rs` print header values with `{:?}`. Nothing prints them today.

Worth doing while at it: `http1_only()` for the clients. An answer without a length is taken for a broken one, which is right for HTTP/1.1 and wrong for HTTP/2. HTTP/2 is off in today's build (looked up in the tree of features), but any other package could switch it on, and no test would notice.

## For later pieces

Not this piece's fault, and not counted here:

- Requests are counted when they may go, not when they leave. After a slow connection more than the cap can reach the provider within a minute. Rare, and a 429 is handled.
- Certificate faults and a wrong clock of the PC end as `network_down` when they hit the status pages too. The cause is known and goes only into the log. The window will need it.
- Both status pages can be blocked by the same filter, and then a real failure looks like "no internet".
- Lists of Vercel end at 20 entries and log answers at 1000 rows, the newest missing. Nothing here says so. Whoever reads the answers must notice it.
- Whoever stores the snapshots has to log a failure; the gate cannot learn of one.

## Not checked

- Anything at the real providers.
- A real sleep of the PC, a real clock change, a real loss of internet, a company proxy.
- macOS beyond GitHub's own run.
- The start of the app and its use of the processor, see above.
