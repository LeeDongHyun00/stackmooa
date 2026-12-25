# records-condensing: verdict 2

**PASS** for commit `ff329155fd6e10c5121a265cc2045eefab8e3b24` (submission 5), which contains `main` at `7d2163e`, `home-data` at `ed825b2` and `records` at `6ff116a`. Merged after `records`.

## GitHub

All jobs of CI passed for exactly this commit. The breaks on purpose were still running and were not waited for: the piece changes nothing that they break, and no test that should notice (checked against `mutants.ts`).

## The three points of verdict 1

The verifier (AI, Claude Opus 5.6) read the changed lines and their tests. The repair stayed with the three points and the one beside them, so no new reviewer was asked. The tests play the examples of verdict 1, and GitHub ran them; the verifier did not run them a second time.

1. **A wrong clock:** after a break only what was too old at the time before it goes, until the clock has run for 24 hours. The case of verdict 1 (200 days ahead, ten minutes before midnight UTC) is in the test and deletes nothing. A clock that falls back to a year long ago deletes nothing either, by reading.
2. **A list read to its end long ago** counts as complete for two days only. The 30 days of verdict 1 are in the test.
3. **A list from the future** is refused like a fact, with its batch, and the right lists after it count.

Submission 4 is `54f7d3e`; after it only `records` at `6ff116a` came in. Two commits came after submission 3, and the verifier read both. One lets the tests that write to the real vault take turns. The other (`c2bd0e2`) changes what happens while the disk is full: a batch of more than 200,000 values, which could never wait, is given up alone and its caller is told, instead of pushing out what waits; and a lost gauge is reported for the time it was measured over. Each has a test.

Also repaired: who opens the app every third day no longer keeps everything for ever. The three repairs of `records` are in; whether failures were read goes by the seconds really read, also in condensed cells.

## Can wait

- The rest of the list in verdict 1.
- Two different wrong clocks, each at most 35 days after the time before, still vouch for each other: 34 days ahead, then 68, and what was older than 90 days at the first wrong time goes (`tidy.rs`, `Clock::at`, `step <= LONG_BREAK`). Promise 11 says "also if it is wrong twice in a row", and the test tries only 200 and 400 days. Found by reading; hardly ever met.
- The two cases of `removal.rs` that the submission names have no test: the note of a series in memory, and of one that comes just before the service goes.

## Not checked

- A clock that stays wrong for more than a day: then old records do go, as the promises say.
- A full or damaged disk and a power cut in reality; macOS.
- The speed was not measured again.
