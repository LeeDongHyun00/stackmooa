# How work gets into StackMooa

The owner set these rules on 2026-12-25 and made the checking lighter the same evening, because it took too long and wasted too much: **nothing is checked just because a step has ended. A check runs when it can find something new, once, and where it costs least.** Where `criteria/` or an older paper asks for more, this paper wins.

This branch holds only papers: criteria, promises, submissions, verdicts. It is never merged into `main`.

**The work rests since 2026-12-25, night.** The owner wanted it to stop before the test with people. Everything in the table of pieces is in `main`; no piece is open. Whoever takes it up again begins with the last rows of `log.md` and the "can wait" lines of the verdicts.

**The repository is public.** No names, e-mail addresses, paths of a PC, links to private pages, session ids or values measured on a real service in any paper.

In all papers `main` means `origin/main` after a `git fetch`.

## What we build

**Goal.** The home screen the owner chose runs in the app with the demo scenes. Behind it the engine keeps tokens safe, limits its requests, hides secrets and keeps records. No real account is connected yet.

**Compared with** the version before it. For the home screen the verifier also notes in the verdict, without a vote, where the owner's reference design is still better. Jurors never see the reference.

**Must-keep points.** Yes or no. One "no", and the piece goes back. A piece is looked at only for the points it can touch; all of them are gone through once, for `home`. A point that `main` itself misses today counts only for the piece that is meant to repair it.

1. Every check passes on Windows, and the window's console shows no error.
2. From the second start on, the first screen (not the start animation) stands within 1 second. What opens or moves is drawn 60 times a second, the small signs on the roads at least 24 times. Motion takes at most 10 % of one processor core.
3. The user's services are only read.
4. Nothing that was not checked is called fine.
5. The app says what is wrong. It never says how to repair it; it leads to an AI or to the official documentation.
6. No token, key or personal data gets into a log, a picture, a paper or anything sent to an AI.

For the home screen also:

7. All connections are the same kind of road. The direction of request and answer is read from arrows, not from colours or dots.
8. No description stands under a place.
9. A place or road that may not exist is transparent and dashed. A value the app cannot know says so.
10. What the map shows is how Vercel and Supabase really work.
11. One problem has one number and one period everywhere.
12. What may be intended is asked about, not ruled on.
13. The background shows how serious a problem is.

**Never without the owner's yes:** a public release (tag, release, store, post), a payment, a paid API, deleting data, a real account or token, a signing key, registering a name or a domain, anything for macOS. Data means branches, records, notes, work that is not committed, and vault entries that a test did not make itself. Build folders and leftovers of a test are not data.

## Who does what

| | Does | Never |
|---|---|---|
| **window**, builder | what people see and read: the window, the demo data, the rules and their sentences, the documents | gives a verdict |
| **engine**, builder | what runs behind it: the Rust code, the release scripts | gives a verdict |
| **verifier** | reads what GitHub ran, calls reviewers and jurors as deep as the risk asks for, writes the verdict | builds, repairs or votes; repeats a run that GitHub has done |
| **coordinator** | splits the work, merges what has passed, looks at the run on `main` after it, and at the real window when something visible has come in. Reports to the owner, briefly: what matters and what the owner has to decide, always saying that AI judged and what was not checked | builds, or merges without a PASS |
| **owner** | decides the direction, and everything in the list above | |

## Files and branches

A file has one owner, a branch has one builder. Nobody else writes there.

| Builder | Writes in |
|---|---|
| **window** | `src/`, `docs/`, `scripts/stage0/`, `scripts/stage1/`, `scripts/build-icons.ts`, `.github/`, every file in the root, and the contract: `src-tauri/src/contracts/`, `src-tauri/migrations/`, `scripts/write-contracts.ts` |
| **engine** | the rest of `src-tauri/`, `scripts/release/`, `scripts/update-test/`, and one script: `scripts/stage1/store-answers.ts` |

- If a change of the contract breaks code of the engine, tell its builder first, change only what the compiler or a failing test asks for, and name it in the submission.
- Whoever needs something from the other side asks its builder directly.

| Piece | Branch | Builder | Risk | Merged after |
|---|---|---|---|---|
| `home-design`, `ci-windows`, `map-rules` with `demo-data`, `home-data`, `mutants-paths`, `home`, `stage-3-papers` | done | window | | |
| `request-limits`, `vault-leftovers`, `redact`, `player`, `records` with `store-leftovers`, `records-condensing`, `engine-leftovers` | done | engine | | |

"Merged after" is the order of the merges, not of the work: a builder goes on with the next piece on top of one that is submitted, and does not wait for its verdict.

`map-rules`, `player` and `home-data` change words and a bar on the bare screen that `main` shows today. The jury sees all of it as part of `home`; their verdicts say under "not checked" that no jury has seen what is visible. The owner has been told.

## 1. How much is checked

**One complete run per piece, on GitHub,** for the commit that is submitted. It takes about 12 minutes and costs the PC nothing; on the PC, with its owner and three sessions using it, the same run took 85. Nobody repeats it: not the builder, not the verifier, not the coordinator.

**The breaks on purpose** (the second workflow, `mutants.yml`) belong to that run only if the piece changes what they break or the tests that should notice: rules, registry, collectors, `scripts/stage1/lib/`, the scene tests. For every other piece they can find nothing, and no verdict waits for them, even where GitHub starts them.

**On the PC only what the change can have broken:** type check, lint, and the tests of the files it touches. No complete run, no scenes, timing, random or breaks on purpose, no installer, unless GitHub has shown a fault that has to be hunted down here.

**The depth follows the risk.**

