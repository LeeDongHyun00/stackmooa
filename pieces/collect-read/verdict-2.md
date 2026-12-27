# collect-read: verdict 2

**FAIL** for `4401640c2e16efff155d5dec26a083f13444ec74`. In four places a parser says that all is well about something it has not understood. Submission 1 was replaced before its verdict and does not count as a failed try.

Judged by an AI (Claude Opus 5.6): two reviewers who worked alone, on submission 1, and the verifier, who read what changed since and repeated every try below on submission 2. No person looked at it. All answers were made up.

## What stopped it

**1. A finding with an unknown category disappears, and the list is still called complete** (`lists.rs`, `lint`; promises 1 and 5). Tried: a security finding of level ERROR with the category `["SECURITY_V2"]`, `["security"]` or `[]`. Both lists come out empty with `complete: true`, so the records mark every known warning as gone. Only the exact word for speed may be left out.

**2. Rows that don't fit the cells become zeros** (promises 1 and 2). Tried:

- 40 failed requests a day outside the time asked for: 0 requests, 0 errors, and the map says `complete` with no places. The same for database errors (`gateway.rs`, `logs.rs`; by the code also `usage.rs`). A row at the edge may be left out; if there are rows and none lies inside, nothing was answered.
- Counts that come every five minutes instead of every minute: 50, 0, 0, 0, 0, 50 (`usage.rs`).
- Hourly rows of the function statistics, while a cell of one minute is remembered: 3 rows become 180 cells with 177 zeros (`stats.rs`, `step_of`: a remembered length can only shrink). `supabase.json` plans both questions for this collector, by the minute and by the hour. Today's loop does not ask the second one yet.

**3. An unknown word is passed over, and something older or weaker says "fine"** (promise 1). Tried:

- Health: `status: "DEGRADED"` with `healthy: true` is 1. A list with only unknown names is a success without a word (`house.rs`).
- Backups: the newest has an unknown state, an older one is `COMPLETED`: the last backup is "ok" (`lists.rs`).

**4. Trouble that the page still lists as open is told as ended** (`status.rs`; promise 6). Tried: the incident is there with `resolved_at: null`, only its title no longer names the region. It is told as ended at the moment of the look. As long as the page lists a remembered incident without an end, it is open. One that has left the page may be closed, but then promise 6 has to say so.

Each needs a test that fails today. The test that demands the opposite of point 4 has to change.

## What holds

- Nothing is subtracted from the log any more. With that, both reviewers' findings about the app's own checks in the log are gone (a check at the edge of the time made visitors of all others; a visitor's failure could be taken for a failed check).
- Broken on purpose, six times, on submission 1 in lines that have not changed: an `error` in the answer let through; 1,000 rows not called cut; any text as the name of a constraint; any incident as one of the region; cells called known without knowing their length; a negative number read as 0. Tests noticed each one.
- No id of the provider and nothing a visitor typed was found in what is stored or logged, by either reviewer.
- Errors with and without the name of a constraint add up to the total; none is counted twice.
- GitHub: run 52124841547 was not through when this was written; what had finished was green. Submission 1 was green.

## Can wait, largest first

1. The same page of `supabase.metrics` twice gives 0 for disk and commits, and the next one twice too much: 60 % busy for two minutes became 100 % (tried). If the processor's counters stand still, the page is old.
2. An error under another name than `error` beside an empty `result` (`message`, `errors`) reads as "no rows" (tried).
3. `read_stats` with no answers gives zeros, and it can't know whether it got all functions. It should be told how many to expect.
4. An hour of failures that began before the time asked for gives no series and no word (tried, with a remembered hour).
5. A place used today for the first time is missing from the daily count, which says `complete` (tried).
6. A backup time that can't be read gives "no backups" (tried): a false alarm.
7. A metrics page that is cut off in the middle is accepted; a line that can't be read drops out of a sum.
8. The query turns a missing status into 0 and a missing time into 0 ms before a parser sees it. A count of such rows would show it.
9. The database is called well when `pooler` is missing in the answer (tried). The real answer had six of the seven parts that are asked for, so not every missing part can be an error.
10. A row without a readable `ref` in the list of projects becomes "your project is not there".
11. The key of a finding changes when a second one for the same table comes or goes, so its beginning is lost. Better settled before the first records are written.
12. `cache_key` is stored as the provider sends it.

## Not checked

Values of a real answer; an open incident; the changed query for constraints on a real log.

## Next

Only these four points are looked at again. `collect-supabase` and `collect-vercel` stand on this piece, and are looked at once they stand on the repaired one.
