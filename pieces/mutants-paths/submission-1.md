# mutants-paths: submission 1

- **Branch:** `ci/mutants-paths`, **commit** `47c64215dde20122704fff78e67275226dbfe379`, one commit on `main` at `844d259`. [Pull request 21](https://github.com/LeeDongHyun00/stackmooa/pull/21).
- **GitHub**, just begun when this was written: [breaks on purpose](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51791480961), [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51791481017). The breaks start here because the workflow itself is in its own list.

## What is different

- **The list:** `scripts/stage1/lib/`, `mutants.ts`, the four scene tests, and rules, registry, collectors, demo and fixtures in `docs/stage1/`. Before, everything in `scripts/stage1/` and `docs/stage1/` except words and drawings started them, and so did every push to `main`.
- **Eight parts** instead of three, 31 or 32 breaks each. The limit is 60 minutes instead of 90.

## Promises

| Promise | Proof |
|---|---|
| 1 the list is complete | a script compared it with `mutants.ts`: all 27 files that are broken and all four tests are in it |
| 2 the same list twice | compared by the same script |
| 3 no break is lost | `mutants.ts` is unchanged and takes every eighth one; the sum of the eight logs has to be 249 |
| 4 half an hour | **only calculated.** Finished parts of three took 28 to 71 minutes on GitHub. The slowest whole run I found, 174 minutes, gives about 22 a part, plus the start. The run decides |
| 5 one file | `git diff --stat` |

Compared with `main`, none of the engine's three open branches would start them. `feat/home` would, because it changes `home-data.test.ts`.

## Known weaknesses

- **The contracts in `docs/stage1/contracts/` are not in the list**, although the engine takes some lists of names from them. If such a list changes, the scene tests of CI still run, but the breaks do not.
- The list stands in the file twice. A new test in `mutants.ts` or a new folder has to be added in both places by hand; nothing checks that.
- One run now takes eight machines at once instead of three, so other runs may have to wait.
- `feat/home` and the branches of the engine keep the old list until `main` is taken in or they are merged.
