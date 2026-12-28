# signs-of-life: verdict 1

**FAIL** for commit `454224720e1e59dcb5f85c93ff071f3e0671612b`.

Judged by AI (Claude Opus 5.6): two reviewers, alone, and the verifier's own tries with made-up answers. "Seen" means the verifier made it happen; "read" means found in the code with line and input. The tries ran on `156b7d7`; since then only texts changed. GitHub was still running for the new commit and decides nothing here.

## What stopped it

1. **After a change of project the app stays with the old one and blames the key.** Seen: connection removed, another Supabase project connected with a good key. The new project is asked every five minutes, but `life_today` goes on giving the table and the acts of the old one, and says "unknown, the token is invalid". Nothing ever repairs it. `collect/life.rs`, `today`: the first Supabase project of the service is taken, also one without a connection. `connect/coverage.rs` leaves those out.
2. **After a pause of about an hour or more, acts count twice.** Promise 2. Seen: one save eight minutes before a sleep of three hours is two saves afterwards, with `isWhole` true. With a save in every minute, 32 of 42 sleeps ended with one too many; with sleeps, restarts and failures in any order, 30 of 39 runs did, by one to three.
   - Why: the first answer after the pause folds the old minutes into fives. Then the gap is read in minutes from five minutes before the last one read, which mostly doesn't lie on a five. The folded cell begins before that, so it stays, and its last minutes are added again.
   - The pause need not be a sleep: a log that fails for an hour does it too.
   - The test of the sleep has no act in the minutes that are read again.
   - Also look at a part in minutes that is cut because `past_at_most` is still small from before: it can begin or end off a five too, and then lose a count (read).
3. **`lastAt` gives a time as the last one although days after it were never read.** Must-keep point 9. Seen: a save, then the PC is off for 63 hours with another save in between. Afterwards the day is whole, none was seen today, and the last one is the first save. The contract calls it "the last one of the last thirty days". Say since when the log is known without a gap, or that a later one may be missing.

## To do before a screen shows it

- **A save shortly before midnight becomes "written elsewhere" after it.** Seen: saved ten seconds before midnight, the counter tells it a minute after. Only sign-ins, accounts and uploads explain a rise, not saves, changes or calls. It stays so until somebody saves, changes or calls something.
- **`only_changes` hides that functions were called.** Seen: one changed row and one call of `place_order`. The comment in `contracts/ipc.rs` says "nothing new was saved", and nobody can know that. The comments on the cases are missing in `ipc.ts`.
- **`isByServer` stays false once a person has saved,** also when only a server wrote for weeks after (read, `by_people_ms.is_none()`).
- **`removed` counts requests.** A `DELETE` that hit nothing can't be told (measured, 11.3). The contract has to say so.
- **After an update "written elsewhere" is never said** while the app is used every day (read): an old reach of the sign-in log has no `from_ms`, and nothing sets it. Silent, not wrong. Not a word of an old file is tested.
- A memory that can't be read counts as a quiet day, for the reach beside it stays (read, `unwrap_or_default`). The next field added to `Act` sets it off.

## Can wait

- The time of "written elsewhere" is the end of the stretch: after a sleep it can be hours late (read).
- After the first day `people` comes from answers about ten minutes long, so the table used last mostly wins, not the one of most people. Cells reach back 30 hours, "nearly always" is counted for 24 (read).
- Over 500 names are dropped without `someMissing` (read).
- 199 functions called all day make a memory of 1 MB, written every five minutes (seen). `called` needs only its last time.
- Only the app's own timeout halves a slow part of the past; an error of the provider asks for the same six hours again (read).
- If the PC's offset can't be read, midnight is silently that of UTC (read).
- Tables with a date in the name, such as `orders_2026_12_28`, can't be chosen (read). Writing through GraphQL isn't seen (read).

## What holds

- No name, id or address found on a way into the app's log or an error (read by both). The lock in the reader is stricter than the one in the question.
- Calls never reach the window; a code by SMS is no new account.
- A gap, a failed log, 200 rows, the first minutes of a day and a changed key all lead to "not known".
- Neither the other log questions nor this one can keep the other waiting for ever (read).
- A sign-in whose line came six minutes late did not lead to "written elsewhere" (seen).
- The new words for refused sign-ins no longer blame only somebody who guesses.

## Not checked

The question on a real ClickHouse or with real lines of a sign-in by password, an account, an upload or a save. How late the counter tells a row. No screen exists yet, so points 20 to 23 were not looked at.

Next time only the three points at the top and their tests are looked at, and that GitHub is green.
