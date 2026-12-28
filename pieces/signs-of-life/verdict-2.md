# signs-of-life: verdict 2

**PASS** for commit `655f022624e43069d2c70e018cb60e1ee60dbd9c`.

Judged by AI (Claude Opus 5.6): the verifier read the whole repair and ran the tries of the first verdict again. "Seen" means made to happen, with made-up answers. The tries ran on `5976d98`. There one test was red on GitHub, and the test was wrong: it took the braces of a pattern in the question for a placeholder. `655f022` changes only that test, and it still finds every kind of placeholder that the files use. What is broken on purpose is green for this commit.

**GitHub, run 52254869012:** seven jobs are green. The clock ended the job of the app after an hour, and no test in it had failed. It did not get to the end of `rules::model::the_scenes_are_judged_like_in_the_model`, to the one example in the documentation of the code, and to building the installer. These have to be green before the merge.

## The three points that stopped it

1. **Another project: repaired.** Seen: the old connection removed, a new project connected. The new one's table and acts come, and no key is blamed.
2. **Counting twice after a pause: repaired.** Seen: none of 42 sleeps was wrong (32 before). With sleeps, restarts and failures in any order, 712 looks held against what really happened, none wrong (30 of 39 runs before).
3. **The last time: repaired.** Seen: after days that were never read, `isLastKnown` is false.

With the three old faults put back, exactly the three new tests fail.

Also repaired, and seen again: a save shortly before midnight is no longer "written elsewhere" after it, and "only changes" says whether functions were called.

## To do before a screen shows it

- Where `isLastKnown` is false, no sentence may call it "the last one".
- `removed` counts requests, not rows. The words on the screen have to fit that.

## Can wait

- `isByServer` can be false for a day if one answer reaches over midnight. A clock set back by more than an hour can count up to four minutes twice. A table that a person chose stays chosen after a change of project. All three were named by the builder.
- From verdict 1, unchanged: the time of "written elsewhere" is the end of the stretch; `people` comes from answers about ten minutes long; a memory of 1 MB with 199 functions; only the app's own timeout halves a slow part; an unreadable time zone silently becomes UTC; tables with a date in the name can't be chosen; writing through GraphQL isn't seen.

## Not checked

The question on a real ClickHouse or with real lines. How late the counter tells a row. No screen exists yet, so points 20 to 23 were not looked at.
