# own-map: verdict 1

**FAIL** for `6ece40fc7d37151fd1d24ca7af4b696d5672446b`. One point stops it.

Judged by an AI (Claude Opus 5.6), with two new reviewers of the same model. Every answer was made up. No jury yet: it is called once this point is repaired. The two runs on GitHub, 52208735352 and 52208735354, were still going.

## What stops it

**After a connection is taken away, the app says that it reads again.** Tried, with the loop and the picture of this commit:

1. Supabase answers only with errors for 45 minutes. The problem "We haven't been able to read from Supabase" is open.
2. The person takes the connection away.
3. Within ten minutes the problem is closed as solved, and the timeline says **"We're reading from Supabase again"**. Nobody reads anything.

With the connection left in place the problem stays open, as it should. The reason is new in this piece: `closed` in `watch.rs` sets every item to "not checked yet", and the rule `a-6.no-data` doesn't count that as an obstacle, so it sees a recovery. The rule is in judge's files, `closed` in connect's.

Looked at again: this course of events, with a test that reads the timeline and not only the items. The same for a key that was refused before (`a-6.reconnect`); there I saw no false recovery.

## What holds

- **Nothing unread was called fine** in 27 other courses (tried): 45 minutes of errors, ten hours of sleep, a day closed, no internet, a refused key, and each of 13 Supabase collectors without its permission.
- With a paid plan and no permission for backups, the item says so (tried).
- A demo that starts or stops while a picture is made, and a service removed meanwhile: right (read by both reviewers).
- No key, name or path gets into a log (read by both).
- The page for an old picture names what was wrong, at 1280×800 and 960×640, Korean and English, light and dark, without scrolling. No error of the page in the console (seen; the one message was a missing file that the preview asked for).
- The strip below the pages of connecting is gone (measured). The steps for the Supabase token still scroll by 19 pixels in English at 1280×800.

## To do before release

Take the first three along with the repair; they are the same place.

1. After a connection is taken away the map says **"Collecting data from Supabase"**, for good (tried).
2. The picture isn't made anew when a connection is taken away, because only an answer calls `changed`. The old one, also a calm one, can stand for up to 50 seconds (read).
3. If the app ends before the loop's next turn, or the records can't be written at that moment, nothing notes that the connection is gone. After a restart it said "What we could check is fine" for more than five minutes, and the advisors stayed "read" for more than an hour (tried). Named by the builder as a second's coincidence; the time after it is much longer.
4. **With Vercel alone the map says "Collecting data from Vercel" for good** (tried, 40 minutes): the live log and the look from outside don't exist yet.
5. With a refused key or without any connection, a start shows for about a minute: "The connection is saved, and the app keeps asking". Both can be untrue (read).
6. **`hear` runs before the answer is understood**, though its comment says otherwise. A foreign answer with status 200 that is no web page, such as `{"error":"blocked"}`, makes the time "sure", and tidying can begin by a wrong clock (read by both). Promise 6 holds only for errors and pages.
7. A missing permission can hide behind another reason: only the first collector in `readBy` speaks. Without an organization, OP-4 says "not checked yet" and never that the permission for backups is missing (read by both; before, the permission won).

## Can wait

1. After a minute without any time from outside, the rules judge and store by the clock of the PC. If it is ahead, a problem may open or close late (read).
2. "What can be seen now" goes by the clock of the PC, the map by the provider's (read).
3. A judgement that panics leaves no line in the log (read).
4. A data file that can't be opened is checked again every five seconds, for ever (read).
5. Eight old problems at 960×640: nobody has looked whether they fit.
6. Pressing in the own map does nothing useful yet. Named; it has to work, or be gone, before anybody gets the app.

## Not checked

The built app, a real key, how people understand the new pages, a screen reader. `feat/home-rust` and `feat/judge-rust`, on which this piece stands, are not submitted: whatever is said about them here is no verdict on them, and `own-map` can't be merged before they pass.
