# old-data-file: verdict 2

**PASS** for `92d840705b374d05c90b58919ca39b0970256ed6`.

Judged by an AI (Claude Opus 5.6). No person looked at it. Only the point of verdict 1 was looked at again, by reading the 43 changed lines and what they call.

## The point of verdict 1 is repaired

- The table for the AI counts as "never there" only if all tables of the file, column by column, are those of one of the two builds of 2026-12-24. The file from verdict 1 can't pass for one: besides the missing table, a file of 2026-12-25 differs from the later of the two in `source_id` and in whether `since_ms` may be empty. If the comparison fails, the table counts as lost.
- The new test has the file from verdict 1, an empty one, and one of a build nobody knows. The real files of 2026-12-24 still count as complete.
- GitHub: run 52113170873 for this commit, all jobs green. The kept table files are unchanged.

## Can wait

The seven points of verdict 1 are open. The known weakness in the submission is on the safe side.

**For the merge with `connect-keys`:** its new column `resource.provider` must not be empty, and older files don't have it. Whoever is merged second has to say what is carried over there, or every project of an older file is left out. The tests in `builds_tests.rs` should turn red then.

## Not checked

The installed app with a real old file; macOS; a real virus scanner or a failing disk.
