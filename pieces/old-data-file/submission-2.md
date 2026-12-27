# old-data-file: submission 2

Branch `feat/old-data-file`, commit `92d840705b374d05c90b58919ca39b0970256ed6`, [PR 22](https://github.com/LeeDongHyun00/stackmooa/pull/22). Complete run on GitHub: 52113170873, green.

## The point of verdict 1

A file that lost its table `ai_setup` is no longer reported as complete, and the names of its keys count as not known.

- Before: any sound file without this table counted as one of 2026-12-24, which never had it.
- Now: only a file whose tables all equal those of one of the two builds of 2026-12-24 (`never_had_ai` in `store/rescue.rs`, against the kept table files). Every other file without the table has lost it.
- Test: `a_missing_table_for_the_ai_counts_as_lost_unless_the_build_never_had_it` in `store/builds_tests.rs`. It covers both sides: the file from the verdict, and a real file of 2026-12-24, which still counts as complete.

Nothing else changed since submission 1. The promises are the same.

## Known weaknesses

- A damaged file of 2026-12-24 that lost another table as well now also reports `ai_setup` as lost, though it never had one. That errs on the safe side: no key counts as unneeded.
- The points under "Can wait" in verdict 1 are open. Point 3 (moved places, hidden roads, folded findings) has to be done before anything can write them, with `home-rust`.
