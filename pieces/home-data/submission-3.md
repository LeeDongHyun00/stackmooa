# home-data: submission 3

Submission 2 passed. After `player` went into `main`, the branch could no longer be merged. This commit only resolves that.

- Branch `feat/home-data`, commit `ed825b2b45bed834437e93dbf14e443575df1056`: the passed commit `f7a096f` with `main` at `7d2163e` merged in. [Pull request 17](https://github.com/LeeDongHyun00/stackmooa/pull/17).
- GitHub, just begun when this was written: [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51782809131), [mutants](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51782809110).

| Conflict | Now |
|---|---|
| `docs/stage1/locales/en.json` | `main` writes plural texts over several lines. The three sentences of this piece stand there in the same form |
| `src-tauri/src/demo/mod.rs` | The file of `main`. The function this piece had changed is gone there |
| Five files in `docs/stage1/design/` | Generated again with `build-design.ts` |

**One change that was no conflict:** `src-tauri/src/demo/pressed.rs`, a file of the engine. The player builds the snapshot itself and has to pass on `glance`, which is new in this piece. It takes it from the screen that belongs to what was pressed, not from the untouched step: in 6 of the 14 combinations in the scene files the two differ. The existing test that compares every combination with its file now compares `glance` as well.

On this PC: 28 demo tests in Rust, 170 tests of the window, 100 of `home-data.test.ts` and `selftest.ts`, `validate.ts`, clippy, type check, lint: passed.
