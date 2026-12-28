# judge-map: verdict 1

**PASS** for `bfe72899e5cebb08d8d8bd9d13ddb1cf27ca38cd`. Two points have to be repaired before a screen shows this map (`home-rust`).

Judged by an AI (Claude Opus 5.6), with two reviewers of the same model who worked alone, and own tries with made-up values.

## Before `home-rust`

1. **"No functions" on Vercel stays although nobody can look any more (promise 2).** Only the next deployment ends it, and the app learns of that over the same key. If the key is refused, or the project can't be read, the place is still missing from the map a year later. Both reviewers found it. It doesn't stop this piece: the model on `main` says the same (`absentForSec: null` in `roads.json`; `map.test.ts` even demands it after nine days), and nothing shows the map yet. **What has to be true:** without a recent successful look at the project itself the place is "not known". Three smaller holes go with it:
   - After 90 days `tidy` removes the event of the deployment, and "not known" turns back into "not in use" (tried: day 88 `unknown`, day 95 `absent`). The model never tidies, so here the two differ.
   - A deployment less than two minutes after the look never counts as a newer one (read; also in verdict 1 of `model-faults`).
   - A read stamped three days ahead by a wrong clock keeps "not in use" alive for as much longer (tried). The loop puts the clock right now, so it is rare.
2. **Moved places and hidden roads are lost when a data file goes aside or the user starts over (promise 4).** `CARRIED` in `rescue.rs` lacks `node` and `edge`, and the report calls everything complete. The submission names it for the older file, not for starting over. Nothing writes these tables today, so nobody loses anything yet. Rows without a moved position need the filter of the migration.

## What holds

- GitHub: complete run 52128029287 and breaks on purpose 52128029275 for this commit, green.
- Promise 1: 1,500 random cases of mine with other seeds, up to three messages at once and the file closed and opened in between, and the same cases with a disk that fills up: every answer as the model's.
- Promise 2 for Supabase: "not in use" for 47 hours after the last look, "not known" at 49 (tried). For Vercel after a deployment that could not be read: "not known" after 11 minutes (tried).
- Promise 3: four lists with a place and five without it, two of them late or twice: told once each (tried).
- Promise 4: restart (tried) and the file of 12-25 (its test was read).
- Promise 5: a batch with one wrong provider changes nothing, the good parts in it neither (tried).

## Can wait

1. A late line of the log can bring back functions that a list already missed, and tell them as new (`presence_seen`, `arrival`; read and run in the model by a reviewer). **For `vercel-stream`,** which brings such lines.
2. When the first of several waiting batches is given up on a full disk, the later ones still count as complete, and a place that was seen goes back to "not in use" until it is fetched again (`full.rs`; read).
3. With three or more lists the time of "gone" depends on their order, and a late list that still names the place makes it be told twice (`topology.rs`; read).
4. One stored name that nobody knows makes the whole map and every later message of that service fail (`read_memory`; read). No build is known to write one.
5. The model itself takes a project with a wrong provider; only the store refuses it.
6. Times with parts of a second are written differently from the model (`iso`; read).

## Not checked

A real service. Whether the screens say something about a place that is left out.
