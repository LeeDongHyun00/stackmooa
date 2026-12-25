# How work gets into StackMooa

The owner set these rules on 2026-12-25; the coordinator wrote them down. They replace every earlier rule about teams and judging. This branch holds only papers: criteria, promises, submissions, verdicts. It is never merged into `main`.

**The repository is public.** No names, e-mail addresses, paths of a PC, links to private pages, session ids or values measured on a real service in any paper.

In all papers `main` means `origin/main` after a `git fetch`.

## What we build

**Goal.** The home screen the owner chose runs in the app with the demo scenes. Behind it the engine keeps tokens safe, limits its requests, hides secrets and keeps records. No real account is connected yet.

**Compared with** the version before it. For the home screen the verifier also notes in the verdict, without a vote, where the owner's reference design is still better. Jurors never see the reference.

**Must-keep points.** Yes or no, checked before anybody judges. One "no", and the piece goes back. A point that `main` itself misses today counts only for the piece that is meant to repair it; every other piece must not make it worse.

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
| **verifier** | writes and tries the criteria, runs the checks again, calls jurors and reviewers, writes the verdict | builds, repairs or votes |
| **coordinator** | splits the work, merges what has passed, checks `main` after it, looks at the real window. Reports to the owner, briefly: what matters and what the owner has to decide, always saying that AI judged and what was not checked | builds, or merges without a PASS |
| **owner** | decides the direction, and everything in the list above | |

## Files and branches

A file has one owner, a branch has one builder. Nobody else writes there.

| Builder | Writes in |
|---|---|
| **window** | `src/`, `docs/`, `scripts/stage0/`, `scripts/stage1/`, `scripts/build-icons.ts`, `.github/`, every file in the root, and the contract: `src-tauri/src/contracts/`, `src-tauri/migrations/`, `scripts/write-contracts.ts` |
| **engine** | the rest of `src-tauri/`, `scripts/release/`, `scripts/update-test/`, and one script: `scripts/stage1/store-answers.ts` |

- `feat/demo-player` is older than this split and holds files of the window. The window's builder goes on writing its files. What that branch still changes in them after it has taken in `map-rules` belongs to the branch from then until it is merged.
- If a change of the contract breaks code of the engine, tell its builder first, change only what the compiler or a failing test asks for, and name it in the submission.
- Whoever needs something from the other side asks its builder directly.

| Piece | Branch | Builder | Jury | Waits for |
|---|---|---|---|---|
| `ci-windows` | `chore/ci-windows` | window | no | |
| `home-design` | none, it is a drawing: version 3 against version 1 | window | **yes** | |
| `demo-data` | `feat/demo-data` (PR 3) | window | with `home` | |
| `map-rules` | `feat/map-rules` (PR 11) | window | with `home` | `demo-data` |
| `player` | `feat/demo-player` (PR 7) | engine | with `home` | `map-rules` |
| `home-data` | `feat/home-data` | window | with `home` | `player` |
| `home` | `feat/home` | window | **yes**, against the last finished home screen in the app (`feat/home-redesign`) | `home-design`, `home-data` |
| `request-limits` | `feat/request-limits` (PR 12) | engine | no | |
| `vault-leftovers` | `fix/vault-leftovers` (PR 15) | engine | no | |
| `redact` | `feat/redact` (PR 13) | engine | no | |
| `records` | `feat/local-records` (PR 14) | engine | no | |
| `records-condensing` | `feat/records-condensing` | engine | no | `redact`, `records`, `map-rules` |
| `store-leftovers` | `fix/store-leftovers` | engine | no | `records` |

"With `home`": these pieces change words and a bar on the bare screen that `main` shows today. They are merged after tests and code review, and the jury sees everything visible in them as part of `home`. This is the coordinator's exception, and the owner has been told; their verdicts say under "not checked" that no jury has seen what is visible. `home` gets both, jury and code review.

`home-design` has no commit. Its submission names the SHA-256 of the one packed file that is judged, and its own checks (`--check`, `--keys`, `--measure`) take the place of the common command. What a drawing cannot show is noted as not checked, not as a "no".

## 1. Criteria first

Before anything is built, the verifier writes down what is checked, what the jurors are asked and what the reviewers look for (`criteria/`), and tries it on versions that were broken on purpose.

- **Checks.** A test removed, a slower start, an error in the console: the check command has to report each.
- **Code review.** A finished part of the code with at least five planted faults that no test notices. The reviewers together have to find four, and every one that loses data, lets a secret out or calls something fine that is not.
- **Jury.** Six pairs, eight new jurors each. One fault in each broken copy, two of the faults of a kind that the criteria do not mention.
  - Three pairs show the drawn home screen against a broken copy of itself: a glaring fault, a middling one, one that is hard to see.
  - Two pairs show the version before it against a copy of the new one with a serious fault. A real new version differs everywhere and could win in spite of a fault.
  - One pair shows the same version twice.

  A fault is found when at least three jurors name it and the broken copy would not pass by step 4. Against the glaring fault the sound version also has to pass. With the same version twice neither side may pass, and fewer than three jurors may name a defect on one side only. Defects that both sides share do not count here.

If a fault is missed, the criteria change, not the fault. Then new jurors or reviewers try the missed kinds again with new faults, and one found kind with them. Every try stays on record, also the failed ones. After the third try that did not hold the verifier tells the coordinator, who asks the owner.

Checks and code review release all pieces except `home-design` and `home`; these two also need the jury's trial. The coordinator says when. If one part of a trial has to wait, the work may begin, but no verdict may rest on a criterion that has not been tried: until then no PASS.

Meanwhile the builders write `pieces/<piece>/promises.md`: what will be true when the piece is done, one line each. The verifier tells them which line cannot be checked, or what is missing. That is no round and has no verdict.

