# engine-leftovers: submission 2

Branch `fix/engine-leftovers`, commit `bd7ae93bf77fcc446c553dc7c7339dbc07ed37ee`, [PR 19](https://github.com/LeeDongHyun00/stackmooa/pull/19). Runs on GitHub: 51785731460, 51785731520, still running when this was written. New since submission 1: the two points of verdict 1, the tolerance, `main` (844d259) and `records-condensing` ff32915, which brought no change of content.

1. **Damaged head.** A file is now also broken if SQLite will only read it although the system lets us write to it, or if it has tables but the version 0. `open` says so before it writes, and `start_over` judges by the same rule. `a_file_whose_first_page_is_damaged_can_always_be_started_over` turns every single bit of the first 112 bytes; each time the app has to write, and open the file again, or start over and write. `a_file_that_may_not_be_written_is_not_called_broken` covers a file that somebody made read-only.
2. **Off time.** Every stretch in which the app was on is kept until it is written, all of them in one transaction. `what_was_on_between_two_pauses_is_kept_until_it_can_be_written`: 300 minutes without writing, two sleeps, a clock that is set back, writing that works only in part, the next start.
3. **Tolerance.** Ten minutes on top of the three days, tested on both sides.

## Known weaknesses

- With a version 0 the records are whole, yet starting over puts them aside with the file. Nothing is deleted.
- A damaged version number that is higher than ours still looks like a file of a newer app, and is not started over.
- With a second migration, a version that is too low but not 0 has to be recognised as well. That belongs to that migration.
- The other points under "Can wait" are not in here.
