# ci-windows: promises

Branch `chore/ci-windows`. Builder: window. How each line is checked stands in brackets.

1. No job of `ci.yml` or `mutants.yml` runs on macOS, for a pull request or for `main`. [read the files; list the jobs of a run]
2. No step that only macOS needs is left in these two files: the extra Rust target, the macOS installer, the check of its signature. [search the files for `macos`, `darwin`, `codesign`]
3. Windows loses nothing: every other job and step of `main` still runs, with the same commands, time limits and pinned versions; no new command is added. [compare the jobs, steps and test counts of a run with one of `main`]
4. `release.yml` and `update-test.yml` are unchanged, byte for byte. [`git diff`]
5. The macOS code and build settings of the app are unchanged. [`git diff` shows nothing in `src/` or `src-tauri/`]
6. `docs/PRD.md` says that CI checks Windows only until the Windows app is complete, both where it tells the present state and in the finish line of stage 2. No sentence there still says that CI builds for macOS today. [read every line of the file with "CI" or "macOS"]
7. The PRD still promises an app for Windows and macOS; only the time of the macOS check changes. [read the difference]

There is no automatic test for these lines. They are proven by the files and by one run on GitHub.
