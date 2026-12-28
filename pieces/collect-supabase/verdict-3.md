# collect-supabase: verdict 3

**PASS** for `70c24c96f8a59cb0b44c5485ad8966463ee9d2ba`.

Judged by an AI (Claude Opus 5.6), with one new reviewer of the same model for the changed lines, because the repair is large. Looked at: the four points of verdict 2, the two missing tests, and the three repairs of `2046f9a`. Every answer was made up. I tried on `0f4bbfc`, which holds this commit.

Before it goes into `main`: the line named in verdict 3 of `collect-read`. The same holds here: if only that is added, a green run is enough.

## The four points

| Point | Now (tried) |
|---|---|
| 1. "Does not apply" outlived its answer | 26 hours after a refusal SB-6 and OP-4 say that the permission is missing, with the same key and with a new one. |
| 2. Clock behind | 0, 10 and 120 minutes behind give the same: 300 errors of 300 in the last hour. |
| 3. Clock ahead, then right | `db.read_only` is known at once. |
| 4. Plain counts after a time-out | 40 stay 40, and the plain counts are not asked again. |

- **The two missing tests** notice what they should. I broke both on purpose: the memory that moves on although nothing was stored, and the old key's answers that go on counting.
- **The three repairs** (a list that broke off, a refused key told to the window, a finding that keeps its key) were read. They are right and have tests.
- **With the map** (`judge-map`, in a merge with `main`): what the loop reads gives the right places and roads, also with a clock two hours off, and tells no place as new.
- GitHub: runs 52199792583 and 52199792531 for this commit, all jobs green.

## To do before release

Both need a clock that is wrong by hours, so they don't stop the piece.

1. **An outage can stay hidden for hours.** The clock is two hours ahead, the app starts while Supabase's API answers only with errors, and the status page shows an outage. After a minute the wrong clock is used: the outage is written down for two hours later, nobody sees it until then, and SB-7 says "read" (tried). Incidents that name the region bring their own time and are not touched. The errors carry a date too; it could be used. In the same minute `tidy` is let loose, and folding old minutes can't be taken back (read).
2. **What is read seldom comes late.** With a clock nine hours behind, the advisors were not asked once in six starts within twelve hours; with the right clock twice (tried). `Job::open` compares a corrected time with an uncorrected one.

## Can wait

1. A look at the health that failed for good is counted wrongly as the app's own: time-out, time-out, 429 counts none (read).
2. After a pause that was stored with a wrong clock, a part of the past can stay unread (`spans.rs`; read).
3. A new key that may read the usage but not the logs gets no plain counts, because the old key's log had answered. SB-4 names the permission (read).
4. The rest of "can wait" of verdict 2.

## Not checked

A run of a day, sleep on a real PC, the clock of a real PC. `Watch::time` can't be reached from outside the loop yet: whoever judges by the records needs it (`home-rust`).
