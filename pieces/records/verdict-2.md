# records, with store-leftovers: verdict 2

**PASS** for commit `6ff116a2eab620780167c2729cf6e8b6ce79d236` (submission 4), which contains `main` at `7d2163e` and `home-data` at `ed825b2`. Merged after `home-data`.

## GitHub

All jobs of CI passed for exactly this commit. The breaks on purpose were still running and were not waited for: the piece changes nothing that they break, and no test that should notice (checked against `mutants.ts`). On the commit of submission 2 (`8b6efe8`) one test of the real vault had failed, though this piece does not touch the vault. The commit after it (`0010bbe`) changes only tests: those that write to the real vault take turns now.

After that `home-data` came in, and `6ff116a` fits the store to its tables: an event keeps the source it was given, and a place nobody has tried to read has no beginning instead of a made-up one. The verifier read these changes; each has a test.

## The three points of verdict 1

The verifier (AI, Claude Opus 5.6) read the changed lines and their tests. The repair did not go beyond the three points, so no new reviewer was asked. The tests play the examples of verdict 1, and GitHub ran them; the verifier did not run them a second time.

1. **A span shorter than the newest cell** is unknown. Both examples are in the test: the deployment nobody has read past yet, and ten minutes of an hour cell.
2. **The share before** is unknown unless the failures were read for at least 80 % of the time of the requests. The test has them never read, read only later, for half of the time, as one long cell that only touches it, and only with a label; and it still says 0 where 0 was read.
3. **Removing a service** looks up before each step what goes next, under the same lock as the deletion. A series without labels that a batch has brought back goes before any label. The test asks after every step, also while the disk is full.

What came with `main` (`known_sec`, the new form of the map) is taken over as it should be.

## Can wait

- `secret_refs` and starting over do not know the new table for the chosen AI yet, so the name of its key is missing there. `engine-leftovers` repairs it, and nothing in the app writes such a key yet.
- Two faults that the builder names are still in this piece and repaired in `records-condensing`: while the disk is full, one batch of more than 200,000 values can push out everything that waits; and a lost gauge is reported one cell too late. What goes is reported, and nothing uses the store before both pieces are merged.
- The list of verdict 1 still holds. **Before anything deletes secrets by `secret_refs`**, a database file that is gone while its `-wal` is there must not count as "no secrets".
- `no_change_is_lost_while_others_change_their_entries` still lets four vaults change entries at once on purpose. If a run turns red there by chance again, that is the place to look.
- The comparison with the model leaves out about four of ten questions about a share, as the submission says. Once the model says unknown itself, they can come back in.

## Not checked

- **Why the removed entry was there again on GitHub is not proved.** Neither the builder nor the verifier has made it happen. If another program can bring back an entry in the same way, a removed token would stay in the vault without a word. Whoever builds the removal of a connection should look once more a little later.
- A full disk, a damaged disk and a power cut in reality; macOS.
- The speed was not measured again; reading a share now needs up to two more readings.
