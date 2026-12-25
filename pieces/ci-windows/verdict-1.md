# ci-windows: verdict 1

**PASS** for commit `28472b177fdc32c1c4b1d335a361cf7ca5ebdb02`, which contains `main` at `d47e8706cbf485613dd012662a7246867c8665aa`.

## Checks against `main`

The submitted commit in a checkout of its own. Only the part that starts the app was left out, see below.

| check | `main` | this commit |
|---|---|---|
| install, ci commands, typecheck, lint, audit, build, fmt, clippy, generated files | pass | pass |
| window tests | 118 | 118 |
| engine tests | 136 | 136 |
| installer | builds | builds |
| validate, selftest | pass, 38 | pass, 38 |
| scenes | 154 | 154 |
| timing | 47 | 47 |
| random | 13 | 13 |
| release scripts | 6 | 6 |
| mutants | pass | pass |

On GitHub, read job by job for exactly this commit: all jobs of CI and of the mutants workflow passed, none was skipped, `의존성` (cargo-deny) included. The Windows jobs ran the same commands as for `main`, with the same number of tests in each.

`ci.yml` changed, so its lines were read, not only its commands: same jobs, time limits, pinned versions and permissions. The three steps that are gone were already skipped on Windows.

**Not measured, and no jury:** the piece changes nothing that goes into the program. `src/` and `src-tauri/` are the same byte for byte.

## Promises

All seven hold. No automatic test guards any of them; the submission says so. Each was broken once, on paper or in a copy:

| | broken by | who notices |
|---|---|---|
| 1 | macOS put back into a matrix | nobody; the list of jobs in a run shows it |
| 2 | the extra Rust target put back | nobody |
| 3 | `cargo test` without `--locked` | the common command |
| 3 | `cargo test` taken out, a time limit cut to a tenth | nobody |
| 4, 5 | a changed line in one of these files | only a comparison with `main` |
| 6, 7 | the sentence taken out | nobody |

That is enough here. These are decisions about how to work, not behaviour of the app, and a test that reads the workflow files would only repeat them.

## Code review

Two reviewers, each alone: "build and release" and "security and failures". The reviewers are AI, Claude Opus 5.6, and so is the verifier. Both found the edit itself without fault. Their two open questions are answered: no branch rule on GitHub names a macOS job, so no pull request will wait for one, and the mutants workflow did run and pass for this commit.

## To fix

Nothing in this piece. These points came up around it, the largest first. None can do harm today, because a release stops while the public key and the address are empty.

1. **A release still builds macOS, and nothing checks macOS any more.** `release.yml` runs no tests, and the check of the signature is gone with this piece. `docs/stage2/release.md`, chapter 2, says "see that CI passes" and would now be read as true for both systems. Before the first release tag: take macOS out of `release.yml` until it is checked again, or add a line there that the macOS files must not be published.
2. **A fault that only macOS has now stops a Windows release.** In `release.yml` the matrix has no `fail-fast: false`, and `sign` needs both builds. It shows only at the tag, also when a leaked key has to be replaced in a hurry. Before the first release tag.
3. **Nothing says what has to come back.** The list of macOS work in `docs/stage2/README.md`, chapter 3 and after, does not name the removed parts: the matrix entries, the Rust target, the installer, the check of the signature. One line with this commit would do.
4. `docs/stage2/README.md`, line 15, says of the macOS signature "only the setting exists". The last run of `main` built the macOS app and checked its signature, and both passed. Worth keeping: `d47e870` is the last commit known to be good on macOS.
5. `docs/PRD.md`, line 501, says CI runs only on Windows. `release.yml` and `update-test.yml` still run on macOS. Line 508 still has the update confirmed on both systems within stage 2.
6. `CONTRIBUTING.md` invites people with a Mac and names clippy as the gate, without saying that code for macOS is no longer checked.

Older than this piece: `node --test "timing-*.test.ts"` ends with success when no file fits the pattern (tried: 0 tests, exit 0). If these files were renamed, the job on GitHub would be green without a test. The common command would notice, because it compares the tests by name. `release.yml` does not look whether CI passed for the tagged commit.

## Not checked

- `release.yml` and `update-test.yml` were not run.
- Whether macOS still builds. The last proof is the run for `main` at `d47e870`.
