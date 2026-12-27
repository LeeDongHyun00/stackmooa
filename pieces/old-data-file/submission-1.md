# old-data-file: submission 1

Branch `feat/old-data-file`, commit `1ceae0d361b68a4a0a1a0eeadbc4aef16ff7bd91`, [PR 22](https://github.com/LeeDongHyun00/stackmooa/pull/22). Complete run on GitHub: 52107720053, green.

## The tests that prove what matters most

All in `src-tauri/src/store/builds_tests.rs`. The tables of the three earlier builds are kept as files in `store/builds/`.

| Promise | Test |
|---|---|
| 1, 2 | `a_file_with_the_tables_of_an_earlier_build_goes_aside_and_what_the_user_set_up_is_carried_over`, `what_an_earlier_build_wrote_last_is_carried_over_too` |
| 2 | `an_earlier_file_that_is_in_use_stays_until_the_next_start` (Windows) |
| 3 | `a_file_of_the_build_of_12_25_is_opened_with_everything_in_it` |
| 4 | `a_file_whose_version_is_lower_than_its_tables_goes_aside`, `a_missing_table_of_every_build_counts_as_lost` |
| 5 | `the_first_migration_is_never_changed_again`, `a_new_file_has_the_tables_of_its_version` |

## Different from before

- When a file is opened, its tables and indexes are compared with those its version should have (`store/shape.rs`). Before, only the version number was looked at.
- A file that does not match takes the way a broken file already took (`store/rescue.rs`).

## Could not be checked

- The real installed app with a real old file: a built app is not started under its real name. The tests build the files from the tables of those builds.
- macOS.

## Known weaknesses

- The history in a file that was put aside is not carried over. It is still on the disk, but no screen shows it.
- No screen tells the user that the app started over. The store knows it (`started_over`) and the app log says it.
- Columns and index names are compared. A later migration that changes only a `CHECK` or only data would not be noticed by a file whose version was set lower.
