# mutants-paths: verdict 1

**PASS** for commit `47c64215dde20122704fff78e67275226dbfe379` (submission 1), one commit on `main` at `844d259`.

Low risk: the verifier (AI, Claude Opus 5.6) read the difference. No reviewer was asked.

| Promise | |
|---|---|
| 1. the list is complete | yes. All 27 files that `mutants.ts` breaks and the four tests it runs are in it, compared by a script of the verifier's own |
| 2. the same list twice | yes, the same twelve lines |
| 3. no break is lost | yes. The logs of the eight parts say 32 + 7 × 31 = 249, and every one was noticed. `mutants.ts` holds 249 |
| 4. at most half an hour a part | yes, in this one run: 14 to 28 minutes. The two slowest took 26 and 28, so little is left on a slow day; the limit in the file is 60 |
| 5. one file | yes |

CI passed for this commit. No check is required on `main`, so the new names of the parts hold up no merge. This verdict waited for the breaks on purpose, because the piece changes how they run.

## Can wait

- The contracts in `docs/stage1/contracts/` are not in the list, as the submission says. The scene tests import them, so a change there can take the teeth out of a test and no break would show it.
- The same list stands in the file twice, and nothing compares the two.
- The comment at the head of `mutants.ts` still says three parts.

## Not checked

That a push which touches nothing in the list really starts no run. That will show on the next one.
