# engine-leftovers: verdict 2

**PASS** for commit `bd7ae93bf77fcc446c553dc7c7339dbc07ed37ee` (submission 2), which contains `main` at `844d259` and `records-condensing` at `ff32915`. Merged after `records-condensing`.

## GitHub

All jobs of CI passed for exactly this commit. The breaks on purpose were still running and were not waited for: the piece changes nothing that they break, and no test that should notice (checked against `mutants.ts`).

## The two points of verdict 1

The verifier (AI, Claude Opus 5.6) read the changed lines and their tests. The repair stayed with the points, so no new reviewer was asked. The tests play the examples of verdict 1, and GitHub ran them; the verifier did not run them a second time.

1. **A damaged head.** A file that SQLite will only read although the system allows writing, and one that has tables but the version 0, are called broken now, by `open` before it writes and by `start_over` by the same rule. The test turns every single bit of the first 112 bytes, and each time the app has to write, or start over and write. A file somebody made read-only is still not called broken.
2. **Off time.** Every stretch in which the app was on stays in memory until it is written, all of them or none. The 300 minutes and the sleep of verdict 1 are in the test, with a second sleep, a clock that is set back, writing that works only in part, and the next start. While the disk is full the stretches go to memory with the rest and are written later, by reading.

The limit of three days has its ten minutes of tolerance.

## Can wait

- The rest of the list in verdict 1.
- With the version 0 the records are whole, yet starting over reads only what the user set up out of them; the history stays in the file that is put aside. With a damaged version number above ours the file still looks like one of a newer app and can't be started over. The submission names both.
- A second migration has to recognise a version that is too low.

## Not checked

A really damaged disk, entries for all users in a real registry, a real window, macOS.
