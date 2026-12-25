# records: what will be true

The local records, first half (`src-tauri/src/store/`): taking in what the collectors read, answering questions about it, and staying safe when the app is killed, the disk is full or the file is broken. Nothing is connected to a command or a screen yet.

**Taking in**

1. A batch and the cursor of its collector are stored together or not at all, also when the process is killed in the middle.
2. Demo data is refused and writes nothing.
3. A batch that breaks the contract is refused as a whole.
4. The same batch twice changes nothing. For the same cell the later arrival wins, but an unknown value erases nothing.
5. A cursor is only stored if it follows the stored one, and the caller learns when it did not.
6. What this piece cannot store yet (lists of objects, the map) is reported as skipped; the rest of the batch goes in.

**Reading**

7. Every answer is a value or the reason why there is none. Time that was not read is unknown, never 0, also for a split by label.
8. For all demo scenes and for random batches (late, twice, in any order) the store answers like the reference model in `scripts/stage1/lib/`, with these five differences and no other:
   - Split by label, a time of which nothing was read is unknown. The model forgives one missing cell even if it is the only one, and says 0.
   - A span shorter than the newest cell is unknown. The model in `main` says 0 for a count; the one of `home-data` says unknown too.
   - A share before a deployment is unknown unless its failures were read for at least 80 % of the time in which the requests were read. The model says 0 for failures nobody has read.
   - An average over cells of different length is weighted by time. The model gives every cell the same weight.
   - Where a half hour and an hour cover the same time, the hour counts. In the model the half hour hides it.
9. Facts go by their own time. Asked for a moment before the latest one, the answer is unknown.
10. A silence of more than 3 minutes counts as time the app was off, a shorter one does not.

**Full disk**

11. New batches wait in memory, every reading sees them, and they are written in order once there is room.
12. Only a full disk makes data wait. Any other trouble is told as what it is, and what waits stays.
13. Writing is always tried before anything is given up. Only what still does not fit goes, the oldest first, after 2 hours or above 200,000 values.
14. What was given up counts as not read. The caller learns once how much it was and from when to when, for each service. The collector finds the cursor of the disk again, so that it can fetch the lost part.
15. The minutes the app was on while the disk was full are not lost when there is room again.
16. No record is deleted early to make room.

**Broken or newer file**

17. A file that is broken or written by a newer version is refused and stays the same byte for byte, together with its `-wal`.
18. Starting over puts the broken file aside with everything beside it, overwrites none that was put aside before, and says what was lost.
19. Starting over carries over what the user set up, as far as it can be read, and what waited in memory.
20. If the app dies at any step of starting over, the next start finishes it or finds everything as it was. There is never a new file beside an old `-wal`.
21. Starting over is refused while a store has the file open, and for a sound or a newer file.
22. Once the names of secrets could not be read completely, they stay "not known", also after later starts, so that no cleaning removes a token still in use.

**Removing, secrets, speed**

23. Removing a service removes everything that belongs to it and nothing of another one. A removal that stopped halfway never makes an answer 0.
24. The name of a connection's secret can be read before its row is deleted.
25. No error text and no log line holds a path of the PC or a stored value.
26. A log line can only be stored as `Redacted`, for a service that exists. Whichever of `redact` and `records` is merged second brings this function; the submission says which one it is.
27. With 120 series over 90 days, in a release build on a PC that is not busy: one collection is taken in, and the sums of the last hour of all series are read, within 100 ms each, also while something is being written. `cargo test --release --lib store::measure -- --ignored --nocapture` makes the data and prints the times.

**Not promised**

- A really full disk and a power cut: tests limit the size of the file and kill the process.
- Quitting while the disk is full loses what waits in memory.
- Damage in the last bytes of the `-wal` that SQLite itself does not notice.
- Lists of objects, condensing and tidying: they are `records-condensing`.
