# connect-keys: verdict 1

**FAIL** for `8b7d3259f3f22445b8df8f5dbae1c4c8ec05523d`. Keeping, swapping and removing a key hold. What stops it is one secret that leaves the PC, and four answers that say something else than what happened.

Judged by an AI (Claude Opus 5.6), with two reviewers of the same model who worked alone. No person looked at it. Everything marked "tried" ran against the piece's own server with made-up keys.

## What stops it

1. **A password is sent to the provider** (promise 2; `connect/check.rs`, `secrets/value.rs`). Tried: `MyDogRex2019!`, a whole `postgresql://…` address with its password, `ghp_…`, an `sb_publishable_…` key and a key with the role `anon`, all in the field of Supabase, and the password in the field of Vercel. Every one went out as a key, with 10 requests to Supabase and 2 to Vercel. The database address is what people most easily copy by mistake. The test for this promise has no password in it. If some passwords can't be told from an old key of Vercel, the promise has to say so; for Supabase the shape is known.
2. **A key that no longer works still counts as fine** (promise 8, point 4; `connect/services.rs`). Tried: both providers connected, restart, Supabase answers 401. `service_candidates` only says that the list of Supabase is incomplete, `connection_list` says `ok` for it, and the app even suggests a service of the Vercel project alone, "the only one". The same `ok` stands there when the entry is gone from the vault; then the answer is a bare "not found". The test `one_provider_that_does_not_answer…` uses a 401 and takes this for right.
3. **"Check again" says "missing" although nobody answered** (promise 7; `connect/coverage.rs`, `recheck`). Tried: the permission for SB-3 was missing, then the provider answers 503 to everything. The command succeeds and says again that the permission is missing. Whoever has just added it believes that it did not work. What `try_out` puts under `unknown` is not looked at. For items that only Vercel serves nobody is asked at all, and that succeeds too (read, line 168).
4. **No internet is reported as no answer from the provider** when packets are lost without a word, as with a Wi-Fi that has no internet behind it (promise 8; `connect/projects.rs`, 40 seconds in `connect/mod.rs`). Tried with a server that accepts and stays silent, for the provider and the status pages alike: after 40.0 seconds `connect.no_answer`, reason `timeout`. The three tries take so long that the question whether there is internet is never asked. The test builds the finished answer by hand and can't notice.
5. **An old key that may do everything is not called one** if it begins with `sbp_fc` by chance, about one in 256 (point 14; `check.rs`, `SCOPED`). Tried: `sbp_fc` and 38 more hex digits gives `canWrite: false`, `sbp_0c…` gives `true`. The person then hears nothing of what this key could do.

For the next submission only these five are looked at again.

## What holds

- GitHub: run 52110509353 for this commit, all jobs green. No test is gone; the changed ones follow the new table.
- Five breaks, all noticed: the key in the log (1 test), a key left behind without its row (1), removing although the vault refused (2), the vault tidied by a file that does not belong to it (1), permissions that could not be checked not mentioned (3).
- Both reviewers followed the key from the window to the vault and found no way into a log, an error, a file or an answer.
- After removing a service no row and no key was left (tried).
- **One weakness in the submission is not true, for the better:** if the data file vanishes, the keys stay in the vault (tried: 2 of 2). Please correct the text, or say in which case it is meant.
- The piece is larger than 1,500 lines. The reason given is accepted.

## Can wait

1. A slow check ends a quick one: both began within 30 seconds, and the finished one is "expired" when saved (tried). The time is taken at the start of the command. Better before `connect-screens` is judged.
2. A list that was cut short once stays short until the app restarts, and trying again asks nobody (tried). It does say that it is incomplete.
3. Vercel is asked without a team. If it then shows only the personal projects, the list is called whole although it is not. Only a real account can tell: for the coordinator, before `connect-screens`.
4. Promise 5 says "on the PC". The copy made before a migration and a file put aside keep the service. No user has such a file yet; before the third migration either the copies go too, or the promise is worded differently.
5. One single 401 while checking again marks the connection as invalid until there is a new key (read).
6. A project that moved to another organization is asked about in the old one (read).
7. If the vault was not empty when the data file began, a key that could not be removed stays for good, and nobody hears of it (read, `house.rs`).
8. `KEY=sbp_…` copied with its name is sent as it is and comes back as a wrong key (read).

**For whoever is merged second:** `old-data-file` copies rows from older files into the new tables. `resource.provider` is new and must not be empty, so every project of such a file would be left out. Its own tests should turn red then.

## Not checked

A real provider, the real vault of Windows with this piece, the app window, macOS.
