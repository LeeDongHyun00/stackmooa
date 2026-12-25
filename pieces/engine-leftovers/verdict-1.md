# engine-leftovers: verdict 1

**FAIL** for commit `315e0b6d44ad70b3253d1cec6f9161c04d9fd577` (submission 1).

One reviewer (AI, Claude Opus 5.6) read the code against the promises, without the submission. The verifier (the same model) made the points that stop the piece happen, on the PC, with the store of this commit. GitHub's runs had not ended when this was written; nothing in them had failed.

## What stops it

1. **A damaged head still leaves the user without a way out** (promise 4). Every single bit of the first 112 bytes of a sound file was turned over, one at a time. Two bytes go wrong:
   - **Byte 18, `02` to `03`** (the same with six more bits of it): the file opens, but every write fails with "attempt to write a readonly database", a general error. `start_over` answers `NotBroken`. So the file is called sound, nothing is recorded any more, no setting can be saved, and starting over is refused.
   - **Byte 63, `01` to `00`** (the version of the tables): opening fails with "table service already exists", a general error, and `start_over` answers `NotBroken`. The records are whole, but the app never gets to them again.

   `a_file_whose_first_page_is_damaged_can_always_be_started_over` tries only one other value for each byte, where byte 63 looks like a newer version, and it takes a file that opens for good without writing to it.
2. **Hours in which the app ran are told as "off" after a pause** (promise 6). `alive` works at 0 minutes, then fails every minute for 300 minutes for another reason than a full disk. Until then `off_times` is empty, which is right. The PC sleeps ten minutes, the next `alive` comes at 310: now all 310 minutes are off, and once writing works again that stands in the file for good. The store knew better and forgot it: `Awake::after` begins a new stretch and drops the one that was not written. A step of the clock by more than three minutes does the same (by reading). Problems from such a time would be shown as "happened while off" and not told. `minutes_that_could_not_be_written_are_not_time_switched_off` calls the loss of one minute right; there is no limit to it. Only what the app cannot know (it ended before it could write) may count as off, as the submission says.

## Can wait

- **The limit of three days has no tolerance.** A daily collector promises exactly three days. If the clock is set back by a second between its reading and `take_in`, the whole batch is refused. Facts and lists get ten minutes (`AHEAD`). One line; best done now.
- Opening the file again after a refused `start_over` begins with an empty `awake`, so minutes that were not written before count as off.
- `Store::read` does not go through `tell_damaged`: a damaged part met while reading for the screen is a general error until a write or the next start meets it too.
- `tell_damaged` reads the whole file and its `-wal` while it holds the locks, at every call that fails.
- On macOS, closing the file that `tell_damaged` opened gives up the locks SQLite holds on it. Rare, but it can cost the last writes if another program opens the file.
- Own entry switched off, and the one for all users starts another copy (`OffAndElsewhere`): the settings show "off" without a word in the log, and switching on may end in a general error. The comment says it is not called off.
- A reading stored while the clock was far ahead counts as good until then. `expired` could treat an end more than three days after `now` as run out.
- A place first reported as not readable without the time of a try keeps an empty "since" also after somebody tried. The model does the same.
- The report about a lost file names `….broken-<time>`, but only the `-wal` or `-journal` exists under that name, and `clock_ms` also gives the time in the report, not only the name.
- A database file that is gone and left nothing behind still gives "no secrets, known". The submission names it. It must be settled before anything cleans the vault.
- `0001_init.sql` was changed by `home-data`, not here, and a file made before has the same version number. No build was ever released, so only files on the PCs of developers are concerned.

## Looked at and found right

Tries by collector, the key of the chosen AI among the names in use, leftovers of a lost file and dying while they go aside, the two places of the start at login, the window of a recording, the source of an event. No secret, name or path in a log or an error.

## Not checked

A really damaged disk, entries for all users in a real registry, a real window, macOS.

## Next time

Only these two points and the tests that show them, and the tolerance if it is done.
