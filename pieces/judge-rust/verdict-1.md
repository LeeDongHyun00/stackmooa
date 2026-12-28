# judge-rust: verdict 1

**PASS** for commit `cc42efab8ecea1f64af5fdd3528d30dd0fa819a3`.

Judged by AI (Claude Opus 5.6): two reviewers, alone, and the verifier's own tries with made-up records. "Seen" means the verifier made it happen; "read" means found in the code with line and input. GitHub was green for this commit, the breaks on purpose too.

Nothing calls the machine yet. Whatever is listed as "before release" has to be done before a person sees what it says.

## What holds

- **It is the model.** Both read function by function: a reviewer, and the verifier the greater part. The changes to the model have reasons of their own (an order that is the same on every PC, times compared as times); two were made to fit the store and do no harm (the order of the objects in a question, disk values once a day).
- Seen: the comparison at the edges with other seeds and with something the builder's version lacks, readings that fail for twelve reasons, come back, run out or were never set up. 2 × 188 cases, one difference, in the last digit of a number (point 1 below).
- Seen: a problem that was open before and one that opened while the disk was full are both back on the disk with beginning and answer, and still there after a restart. Also with 1,500 old problems and little room.
- Seen: broken on purpose, "what can't be read closes a problem" and "a judgement is written piece by piece" were both noticed.
- Read: no order of locks that blocks itself, no cache that mixes up two questions, no name or value of a service in an error.

## To do before release, best in `home-rust`

1. **The comparison can turn red without a fault.** Seen with seed 700054 and unread readings added: a failure rate exactly twice the one at the time of the answer. The app has 0.05078855920876771, twice the answer is 0.050788559208767715, so the app keeps "I have seen it" and the model drops it. No person will notice, but the seeds change every day. "Twice as bad" needs a small tolerance in both.
2. **Three breaks that no test noticed.** Seen, all three at once, 149 tests green (without the long comparisons, which play none of the three): problems, "on purpose" and "switched off" don't come back after a full disk; switched-off rules are never read from the store; `in-1.site-down` is misspelt in `IN_USE`, so nobody judges whether the site is down. Read: `fold` and the reading of "on purpose" have no test either.
3. **A state whose problem is missing is read as "no problem"**, without a word (`read_states`, LEFT JOIN). It should be an error.
4. **One row that can't be understood stops all judging of a service, every minute from then on.** Seen with a stored problem that lacks one field: "a stored value can't be converted". A later version that changes the shape of a problem is enough. Leave out that row and say so, or at least never show an old "fine" when `judge` fails.
5. **A clock that is set back.** Seen: a project recovered, then the clock went back a day; the problem stayed open for a day and two minutes. Read: a level that waits its two minutes is late by as much. `resumed` knows only a jump ahead. The model does the same.
6. **After starting over with a new file the "seen" answers that were carried along are deleted by the first judgement**, before anything was read. Seen. `StartedOver` says they were kept.
7. **Not checked counts as clear** (read, the model does the same):
   - The three `a-6` rules, as decided in the log. For the table: `connect/coverage.rs` writes a missing permission as `needs_setup`, and `unread` in `values.rs` counts only rows that are "on".
   - No row at all blocks nothing. `op-1.deploy-failed` is clear for a project of which nothing was read, and with two projects of a provider the row of the other one counts. The home picture must not make "fine" of that.
   - `in-1.site-down` closes with "loading again" after one good answer and two minutes of silence. Quiet time should count only as far as it was read.
   - A site that answers with the wrong page after a failure is told as "loading again", and `in-1.wrong-content` isn't in use.

## Can wait

- What was judged or answered while the disk was full is lost if the app is closed before there is room (read). It can't be written then, but `judge` doesn't say that it only waits. Promise 3 should name this.
- Answers and switches must go through `judge`. Written straight to the disk while it is full, they are deleted when there is room.
- When there is room again, the whole history of problems is written anew, and rows that don't fit are dropped whatever the reason. Nothing ever tidies that history.
- A group with an empty name has another key in the model. No rule in use has groups. A grouped list that was not read leaves no state at all: before the lists come into use.
- `has_succeeded` takes failures that were not read for successes.
- The 14 breaks the submission names, in `home-rust` as promised.

## Not checked

- The time of a judgement: the numbers are the builder's. No ordinary run measures it, and the measurement has no events, lists or old problems.
- A disk that is really full; the tests limit the size of the file.
