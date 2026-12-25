# home-data: verdict 2

**PASS** for commit `f7a096fa9f1cea800b190b882bf8ee6e07dfae93`, which contains `main` at `67f571c`.

## GitHub

All jobs passed for exactly this commit: app, scenes, timing, random tests, wording, generated files, dependencies. All three parts of the mistakes made on purpose passed too; that run fails if a single one is not noticed.

## Before the merge

`main` is at `7d2163e` now, with `player` in it, and this commit no longer merges without conflicts: `docs/stage1/locales/en.json`, `src-tauri/src/demo/mod.rs` and five files in `docs/stage1/design/`. Its builder should take `main` in. The verifier then looks only at how the conflicts were resolved and at GitHub's jobs for the new commit.

## The five points of verdict 1

The verifier (AI, Claude Opus 5.6) read the change and tried the points with inputs of its own. The repair did not go beyond them, so no new reviewer was asked.

1. **A refusal on the way:** the problem about lost reads opens after 30 minutes and closes only when values really come again. From a refused token, a missing permission or an error of the provider to a refusal on the way: no recovery is reported. It behaves like any other lost read.
2. **A repair by a new deploy:** 48 random situations of two hours, with two deploys and logs up to 4 minutes late, were played through `map-rules` and this version. The only difference while the logs are on time is the one the submission names: the end comes one minute later. With late logs this version is better: `map-rules` never told the end in three of them, this one does.
3. **"What we could check is fine":** no longer said beside an incident of Supabase or Vercel, also after "I've seen it". Never beside another open problem in the 48 situations.
4. **The deploy in the title:** proved by the new test, which plays the case of verdict 1.
5. **The hour:** in 3,000 random mixtures of cells never more failures than requests, and a gap in the failures makes them unknown. A usual level of 0 is no longer "about as usual".

## Can wait

- The list "Can wait" of verdict 1 still holds.
- `readShareBefore` in `scripts/stage1/lib/world.ts` answers 0 if the failures were never read, or not in that time. A rule could then say that nothing failed before a deployment. `main` does the same, and it came up in the review of `records` (verdict 1, point 2). It should be unknown before real data comes in.
- `readObjects` in the same file calls a list complete for ever once it was read completely, however long ago (`records-condensing` verdict 1, point 2). `main` does the same.
- Where the statistics come by the hour, "the last hour" beside the headline can be up to an hour old, because it ends with the last whole cell. Its beginning is in the data, so `home` can say the time.
- With an open problem on the whole project and something unread, the headline does not name the problem. The submission says so; `map-rules` does the same. `home` should show the problem beside the sentence.

## Not checked

- **No jury has seen what is visible here.** That comes with `home`.
- Real answers and real delays of the providers.
- macOS, and the start of the app: measured once, for `home`.