| Risk | Which | Besides the run on GitHub |
|---|---|---|
| low | papers, workflows, tests, words | the verifier reads the difference |
| middle | code that shows demo data, or that nothing calls yet | one reviewer |
| high | tokens, keys, personal data, deleting | two reviewers; the verifier breaks up to five promises, those about secrets, loss and false comfort |
| visible | the home screen | one reviewer, eight jurors, the console, start time and processor share |

**Start time and processor share are measured once,** for `home`, when the PC is quiet; the open part of the trial, a slower start, is tried then. No other piece waits for it.

The criteria stand and have been tried (`criteria/`). They are tried again only if they change.

## 2. Submit

The builder merges `main` into the branch, runs the quick checks, pushes, and writes `pieces/<piece>/submission-<n>.md`, half a page: branch and commit, the run on GitHub, what is different, the test that proves each promise that matters most, **what could not be checked** and known weaknesses. Nothing has to be broken on purpose for it. If GitHub turns red, the builder repairs that first. Then the next piece begins.

New pieces need promises only for what a user would notice, and for secrets, loss and false comfort: ten lines at most. The promises that exist stay as they are.

## 3. Verify

The verifier looks at GitHub's jobs for the submitted commit: all green, and no test gone or skipped against `main` without a reason. Reviewers may begin while GitHub is still running.

- A reviewer is a new agent, works alone, and gets the code and its promises, not the builder's explanations.
- A finding counts only if the verifier has made it happen, or can name the line and the input that make it happen.
- **It stops the piece only if** it breaks a must-keep point, loses data, lets a secret out, calls something fine that is not, blames the wrong one, or ends the app. Everything else goes on the list in the verdict and is taken along with a later piece; the piece passes.
- **After a FAIL** only the points that stopped the piece are looked at again: the repair, and the test that shows it. One new reviewer reads the changed lines only if the repair went well beyond them.

`home` is also compared with the drawing that has passed: places, colours and words in the same scenes. A difference that the submission does not name and explain is a "no".

## 4. What people see: eight jurors

Only for `home`, once its checks and its review are through.

- Eight new agents for every submission. None has seen the project, this branch or another juror's answer. Each is an expert with ten years in a field that fits the piece. The eight cover at least four fields, and at least two of them run a small online service themselves.
- They compare the new version with the one before it: the last one that passed or, if none has, the last finished home screen in the app (`feat/home-redesign`). A version that failed is never the other side. Same scenes, moment, window size, language and theme, side by side. For every juror the side is drawn at random.
- They are not told how it was made, what was changed or why, what it aims at, which one is new, or how many votes it takes. File names, times and texts give nothing away. They hear in two sentences what kind of app it is, the same for both sides.
- Each answers alone: what each side tells about the service; left, right or no difference; every defect, on which side, and whether it would stop a release; what they could not see.
- **Eight of eight for the new version: passed. Seven: one more juror is called, and eight of nine pass. Six or fewer: failed.** "No difference" is not a vote for the new version.
- **Failed as well, whatever the votes, if three or more jurors say that the new version has a defect that would stop a release.** It need not be the same defect.
- The key is opened after the eighth answer. Nobody is asked twice or persuaded. An agent that ends without an answer, or has opened anything outside its packet, is replaced by a new one, and the verdict says so.

## 5. Verdict

`pieces/<piece>/verdict-<n>.md`, one page: PASS or FAIL and the commit it is about; the votes, if there was a jury, with the side of the new version for every juror; what stopped the piece, the largest first (where, how to see it, why it matters); the list of what can wait; what was not checked. It says that jurors and reviewers are AI, and which model.

After a FAIL the builder repairs what stopped the piece, from the top, and submits again. A point that is wrong, or against a decision of the owner, is answered in the next submission instead.

## 6. Merge

The coordinator takes only commits that passed, several at once where they fit, merges them into the newest `main` and pushes.

- If `main` has moved since the run on GitHub, the merged state is compiled on the PC before the push (type check, `cargo check`).
- If a piece that passed no longer merges without conflicts, its builder takes `main` in, resolves only that, pushes, and tells the coordinator the commit. GitHub's run on it is the check, and the coordinator reads how the conflicts were resolved. It needs no new submission and no new verdict.
- **GitHub runs everything on `main` after the push: that is the complete check after the merge.** If it turns red, the merge is taken back with a revert. The builder then merges `main`, first reverts the revert, repairs, and submits again; only the repair is looked at.
- The coordinator looks at the real window when something visible has come in: with `home`, and before a release.
- After a merge or revert the coordinator tells the builder whose work builds on it: the piece and the new commit of `main`.

## 7. Stop

The verifier writes STOPPED at the top of the verdict and tells the builder and the coordinator, who asks the owner, when a piece has failed three times in a row, or when it hardly gets better: the first point of the last verdict is still there, and the builder has not shown that it was wrong; or a second failed jury gave the new version at most one vote more than the first. The builder leaves that piece until the coordinator writes, and goes on with another.

## Papers

| Path | Written by |
|---|---|
| `README.md`, `log.md` | coordinator |
| `criteria/`, `tools/` | verifier |
| `pieces/<piece>/promises.md`, `submission-<n>.md` | builder |
| `pieces/<piece>/verdict-<n>.md` | verifier |

All work in one checkout of this branch. Write only your own files and commit them by path: `git add <path>`, `git commit -m "<piece>: submission 1" -- <path>`, `git push origin review`. If git reports `index.lock`, another session is committing: try again, and never delete the lock. Never rewrite history here.

Then send the path, and nothing but the path, to whoever is next: a submission to the verifier, a verdict to the builder, a PASS or a stop also to the coordinator.
