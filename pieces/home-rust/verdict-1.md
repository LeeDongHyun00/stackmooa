# home-rust: verdict 1

**FAIL** for commit `ffd6901abd6669263148d1a2513251c4b30f9ccf`.

Judged by AI (Claude Opus 5.6): two reviewers, alone, and the verifier with made-up records put through `Store::take_in` and `judge`. "Seen" means the verifier made it happen, "read" means found in the code. Both runs on GitHub are green. In points 1 and 2 the model makes the same mistake as the app, so the comparison can't find them.

## What stopped it

1. **A connected project that nobody could read is missing, and the app says "Things look fine right now".** Promise 3, must-keep points 4 and 15.
   - Seen: Vercel is read and healthy, Supabase is connected (`connection`, `resource`) and never sent a map. The headline is calm, `glance` has two places watched, two fine, none unread. It is the same with rows that say `token_invalid`, `provider_error` or `not_checked_yet` for Supabase, and with no rows. No problem opens for the refused key either.
   - Why: map, `glance`, headline and the rules of A-6 all start from the groups that a map message named (`World::targets_of`). The only guard is "no group at all" in `quiet_headline`.
   - Needed: a connected project that has no map yet counts as not read, with its reason, and nothing is fine or counted as "X of Y" without it. A test with two projects of which one was never read.
2. **The app does not say what its switched-off rules would see.** Promise 3 says that they "stand among what the app does not see".
   - Seen: the disk of the database is 97 % full and 99 % of the connections are used. The database is `ok`, `clear` and stands among the fine places. `db-6.disk-filling`, which would call this critical, is off.
   - The list of blind spots has nothing about a filling disk, connections, exposed tables and security advice, a slow site or database, certificates, or fewer and more requests. `blind.database_error_codes` even suggests that query timeouts, deadlocks and a full disk are told.
   - Needed: every rule that is not in `IN_USE` belongs to a blind spot, and a test that ties the two lists together. Switching a rule on is as good.
3. **After the clock was set back during an outage, nothing is judged any more.** The app goes on running and watches nothing. Only in the app, not in the model.
   - Seen, with 5 and with 20 minutes: the functions can't be read from 12:00, the clock goes back before 12:00, one judgement, and the next one comes when the outage is over. Every `judge` from then on fails: `UNIQUE constraint failed: unread_time.service_id, unread_time.target_id, unread_time.from_ms`. Read: until the entry is a day old, also after a restart.
   - Seen on the way: while the clock is back, the timeline says that the time "was filled in", for a stretch that ends before it begins. Nothing was read. The model says it, too.
   - Why: `remember_unread` closes the entry at a time before its start, `overlaps` then misses it, and `write_unread` inserts the same key twice.
   - Needed: no entry may end before it starts, an insert that can meet its own key, and a test with the clock.

## What holds

- The number in "We can't check X of Y" is only said if everything else that was read is fine and no failure is in sight. It equals the marks on the map for places. With one project left out it is wrong, see point 1.
- A failing site beside places that are fine is told. A problem goes on after a restart with its beginning, and is told once.
- An answer survives starting over as long as its problem comes back at once. Seen.
- A judgement is written as a whole or not at all, and nothing private was found in a log. Read.
- The change of the data file keeps every row. Read.

## To do before release

- **Promise 5 is not true for starting over.** Seen: a problem 53 minutes old begins anew, and three lines of the timeline become one. The code says itself that history is lost, and the user decides it. Correct the promise and what the user is told, or carry the tables.
- **Promise 4 is kept only if the problem still fires.** Seen: a problem that is open only because its place can't be read vanishes when its row can't be understood. It is named for one judgement, then never again, and it leaves no line. Read: the same for one that is only held (`holdWhen`).
- **`judge` before `alive` after sleep** counts the night as an outage of the provider. Seen: asleep for 8 hours, "no data" opens at once; with `alive` first it does not. `running_since` should know this itself, or whoever calls `judge` will get it wrong one day.
- After starting over, the answer to "no data" is dropped before that problem can open again, so it alarms again. Read.
- A failure that is plain to see is hidden while something else can't be read, or while an old problem can't be confirmed. The map shows it, the headline doesn't. Seen for a site that fails every other minute beside a lost permission. The order is written in the data format. The coordinator has decided since that the failure comes first; it is built in `home-facts` and not expected in the repair of this piece.

## Can wait

- "There are no functions" is believed too long if the project was read with a clock that was ahead. Read.
- A project that can't be read is not in the number of places, only marked. A place that was never read says "Collecting data", even if nobody collects it.
- An expired key followed by a limit and again the expired key opens a second problem. "Not read since" can be too early.
- The cost grows with old problems and events: all events are read each minute, and `past_findings` has no index. The 50 ms were measured without either.
- A problem hidden behind another at its last judgement disappears from the timeline.

## Breaks on purpose

Five, each in the app alone. All were noticed, so nothing is needed here.

| Break | Noticed by |
|---|---|
| "X of Y" said without asking whether the rest is fine | three comparisons in `rules/model.rs` |
| an item without any row counts as read | `the_tests_of_the_home_screen_are_judged_like_in_the_model` |
| an old problem that can't be confirmed is left out of the headline | four comparisons |
| a state whose problem is gone is not named | `a_problem_that_cannot_be_read_any_more_is_opened_again_and_told` |
| a site that can't be read while offline stays fine | three comparisons |

## Not checked

Real answers of a provider. The 50 ms were not measured again. No window shows this picture yet.
