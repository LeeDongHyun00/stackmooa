# own-map: verdict 3

**PASS** for `e85c522ce790515bbe1707a157b663dba82a53a9`. Both points that stopped it are repaired, and the merge with `signs-of-life` lost nothing.

Judged by an AI (Claude Opus 5.6), with one new reviewer of the same model for the changed lines. Every answer was made up. Both runs on GitHub are green: 52290175420 (checks) and 52290175452 ("일부러 틀리게").

## The two points of verdict 2

**1. A new token no longer closes a warning by itself.** Tried with the loop and the picture of this commit, for Supabase and Vercel: the new token brings nothing, still lacks the permission, is refused, or meets a provider that is down; the app is also closed in the middle of the swap and opened 26 hours later. Every item says the same as before the swap, and nothing is called readable again until it was read. "Not checked yet", a timeout and an outage don't close the warning either.

**2. All sentences on the three pages without a map have 16 pixels.** Measured at both window sizes in both languages. A test on GitHub measures it from now on. "Settings" is the button of the home screen and stays. No error of the pages in the console.

## What holds

- Four breaks on purpose, each noticed by at least one test: what an earlier key read is forgotten; a swap is told before all of it was tried; looking at permissions forgets that something was lost; the last writer of all counts as a person.
- The merge with `signs-of-life`: I compared the resolved places with both sides. Nothing is gone, nothing is there twice (read).

## To do before release

1. **A permission that is taken away and given back can stay "missing" for hours.** Tried: if the app hadn't noticed the loss yet when the permission came back, the item stays so until its next regular read. After five hours it still did; for backups it can be a day. `try_what_is_missing` looks only at the reason of the job itself. No button calls "Look again" yet, so it has to be right when one does.
2. **Decide: a smaller token on purpose.** Whoever gives a new token fewer permissions deliberately keeps the warning "permission lost" for good (read). The same after a change to the free plan together with a new token; a test wants it that way.
3. The notice that something stored was left out gets lost if a demo is opened while the app judges, and it is kept only in memory (read).
4. What verdict 2 lists under this heading and is not repaired.

## Can wait

1. With two projects, trying again at once is lost for one of them if the look at the permissions ends early (read).
2. A record that already says "by a person" wrongly keeps saying so for about a day (read).
3. The comment at `watch.rs:108` is no longer true.
4. `vercel.deployment_detail` accepts an answer about another deployment (read).

## Not checked

The built app, a real key, a screen reader. The changed question about who wrote last, on a real log. How people understand the pages: this piece has no jury any more, the pages are seen again with `new-home`.
