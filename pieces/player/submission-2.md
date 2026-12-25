# player: submission 2

Submission 1 passed. After `redact` went into `main`, the branch could no longer be merged. This commit only resolves that.

- Branch `feat/demo-player`, commit `886aac808f3020044c37c96b327b468cc038ca3d`. It is the passed commit `978dbe5` with `main` at `257d769` merged in.
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/7
- GitHub: https://github.com/LeeDongHyun00/stackmooa/actions/runs/51781634597 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/51781634697 (just begun when this was written)

The one conflict was in `src-tauri/Cargo.toml`: `player` added `open`, `redact` added `regex`, on the same line. Both stay. Against `978dbe5` nothing differs except what came from `main`.

On this PC: the demo tests in Rust (28), the tests about the network code (6), clippy, fmt and the type check. The points under "Can wait" are not touched; they are noted for later.
