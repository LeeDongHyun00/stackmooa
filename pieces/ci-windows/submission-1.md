# ci-windows: submission 1

- **Piece:** `ci-windows`. Builder: window.
- **Branch:** `chore/ci-windows`, **commit** `28472b177fdc32c1c4b1d335a361cf7ca5ebdb02`
- **Contains `main`:** `d47e8706cbf485613dd012662a7246867c8665aa`
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/16

## What is different, and how to see it

CI runs on Windows only until the Windows app is complete. `git diff origin/main...28472b1` shows four files:

- `ci.yml`, `mutants.yml`: the list of systems is `[windows-latest]`. The steps only macOS needed are gone: the extra Rust target, the installer, the check of its signature. The Windows installer step lost its `if`, which is always true now.
- `docs/PRD.md` (three places) and `docs/stage2/README.md` (two) say so.

Nothing of the app changes, so there is nothing to see in it.

## Checks

The common command: exit 0, "Passed, nothing is worse than main", 85 minutes on a busy PC. Among them 118 window tests, 136 engine tests, 38 self-tests, 154 scenes, 47 timing, 13 random, 6 for the release scripts; the mutants and the window passed. It says that `ci.yml` changed and that it compares only its commands and actions: the rest has to be read. Start time and processor share were not measured; nothing that goes into the program changed.

GitHub, for this commit: [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51742347055) and [mutants](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51742346997), all jobs passed. Compared with `main`: [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51597169867) and [mutants](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51597169660).

## Promises

There is no automatic test for these lines, so none was broken on purpose.

| Promise | Proof |
|---|---|
| 1 no job on macOS | the two runs list eight jobs, none on macOS; `main` has six more, all on macOS |
| 2 no step only macOS needs | no `macos`, `darwin` or `codesign` in the two files |
| 3 Windows loses nothing | the same Windows jobs as on `main`, by name. The same number of tests in the logs of both CI runs: 6, 136, 13, 47, 154, 38, none skipped. The difference shows no other command, time limit or version changed. The common command found no command or action missing |
| 4 `release.yml`, `update-test.yml` | `git diff` is empty |
| 5 `src/`, `src-tauri/` | `git diff` is empty |
| 6 the PRD says Windows only | the present state (chapter with "지금"), the row of stage 2 in the plan and in the finish lines; every line with "CI" or "macOS" was read |
| 7 the PRD still promises both systems | only the time of the macOS check changes; the lines on the app for macOS are untouched |

## Not checked, and known weaknesses

- From now on nothing notices when a change breaks the build or the tests on macOS. That is the decision; the faults will be found together when macOS comes back.
- `release.yml` still builds for macOS when it is started. It was not run.
- The run on `main` after the merge can only be seen then.
