# collect-supabase: verdict 2

**FAIL** for commit `2046f9ac7fbe3978b7c70a58df07ded515f4dc2a`, which the submission names now. The tries ran on `32cb0b0`, which it named first; the lines of the points below are the same in both.

(Submission 1 was replaced before a verdict and is no failed try.)

Judged by AI (Claude Opus 5.6): two reviewers, each alone, and the verifier's own tries with made-up answers. "Seen" means the verifier made it happen.

## What stopped it

1. **"Does not apply" outlives what it rests on.** Seen. `absent()` in `watch.rs` reads the remembered answer and never asks how the last look went or whose key it was. `coverage.rs` returns "does not apply" before it looks at any trouble.
   - A project had no Edge Functions and the plan "free". From then on `supabase.functions` and `supabase.organization` answer 403, with the same key or a swapped one. 26 hours later SB-6 still says "no Edge Functions" and OP-4 "plan free".
   - A function deployed meanwhile, or backups after an upgrade, are watched by nobody, and the app says there is nothing to watch. Promises 2, 4 and 5.
2. **A PC clock that is behind.** Seen. The difference is measured and thrown away if it is negative (`watch.rs:145`).
   - Two hours behind, every call of an Edge Function fails: SB-6 says "read", errors in the last 60 minutes 0, and the function log is never asked. With the right clock: 300 errors, log asked 15 times.
   - Ten minutes behind: 220 of the 300, because true minutes are written over with zero as they age.
   - The logs end two hours before now, and SB-4 says "read". Promise 1.
3. **A PC clock that was ahead and is corrected.** Seen. The measured difference is used for minutes of logs only. Facts, lists and `take_in` get the raw time of the PC, although `take_in` asks for the corrected one.
   - Five minutes at two hours ahead, then corrected. The provider now says "the database is read-only". For the next 90 minutes the fact is unknown while DB-6 says "read"; it came only after two hours. A clock a day ahead would mean a day.
   - Read in the code, not tried: a new finding of the advisors is entered as already gone for the same time (`store/objects.rs`, `gone_since`).
4. **One timeout of the log replaces exact counts with the plain ones.** Seen. After a single failed `supabase.logs.edge`, `supabase.usage_recent` writes the whole last hour over what the log had stored, and the log reads only its last five minutes again.
   - The log counted 40 requests in 40 minutes. After one timeout the records say 99, for good (the made-up plain counts said 3 a minute).
   - The errors stay those of the log, so the share of errors is wrong. How far the two really differ is not known. The collector file promises that the log wins.

## What holds

- Seen: ten hours of sleep, also with questions on their way, leave no hole. Neither does a store that refuses to write for 20 minutes: nothing counts as read, and everything is there afterwards.
- Seen: an hour of 429 or 500 gives no zeros, and the items say why.
- An answer to an old key is not taken, and a waiting question ends with its key. No key, function id or visitor text was found in records or log lines, by reading.
- Broken on purpose, five times: old key's answer taken, clock ahead ignored, gap forgotten were noticed by the tests. **Two were not:** the memory moves on although storing failed (promise 6), and what the old key read still counts after a swap (promise 4). The code is right in both; a test for each belongs into the next submission.

## Can wait

- When the store refuses, each collector asks again every 30 seconds without slowing down: 1,320 questions in an hour instead of 288, the health of the project 120 times instead of 12. `not_stored` always passes one failure. First on this list.
- `Gate::pace` is called only by tests. From the start, an hour of 500 gives about 7 looks at what is read once a day. The past is asked every ten minutes also after a 402.
- A no heard elsewhere, and the app ends within the second before the loop sees it: after the restart nobody writes it down. Seen: SB-3 still said "read" an hour later (up to 18 hours by the code). The same if storing the refusal fails.
- After a swap the old "read" stays until the first answer to the new key.
- Every 404 is told as a missing permission, also for a project that was deleted.
- A vault that doesn't open is told as "not checked yet", without a line in the log here.
- `supabase.logs.functions` that failed is not asked again after a restart until a function fails again.
- A project without an organization, or without a region, stays "not checked yet" for ever.
- A panic while an answer is taken in would end the loop; the comment in `mod.rs` says otherwise. No input that does it was found.
- `Reply` prints whole answers in `Debug`; nothing prints it today. A warning every second if the projects can't be read. macOS: the timetable stands still during sleep.

## GitHub

The run of the first commit was cancelled by the later push. The one of the new commit (52127481713) had not ended when this was written, and nothing here rests on it. The next submission needs a complete run for the commit it names.

## Not checked

A real Supabase, a day of running, macOS, how the rules and the window show these states.

Next time only the four points, their tests and the two missing tests are looked at. The three repairs that came with `2046f9a` were not reviewed yet; they are read as a difference then.
