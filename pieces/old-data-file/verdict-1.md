# old-data-file: verdict 1

**FAIL** for `1ceae0d361b68a4a0a1a0eeadbc4aef16ff7bd91`. One point stops it, and it is small. Everything else holds.

Judged by an AI (Claude Opus 5.6), with two reviewers of the same model who worked alone. No person looked at it.

## What stops it

**A file that has lost its table `ai_setup` is reported as complete, and the name of its key as not needed.** (`store/rescue.rs`, `never_had`; promise 4)

- To see it: a file of the build of 2026-12-25 with everything in it, among it an AI whose key is called `secret-3`; then `DROP TABLE ai_setup`; then `Store::open`. I ran this. The report says `ai_setup`, 0 rows, `is_complete: true`, and `secret_refs()` answers `Known(["secret-1", "secret-2"])`.
- Why: `Known` means that every other key belongs to nothing any more. Whoever tidies the vault by it deletes a key of the user's. The report says that nothing was lost.
- Cause: `never_had` takes any sound file without this table for one of 2026-12-24. The file of 2026-12-25 without it looks the same to it. Both reviewers found this independently. The test for a missing table drops only `channel`.
- How likely: no real file is known to be like this, and nothing outside the tests asks `secret_refs` yet. The next piece will, and then the error can't be taken back. That is why it counts now.

For the next submission only this point is looked at again.

## What holds

- GitHub: run 52107720053 for this commit, all jobs green; no test was removed.
- The three kept table files are, byte for byte, all versions of the first migration there ever were in the history. The two of 2026-12-24 differ from today's in columns, so they are recognised. What is carried over has the same tables in all of them, except `ai_setup`.
- The two builds of 2026-12-24 could write nothing but settings. A real file of them loses nothing.
- Five breaks, all noticed: other tables opened as right (4 tests), the old file deleted (13), answers not carried over (1), a lost table counted as never there without looking at the others (2), every table called complete (8).
- An old file of 95 MB, nearly all of it settings, was carried over in 4.3 seconds, in a build without optimization.

## Can wait

1. A reading error that passes (a virus scanner, a drive) while the old file is copied: the table counts as damaged, the change is carried out anyway and is final. The report says incomplete and the keys count as not known, so it is not silent. For a file that was just found sound, stopping and trying again at the next start would be better. Not made to happen, only read (`store/copy.rs`, `failed`).
2. Before the second migration: a column that the file has and the new tables don't is dropped, and the table still counts as complete (tried with an additional column in `service`). The same for two rows with the same key (read).
3. Before moving places, hiding roads or folding a finding is built: `node.moved_x`, `edge.hidden` and `finding.folded_ms` belong to the user, but are neither carried over nor named in the report. No build can write them yet.
4. The comparison sees neither `CHECK` nor `UNIQUE` nor foreign keys, though the comment in `shape.rs` says it takes everything that decides whether a row fits. None of the three builds differs only there.
5. The report has no field for the reason, and the file put aside is called `.broken-…` although it is sound. Whoever builds the screen for it needs to tell "an update" from "damage".
6. A file put aside keeps lines of logs beyond the 7 days, and keeps the data of a service that is removed later. The user should learn that the file exists.
7. The test of promise 5 compares two files of the repository. Changing both at once stays green.

Already so on `main`, not charged to this piece: a negative version number says "written by a newer app" when opening and "not broken" when starting over, so there is no way out (tried). A data file that vanished after a clean end counts as a first start, and `secret_refs()` says `Known` with nothing in it (read). **`connect-keys` should know the second one before it tidies the vault.**

## Not checked

The installed app with a real old file; macOS; a real virus scanner or a failing disk.
