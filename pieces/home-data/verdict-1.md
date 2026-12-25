# home-data: verdict 1

**FAIL** for commit `183ea0a031f1e48c1753a9573d8ca62ac3dc801f`, which contains `feat/map-rules` at `2cd2393` and `main` at `d8541c4`.

The sentences are good in both languages, and one problem now has one number. Five things say something untrue, or stop saying something true, in situations the demos do not hold.

## GitHub

The app, scenes, random tests, wording, generated files and dependencies passed for exactly this commit. The timing tests and the mistakes made on purpose were still running when this was written. No test was seen to be gone or skipped.

## Code review

One reviewer, alone: "monitoring rules and their data". The reviewer is AI, Claude Opus 5.6, and so is the verifier. The verifier ran every example of points 1 to 5 with the tools of `scenes.ts` (the usual steady service, minute by minute). Point 3 was found by both.

## What stopped the piece, the largest first

1. **A refusal on the way silences the alarm and reports a recovery that did not happen (promises 25, 28).** `blocked_on_the_way` stands in none of the lists of `a-6.reconnect`, `a-6.no-data` and `a-6.permission-lost` in `rules/system.json`.
   - Every read refused with `format_changed`: `a-6.no-data` opens. The same with `blocked_on_the_way`: it never opens.
   - Every read `token_invalid` for 40 minutes, then `blocked_on_the_way`: the problem closes and says "Supabase에 다시 연결됐어요", though nothing is read.
   - Why: with a proxy or firewall in between, the user is told that reading works again. No test ties the list of reasons to these rules.
2. **After a repair by a new deploy nobody hears that it is over (promise 25).** A deploy at minute 0 breaks a third of the requests, a deploy at minute 20 repairs it.
   - `map-rules`: one problem, and at minute 30 the message that it is over.
   - Here: at minute 20 `pc-7.deploy-regression` becomes unconfirmed and `a-10.errors-up` opens beside it. At minute 30 the headline says that it is still being checked. At minute 31 it is calm, and **no message that it is over is ever sent**.
   - Why: line 24 makes the values after the new deploy unknown for its first minute, and `unconfirmedSince` then stays until the problem closes. The user who got the alarm on the phone is left with it. The submission names one changed minute and not this.
3. **"What we could check is fine" is said while a problem is open (promise 12, must-keep point 4).** `home.ts`, `quietHeadline`: as soon as something is unread, `partlyFine` wins over `visible`, and it looks at the states of places only, not at open problems.
   - Supabase reports an incident, and the health check has not been read for 40 minutes: "확인한 곳은 괜찮아요", with `sb-7.provider-incident` open. With everything read, the headline names the incident.
   - The same after "I've seen it". Any problem that belongs to the whole project does this.
4. **A problem that comes back names the wrong deploy (promise 7).** `engine.ts`, `titleOf`: deploy at 15:00, errors, over at 15:35; deploy at 16:00, errors again. The title says "오후 3:00 배포 뒤부터 에러가 늘었어요".
   - Why: before, it said "just now", which was vague. Now it is exact and wrong, and the user takes back the wrong deploy. A problem that opens again needs the time of the deploy that belongs to it.
5. **The hour beside the headline can say untrue numbers (promises 9 and 11).** `glance.ts`, `hourOf` and `isUsual`.
   - After the look back in time (cells of 5 minutes) and then minutes of one: "10 requests, 40 failed", with 50 minutes marked as unread that were read.
   - Requests read for the whole hour, failures for one minute of it: "0 failed" for the hour. Requests also come from `supabase.usage_recent`, failures only from the log, so one can be missing alone.
   - Usual level 0, then 5,040 requests in the hour: "about as usual".

**What will be looked at next time:** these five, their tests, and that no other problem opens, closes or is announced differently from `map-rules`.

## Can wait

Made to happen:

- The app may not read the database errors: the database is `ok` and the headline calm. `map-rules` was calm there too, but now the place also counts as one of those that are fine.
- The health check fails every second time: storage stays `ok`. That one failure is no outage is right; "fine" while the last answer was bad is generous.
- Two failed deploys within an hour: the title keeps the time of the first.

Named by line, not made to happen:

- While duplicate saves are the problem, the opened database may give their number as the number of all database errors, because the evidence does not keep which errors it counted (`card.ts`, `toldBy`).
- A problem that is over but not yet closed shows the number of its last bad minute as the current one.
- `a-10.failing-now` now begins with a share, so the history may keep "1 of 1" as its worst minute and not "300 of 600".
- "Unreadable since" begins anew when the PC wakes.
- A place that was first used today says so and may leave out its few failures (`home.ts`, `requestSummary`).
- With two minutes of slack, a real request may be taken for one of the app's own checks.
- `0001_init.sql` was changed in place. Fine as long as no build with a database has been released.

## Not checked

- **No jury has seen what is visible here.** That comes with `home`.
- Real delays of the logs, which decide how long point 2 lasts.
- macOS, and the start of the app: measured once, for `home`.