## 2. Submit

The builder merges `main` into the branch, runs every check with the common command until all pass (without start time and processor share, which only the verifier measures), pushes, and writes `pieces/<piece>/submission-<n>.md`. From then on the branch rests until the verdict. If `main` moves on meanwhile, the submitted commit stays: the verifier compares it with the `main` it contains, and step 7 shows whether both fit together.

A submission says:
- piece, branch, commit, the commit of `main` it contains, pull request
- what is different, and how to see it
- the result of every check
- for each promise the test that proves it, and whether that test failed when the promise was broken on purpose
- **what could not be checked**, and known weaknesses

## 3. Checks again

The verifier takes the submitted commit into a checkout of its own, runs every check again and compares with `main`. Long runs may be started again on GitHub instead, for exactly this commit. Start time and processor share are measured in turn, `main` and the piece, while nothing else is building: the verifier creates the file `.worktrees/quiet`, waits until running builds have ended, measures and deletes the file. While it exists nobody starts a build or a long test run. A file older than 30 minutes was left behind and may be deleted. A piece that changes nothing that goes into the program (no code, no text, picture or style of the app, no setting of the build) is not measured; the verdict says so.

If a single check is worse (a failure, a test gone or skipped without a reason, a value beyond its limit in `criteria/checks.md`), or if a must-keep point is a "no", the piece goes back without jury or review. Verdict: **RETURNED**.

`home` is also measured against the drawing that has passed: places, colours and words in the same scenes. A difference that the submission does not name and explain is a "no".

## 4. What can be seen: eight jurors

- Eight new agents for every submission. None has seen the project, this branch or another juror's answer. Each is an expert with ten years in a field that fits the piece. The eight cover at least four fields, and at least two of them run a small online service themselves.
- They compare the new version with the one before it: the last one that passed or, if none has, the one in the table. A version that failed is never the other side. Same scenes, moment, window size, language and theme, side by side. For every juror the side is drawn at random.
- They are not told how it was made, what was changed or why, what it aims at, which one is new, or how many votes it takes. File names, times and texts give nothing away. They hear in two sentences what kind of app it is, the same for both sides.
- Each answers alone: what each side tells about the service; left, right or no difference; every defect, on which side, and whether it would stop a release; what they could not see.
- **Eight of eight for the new version: passed. Seven: one more juror is called, and eight of nine pass. Six or fewer: failed.** "No difference" is not a vote for the new version.
- **Failed as well, whatever the votes, if three or more jurors say that the new version has a defect that would stop a release.** It need not be the same defect.
- The key is opened after the eighth answer. A ninth juror gets a packet made in the same way. Nobody is asked twice or persuaded. An agent that ends without an answer, or has opened anything outside its packet, is replaced by a new one, and the verdict says so.

## 5. What cannot be seen: tests and code review

No jury. The piece passes when step 3 holds and nothing has to be fixed after this:

- At least two new agents review the code, each alone: one from the field of the piece, one for security and failures. They get the code and its promises, not the builder's explanations.
- The verifier breaks 15 promises of its own choice, or all if the piece has fewer, one at a time. An important promise that can be broken without a test noticing has to be fixed.
- A finding counts only if the verifier has made it happen, or can name the line and the input that make it happen.

## 6. Verdict

`pieces/<piece>/verdict-<n>.md`: PASS, FAIL or RETURNED and the commit it is about; the checks against `main`; the votes, with the side of the new version for every juror; what has to be fixed, the largest first (where, how to see it, why it matters); what was not checked. It says that jurors and reviewers are AI, and which model.

After FAIL or RETURNED the builder repairs the list from the top and submits again. A point that is wrong, or against a decision of the owner, is answered in the next submission instead.

## 7. Merge

The coordinator takes only a commit that passed, one piece at a time: merges it into the newest `main` on the PC, runs every check again, looks at the real window, and only then pushes.

- If it conflicts, or something got worse, nothing is pushed, and the coordinator tells the builder what failed. The builder merges `main`, repairs only that and submits again. The verifier repeats step 3 and writes a new verdict. The votes stay valid only if the jury's scenes look the same as before the repair, and one new reviewer reads every line the repair changed by hand.
- If something shows only after the push, the merge is taken back with a revert. The builder then merges `main` and first reverts the revert, because otherwise git drops the piece's work; after that it goes on as above.
- After every merge or revert the coordinator tells both builders and the verifier: the piece, the new commit of `main`, and which pieces may go on.

## 8. Stop

The verifier writes STOPPED at the top of the verdict and tells the builder and the coordinator, who asks the owner, when
- a piece has not passed three times in a row (FAIL or RETURNED), or
- it hardly gets better: the first point of the last verdict is still there or hardly better, and the builder has not shown that it was wrong; or a second failed jury gave the new version at most one vote more than the first, and no fewer jurors named a defect that would stop a release.

The builder leaves that piece until the coordinator writes, and goes on with another.

## Papers

| Path | Written by |
|---|---|
| `README.md`, `log.md` | coordinator |
| `criteria/`, `tools/` | verifier |
| `pieces/<piece>/promises.md`, `submission-<n>.md` | builder |
| `pieces/<piece>/verdict-<n>.md` | verifier |

All work in one checkout of this branch. Write only your own files and commit them by path: `git add <path>`, `git commit -m "<piece>: submission 1" -- <path>`, `git push origin review`. If git reports `index.lock`, another session is committing: try again, and never delete the lock. Never rewrite history here.

Then send the path, and nothing but the path, to whoever is next: a submission to the verifier, a verdict to the builder, a PASS or a stop also to the coordinator.
