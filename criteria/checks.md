# The checks

For step 3 of the rules. One command, the same for builders and verifier, in any checkout:

```
node <checkout of review>/tools/check.mjs <checkout>            every check, and what is worse than main
node <checkout of review>/tools/check.mjs pair <main> <piece>   start time and processor share, for the verifier alone
```

It needs Node 24, the Rust version of the repository and Windows; no packages. It prints a line per check and writes `result.json` and one log per check into `.worktrees/.check/results/<commit>/`. It ends with

- **0**: every check ran, passed, and nothing is worse than `main`. Only this counts.
- **1**: something failed or is worse.
- **2**: nothing failed, but not every check ran, or there was no result of `main` to compare with.

The result of `main` is found by itself if the `main` the piece contains was checked on the same PC. A result of `main` that is incomplete, failed somewhere or belongs to another commit is refused. If the checkout changes while the checks run, nothing is kept. `--only a,b` runs some checks and what they need, for trying things out; it writes `result-part.json` and never replaces `result.json`.

## What is checked

What does not wait for each other runs side by side. Compiling is one at a time on the PC, with four jobs, below normal priority.

| Check | Fails when |
|---|---|
| ci commands | `ci.yml` has a command or an action this tool does not know. So a new step of CI cannot be forgotten here. Other changes in `ci.yml` are only pointed out; a reviewer reads them |
| install | `npm ci` fails |
| typecheck, lint, fmt, clippy | as in CI, warnings count |
| window tests | a test fails, or the coverage falls below the limits of the repository |
| engine tests | a test of the Rust code fails |
| validate, selftest, scenes, timing, random | the design tests of `scripts/stage1` fail |
| release scripts | their tests fail |
| generated files | a script that makes files in the repository would change one. Runs in a copy; the checkout stays as it is |
| mutants | only if a path in `mutants.yml` changed: a mistake made on purpose goes unnoticed |
| build, installer | the window, the release program or the NSIS installer cannot be built. The program gets a name and identifier of its own and never touches the StackMooa of the user |
| audit | `npm audit` as in CI |
| window | the real program is started twice, the demo and the settings are opened: an error in the console, a start that never ends, a button that is not there, a demo or settings that do not open, a login entry left behind |

From the results compared with those of `main`, each of these is a "worse":

| Value | Worse from | Why there |
|---|---|---|
| a check | that fails or was not run | |
| a test, by its name | that is gone or is now skipped | a renamed test shows as gone and as new. The submission gives the reason; the verifier reads both |
| scripts and styles of the window, packed | 40 KB more | a third of what `main` has (110 KB); less than that is an ordinary piece |
| everything in the window | 1 MB more | one new font or a set of pictures; the submission has to name it |
| program, installer | 1 MB more | a new library of size |
| time to the first screen | 100 ms and a tenth more | below that the same program differs from itself |
| processor share | 2 points of one core more | the same |

A value past its limit sends the piece back, unless its promises name the growth and the reason. `home` brings the pictures of the map, so its promises have to name them.

## Start time and processor share

Only the verifier measures them, with `pair`. Both must have been built by the checks from exactly what they hold now. It creates `.worktrees/quiet`, waits until no cargo, rustc, link, break run or test run of Node is going and the PC is less than 20 % busy for three seconds, measures, and deletes the file. If the PC does not get quiet within 15 minutes, or is busy for two minutes with something that is no build, it gives up; it never measures anyway.

`main` and the piece are started in turn, five times each, and the one that goes first changes. The start animation of the very first start is played before that and not counted. The time runs from the start of the process to the first picture in which the first screen can be used and the start animation is gone. The share is that of the program and all its web view processes over five seconds, on the first screen and in the demo. The middle value of the five counts. Only this pair is compared, never a stored number.

The must-keep points stand beside it: first screen within 1000 ms, share at most 10 %. If `main` misses one too, the command says so and does not charge it to the piece, as long as the piece is not worse.

## What `main` gives today

Commit `d47e870`, every check passed, console empty. 118 window tests, 136 engine tests, 38 self-tests, 154 scenes, 47 timing, 13 random, 6 release tests. Coverage of the window: statements 96.81 %, branches 95.14 %, functions 93.29 %, lines 98.67 %.

| Value | `main` |
|---|---|
| scripts and styles of the window, packed | 110 KB |
| everything in the window | 1735 KB |
| program | 17025 KB |
| installer | 5695 KB |
| start time | 1271 ms, middle of five |
| processor share | 0 %, first screen and demo |

**Must-keep points that `main` misses today.** Point 1 holds. Point 2 is missed: the first screen stands after 1271 ms, and the short start animation alone takes about 0.9 of the one second. Points 7 to 13 do not apply: the home screen is not in `main` yet. Points 3 to 6 were not checked as a whole; weak points the trial of the code review came across are with the coordinator.

## What it does not see

- **Licences and known faults of Rust libraries**: `cargo deny` runs only on GitHub. The verifier reads that job for the submitted commit.
- macOS. Nothing here runs there.
- How much of the Rust code the tests reach. The broken promises of step 5 stand in for that.
- Frames that are drawn are counted and told, not judged: a hidden or covered window gets fewer. The verifier judges must-keep point 2 with `pair` and by hand.
- Whether an error is hidden: only what reaches the console counts.
