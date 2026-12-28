# own-map: verdict 2

**FAIL** for `1b522ecd8aa0e6c53578256a8cf2bc2f1707b6c3`. What stopped it the first time is repaired. Two new points stop it, one large and one small.

Judged by an AI (Claude Opus 5.6), with one new reviewer of the same model for the changed lines. Every answer was made up. The jury waits for the repair, for its pictures would change. The two runs on GitHub, 52217162424 and 52217162330, were still going.

## What stops it

**1. A new token that still lacks the permission counts as "We can read Supabase again".** Tried, with the loop and the picture of this commit:

1. The logs were read. Then the token loses the permission for them, and the warning "We can no longer read some values from Supabase" opens. That is new in this submission, and right.
2. The person makes a new token, as the warning suggests, and forgets the same permission.
3. Within a minute the warning is closed as solved, and the timeline says **"We can read Supabase again"**. Half an hour later still, and the logs are not read.

The headline stays honest ("There are places we couldn't check"), the timeline doesn't. With the permission really given back the sentence is right (tried).

The reason: for the new token the item is "needs setup" and no longer "lost", and the rule `a-6.permission-lost` counts only what is lost. `note` in `connect/coverage.rs` does the same. If it runs again for the same token, as "Look again" would have it, the warning closes and opens again a minute later (tried by calling `note` directly; no button calls it yet). The state "not checked yet" is not in the rule's `blocked` either, so it would close the warning in the same false way (read).

**2. Point 22: the three new pages of the own map have text below 1rem.** Measured at both window sizes: 15 pixels for every sentence on the page that waits, the page that can't show the map, and the page for an old picture, there also in the list of what was wrong. Their button "Settings" is the one of the home screen and stays as it is.

Looked at again: these two, with a test that reads the timeline after a swapped token.

## The four points for screens

| Point | Pages of connecting (19 states, both sizes) | New pages of the own map |
|---|---|---|
| 20, one place for what is pressed | yes | yes, nothing but "Settings" |
| 21, one question, how far one is | yes. Enter goes on where there is a field; elsewhere it does nothing | no questions |
| 22, sizes | yes, all measured | **no** |
| 23, one accent colour | yes | yes |

## What holds

- **Taking the connection away is no recovery any more**, after 45 minutes of each of seven kinds of trouble (tried). Every item says "Not connected".
- Quitting right after the removal, or a key refused before it: noted at the next start, also for the public status pages (tried).
- The 156 tests of the collectors pass here.
- The steps for both tokens need no scrolling at 1280×800, in both languages (measured). No error of the pages in the console.
- Nothing about keys in the new log lines (read).

## To do before release

1. **A foreign answer with status 200 can still make the time sure**, in some collectors (read). `functions` in `read/vercel.rs` takes `{}`, and `project` in `read/house.rs` takes `{"status":"blocked"}` and notes it as the state of the project. Your example `{"error":"blocked"}` is refused.
2. After a permission is given back, "Look again" changes nothing for an item that was lost, because `note` only knows "needs setup" (read).
3. The headline "We couldn't read Vercel" with Vercel alone. Named by the builder, and in judge's files.
4. Point 7 of verdict 1, a permission hidden behind another reason. Named, waits for judge.

## Can wait

1. The strip says "still to come" for a token that is saved, if the list of connections can't be read after a start (read). It says "done" when a project is chosen for a token that has run out (read).
2. A Vercel token that is swapped for one with an unknown end keeps its warning for up to a day (read).
3. If the records can't be read at the very start, that counts as "nobody to ask", and the first picture goes by the clock of the PC (read).
4. A screen reader doesn't hear the thirds of the strip (read).
5. What stood under "Can wait" in verdict 1.

## Not checked

The built app, a real key, a screen reader, how people understand the pages. A question about the last minutes that waits while the PC sleeps for more than a day: the reviewer suspects that its empty answer counts as silence; nobody has tried it. `feat/home-rust` and `feat/judge-rust` are still not submitted, and `own-map` can't be merged before they pass.
