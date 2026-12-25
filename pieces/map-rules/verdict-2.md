# map-rules, with demo-data in it: verdict 2

**PASS** for commit `2cd2393b075c44ce7e85b6ff343463eb391e9ac7`, which contains `main` at `e2d590e`.

`main` has moved on to `d8541c4` (`vault-leftovers` and `request-limits`). Its checks count again after the merge.

## GitHub

All jobs passed for exactly this commit: app, scenes, timing, random tests, wording, generated files, dependencies. All three parts of the mistakes made on purpose passed too; that run fails if a single one is not noticed.

## The four points of verdict 1

The verifier (AI, Claude Opus 5.6) read the change, ran the 65 map tests and tried the points with inputs of its own. The repair did not go beyond the four points, so no new reviewer was asked.

1. **Realtime that turns everybody away:** all refused gives `unknown` with their number, and no openings. If only a part is refused, only those let in are counted.
2. **Flutter and Kotlin apps:** counted as phones. `supabase-dart` on a server stays unknown, and nothing blames the functions.
3. **Storage and realtime without their log:** `unknown` when `SB-4` is not permitted, can't be read or is overdue.
4. **The app's own checks:** in 20,000 random situations no failure of a user was hidden and no count went below zero.

## Can wait

- The lists "Can wait" and "`main` has these too" of verdict 1 still hold. `home-data` settles some of them.
- Three collectors feed `SB-4` (`supabase.logs.edge`, `supabase.logs.repeats`, `supabase.usage_recent`). Nothing says what `SB-4` reports when only one of them fails. To be settled before the collectors are written.
- The note for `http.requests` in the vocabulary still says that realtime counts openings.

## Not checked

- **No jury has seen what changes on the bare screen.** It will see it as part of `home`.
- The labels of the callers in a real log, and any real answer of a provider.
- macOS, and the start of the app: measured once, for `home`.
