# records-condensing: verdict 1

**FAIL** for commit `5f96c5482041470b66b3c95e91c24db9c620d6a6`.

**It holds for submission 2 as well** (`e9eb9ae6bfa8c2496b4731fbba0bb08ef5919ff9`), which crossed this paper on the way: `tidy.rs`, `objects.rs` and `take_in.rs` are the same there. That submission gets no verdict of its own and does not count as a second failure.

GitHub was still running when this was written: every job that had finished was green. One reviewer (AI, Claude Opus 5.6) read the code against the promises, without the submission. The verifier (the same model) made each point below happen with the submitted code, in a build of its own with made-up values.

## What stopped it

1. **A wrong clock deletes the whole history within minutes** (promise 11, "so that a wrong clock costs no records"). `tidy.rs`, `tidy_all`: after a jump `can_delete` only waits for another UTC day, and that can begin a moment later. 80 days of hours, 1,920 cells. The clock is 200 days ahead and shows 23:50 UTC. The first tidying deletes nothing; the one 20 minutes later leaves 0 cells. In Korea that midnight is at 9 in the morning. The test always comes back a whole day later.
2. **A list that was read completely once counts as complete for ever** (promises 16 and 18). `objects.rs`, `objects`: `complete_ms IS NOT NULL` does not ask how old that is. Read completely and empty on day 0, then for 30 days only in part and without a name: the answer is "complete, empty, read just now". For security warnings this says that there are none, though nobody has seen the whole list for a month.
   - `readObjects` in `scripts/stage1/lib/world.ts` does the same, so the comparison cannot find it. That file belongs to the window's builder. The repair here does not have to wait: name it as a difference until the model follows.
3. **A list from the future hides every right one** (promise 17). `take_in.rs`, `check` refuses this for facts, not for lists. An empty complete list ten days ahead is taken in. After it every day a right list comes with a warning in it. On day 5 the answer is "not known"; on day 10 it is "complete, empty, read just now". Every warning was stored as already gone.

**The three points of `records` verdict 1 are in this branch too.** They are not judged again here; the next submission has to contain their repair.

## Can wait

Made to happen:

- **Who opens the app only every third day never gets anything deleted** (promise 9): 100 visits in 300 days, still 1,920 cells. Every visit counts as a break and sets the day anew. Log lines then stay longer than 7 days as well. It is the same line as point 1 and best repaired with it.

Found in the code, not tried:

- A list with a name that is not registered is taken in and never found again. Metrics and facts are refused for that.
- `last` gives the mean or the sum of a longer cell once the newest value is condensed. The rules of today look back 48 hours at most, so they do not meet it.
- A sum over a span that does not end on the borders of the longer cells leaves out both edges and still counts as known: up to about 8 % too little a week ago.
- `known_part` gives a bare 0 for time nobody read. Its caller has to look at the time that was read.
- Late minutes that win over a condensed hour erase it without a word in the log; "the app log says how many" holds in one direction only.
- A half hour is not made anew if the late hour comes in two batches. The table of usual values can be a day behind.
- After a clock that was ahead, values sent again can replace a whole hour.
- One series with an unreadable note stops the tidying of all later ones each time.
- No test lets tidying and taking in run at the same time and then compares the values (promise 14); the one named does it in turn.
- The first migration file was changed in place. A database made by a build before this piece then lacks columns. That has to be settled before the first public build.

## Not checked

- A full or damaged disk and a power cut in reality; macOS.
- The speed was not measured again.
