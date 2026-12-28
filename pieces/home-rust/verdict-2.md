# home-rust: verdict 2

**PASS** for commit `3c583c488a4d7aff1e914c84cfcb7fca38d1abe9`.

Judged by AI (Claude Opus 5.6): the verifier read the repair (`2c30891`) and ran the same tries again that had shown the faults. Only the three points that stopped submission 1 were looked at.

GitHub: complete run [52273604410](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52273604410) and breaks on purpose [52273604417](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52273604417), both green for this commit.

## What had stopped it

**1. A connected project that nobody read.** Vercel is read and well, Supabase is connected:

| What came from Supabase | Before | Now |
|---|---|---|
| nothing, or "not checked yet" | Things look fine | can't tell yet, still starting at Supabase |
| the key is refused | Things look fine | a problem: connect again |
| the provider answers with an error | Things look fine | 6 of 8 places can't be read, with the reason |

**2. Rules that are switched off.** Each belongs to a line of what the app doesn't see, in both languages and in the README. A test compares both lists in both directions. The line about database errors no longer promises timeouts, deadlocks and a full disk.

**3. The clock set back during an outage,** by 5 and by 20 minutes. Every judgement goes on without an error, nothing is called filled in, and when the clock gets there the outage is told once, with its right beginning and end.

## To do before release

Unchanged from verdict 1, and named in the submission:

- A failure hidden while something can't be read: `home-facts`.
- A held problem whose row can't be understood vanishes.
- If `judge` runs before `alive` after sleep, the night counts as an outage and opens "no data". Tried again: it still does.
- After starting over, the answer to "no data" is dropped, and problems that go on look new. The window that will ask has to say so first.

## Not checked

Nothing with a real service, and the speed was not measured again. The merge of `main` was not read: only design pages conflicted.
