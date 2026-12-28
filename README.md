# How work gets into StackMooa

The owner set these rules on 2026-12-25 and made the checking lighter the same evening, because it took too long and wasted too much: **nothing is checked just because a step has ended. A check runs when it can find something new, once, and where it costs least.** Where `criteria/` or an older paper asks for more, this paper wins.

This branch holds only papers: criteria, promises, submissions, verdicts. It is never merged into `main`.

**Stage 4 began on 2026-12-27: the app is connected to real accounts.** The owner has put off the test of the home screen with people. All pieces of stage 3 are in `main`, their papers in `pieces/`.

**The repository is public.** No names, e-mail addresses, paths of a PC, links to private pages, session ids or values measured on a real service in any paper.

In all papers `main` means `origin/main` after a `git fetch`.

## What we build

**Goal.** Somebody who uses Vercel and Supabase gives the app two keys, and within 30 seconds the map shows their own service with its real numbers. From then on the app says in plain words what goes wrong while it is on, and says so when it cannot know.

**Compared with** the version before it. A screen that has nothing before it is judged with questions instead (chapter 4). Numbers are compared with the pages of Vercel and Supabase themselves (chapter 7).

**Must-keep points.** Yes or no. One "no", and the piece goes back. A piece is looked at only for the points it can touch. A point that `main` itself misses today counts only for the piece that is meant to repair it.

For everything:

1. Every check passes on Windows, and the window's console shows no error.
2. From the second start on, the first screen (not the start animation) stands within 1 second. What opens or moves is drawn 60 times a second, the small signs on the roads at least 24 times. Motion takes at most 10 % of one processor core.
3. The user's services are only read.
4. Nothing that was not checked is called fine.
5. The app says what is wrong. It never says how to repair it; it leads to an AI or to the official documentation.
6. No token, key or personal data gets into a log, a picture, a paper or anything sent to an AI.

For the home screen:

7. All connections are the same kind of road. The direction of request and answer is read from arrows, not from colours or dots.
8. No description stands under a place.
9. A place or road that may not exist is transparent and dashed. A value the app cannot know says so.
10. What the map shows is how Vercel and Supabase really work.
11. One problem has one number and one period everywhere.
12. What may be intended is asked about, not ruled on.
13. The background shows how serious a problem is.

New in this stage:

14. A key goes from the window to the Rust side once and is kept only in the vault of Windows. The person is told what the key could do, also where it could do more than the app needs, and can take it away again at any time.
15. When a key has run out, the PC has slept, the internet is gone or a limit is reached, "everything is fine" disappears.
16. The rules in Rust give the same answers as the model: in every scene and in random situations.
17. The map moves within 30 seconds after the second key.
18. Whoever has connected an account can say that the app only watches while it is on.
19. A data file that an earlier version wrote is opened or put aside. It is never broken or lost.

For every screen, from the owner's own design standard (2026-12-28). Where it differs from what the owner chose for the home screen, that choice stays. An older screen is measured by these points only when a piece changes it:

20. What is pressed stands together in one fixed place, apart from what is read. One filled button per screen, always in sight.
21. One question per page. From three steps on the person sees how far they are. The cursor stands in the field, Enter goes on, and going back is always possible.
22. Text that is read and fields are at least 1rem, and what is pressed is at least 2.75rem high.
23. One accent colour. The colours of states only say how something is.

**Never without the owner's yes:** a public release (tag, release, store, post), a payment, a paid API, deleting data, making or changing anything in the owner's accounts (a key, a project, a deployment, a setting), a signing key, registering a name or a domain, anything for macOS. Data means branches, records, notes, work that is not committed, and vault entries that a test did not make itself. Build folders and leftovers of a test are not data.

**Real accounts are only read, and only by two:** the finished app, with keys that the owner makes and pastes, and the session that measures (GET only). Builders and verifier use a server of their own with made-up answers in the measured shape. Nobody asks for a key. No key, project name or measured number comes into a paper, a test, a picture or a message.

## Who does what

| | Does | Never |
|---|---|---|
| **connect**, builder | what comes in, and the window: keys, permissions, projects, collecting, the screens with their words and buttons, the documents | gives a verdict |
| **judge**, builder | what it means: the model and its rules, the same rules in Rust, the picture for the home screen, the records | gives a verdict |
| **corner**, builder | the small window at the edge of the screen, which it had tried before | gives a verdict |
| **designer**, builder | how it looks: draws it first, then builds the map, the opened place and the rooms in the window itself | gives a verdict |
| **verifier** | reads what GitHub ran, calls reviewers and jurors as deep as the risk asks for, writes the verdict | builds, repairs or votes; repeats a run that GitHub has done |
| **measuring** | asks the real services what no document says; tells the builders what is true in general | writes code of the app |
| **coordinator** | splits the work, merges what has passed, looks at the run on `main` after it, at the real window when something visible has come in, and compares the app with the providers' pages. Reports to the owner, briefly: what matters and what the owner has to decide, always saying that AI judged and what was not checked | builds, or merges without a PASS |
| **owner** | decides the direction, and everything in the list above | |

## Files and branches

A file has one owner, a branch has one builder. Nobody else writes there. The division is new, because a connection runs through window, Rust and documents alike.

| Builder | Writes in |
|---|---|
| **judge** | `scripts/stage1/`; in `docs/stage1/`: `rules/`, `registry/`, `demo/`, `02-data-format.md`, `03-rules.md`, `08-demo-scenarios.md`, `09-traceability.md`; in `src-tauri/`: `migrations/`, `src/rules/` and `src/probe/` (both new), `src/store/`, `src/home/`, `src/texts.rs`, `src/texts/`, `src/contracts/{rules,registry,screen,demo}.rs`, `src/commands/{home,findings}.rs` and new command files that only read records (timeline, charts, one finding) |
| **corner** (since 2026-12-28) | `src-tauri/src/edge/` (new) with its tests and pictures; `src-tauri/src/home/now.rs`, which it moves out of there |
| **designer** (since 2026-12-28) | `src/features/town/`, `src/features/place/`, `src/assets/things/` (all new), `src/preview/Town.tsx`, `docs/stage1/design/tokens.json`, `scripts/stage1/build-design.ts`. For `new-rooms`, once `new-home` is in: `src/features/connect/` without `LiveHome.tsx`, `src/screens/{Welcome,SettingsDrawer,StartFailed}.tsx`, `src/components/` |
| **connect** | everything else: `src/`, the rest of `src-tauri/`, `docs/`, `scripts/`, `.github/` and the root |

- **For `own-details` alone, connect writes in judge's corner:** `src/commands/{home,findings}.rs`, and the new files `src/home/card.rs` and `src/home/trend.rs` with their tests. What they need from the rest of `src/home/` they call, and don't change.
- **For `own-ai-text` alone, judge writes in connect's corner:** `src-tauri/src/commands/ai.rs` and `src-tauri/src/ai/`.
- **Lists that all need:** `src-tauri/src/lib.rs`, `src/command_names.rs`, `src/commands/mod.rs`, `capabilities/main.json` with `permissions/`, `Cargo.toml` with its lock, `locales/ko.json`, `locales/en.json`, `registry/promises.json`. Add your own lines, change nobody else's, reorder nothing.
- `docs/stage1/contracts/` is written by `npm run contracts`. Whoever changes a contract commits what it writes.
- Whoever needs something from the other side asks its builder directly. If a change of a contract breaks code of the other side, tell its builder first, change only what the compiler or a failing test asks for, and name it in the submission.

**Where the two meet:**

- What is collected gets into the records only through `Store::take_in`. Collecting judges nothing.
- The rules read only the records and write only findings and their states there. They know no network and no window.
- After every intake, and at least once a minute, the loop asks the rules for the new picture and hands it to `home/feed.rs`. The loop belongs to **connect**, the function it calls to **judge**. Agree on its signature before either side builds on it.
- A new table or column is a new migration by **judge**; **connect** asks for it. `0001_init.sql` is never changed again: people have files that it wrote.

| Piece | What is in it | Builder | Risk | Needs |
|---|---|---|---|---|
| `old-data-file` | a data file with the tables of an earlier build is recognised and put aside | judge | high | |
| `connect-keys` | take, check, keep, swap and remove a key; find the projects; begin and remove a service; what each missing permission means | connect | high | |
| `model-faults` | the faults of the model that the Rust side would otherwise copy | judge | middle | |
| `connect-screens` | the way from the first screen to the own home screen; connections and permissions later on; "it only watches while it is on" | connect | visible | `connect-keys`, `old-data-file` |
| `judge-rust` | conditions, states and findings in Rust | judge | high | `model-faults` |
| `collect-supabase` | the timetable; answers, logs and status pages become records | connect | high | `connect-keys`, the measured facts |
| `home-rust` | the home picture and the timeline from the records. "We read again" is said only with proof: what the problem was about has been read since | judge | high | `judge-rust` |
| `own-map` | the loop asks for a new picture; the own map in the window, and what the window says while there is none; how far one is while connecting | connect | visible, high | `home-rust` |
| `own-details` | an opened place of the own service with its numbers, lists and charts; folding, and answering "this is intended" | connect | high | `home-rust` |
| `collect-vercel` | project, domains, deployments, rollback, planned jobs | connect | middle | `collect-supabase` |
| `signs-of-life` | what people did with the service: rows saved by table, sign-ins, new accounts, uploads, each with the time of the last one. Names of tables only, never a filter, an id or an address | connect | high | the measured facts |
| `own-site` | the site from outside: answer, certificate, name, files that should not be public. In two pieces: one look and what it says; when it looks and what the records get. Without it the site is never read, and nobody's service can be called fine | judge | high | `own-map` |
| **the first real picture** | the owner's own service in the app, still in the old look (chapter 7) | coordinator | | all above, and `own-ai-text` from the table below |
| `vercel-stream` | requests and errors of functions from the live log | connect | high | real lines of a function; the owner's service has none, so the owner is asked after the first real picture |
| `look-back` | what happened while the app was off | judge, with connect | high | the first real picture |

**The new look,** chosen by the owner on 2026-12-28: a small ring at the edge of the screen that grows into a line, a card and the window, and in the window our map. The draft won against today's app with eight of eight (`pieces/new-look/verdict-draft-1.md`); its third round works in what today's app does better. The new parts are built beside today's screen and shown in the preview only. Then one piece switches the window over and takes the old parts out.

| Piece | What is in it | Builder | Risk | Needs |
|---|---|---|---|---|
| `edge-window` | the small thing at the edge of the screen, drawn by Rust without a page: window, dragging, places, hiding, Narrator. Goes in with its switch off | corner | high | the trial of 2026-12-28 |
| `home-facts` | what the new look needs and the home picture lacks: the last hour of every place in minutes, since when a place is unread, the last look for each provider, what people did in the demos, three more headlines | judge | high | `home-rust`, `signs-of-life` |
| `now-and-then` | a site that opens only now and then is a problem with numbers, and alerts; what happens to the service is told before what the app can't see | judge | high | `home-facts`, `own-site` |
| `new-map` | the map with rings, roads and signs; preview only | designer | middle | the contract of `home-facts` |
| `new-words` | the sentences, the bar at the foot, the question and the pages behind the bar; preview only | connect | middle | the contract of `home-facts` |
| `own-ai-text` | the text for an AI about a problem of the own service, with everything personal masked | judge | high | `own-details` |
| `new-place` | an opened place in the new look; preview only | designer | middle | `new-map`, `own-details` |
| `edge-ring` | the ring and the line with real minutes and the sentence of the home screen. Its look is judged by the jurors of `new-home`, with questions; the switch goes on after that | corner | high | `home-facts`, `edge-window` |
| `new-home` | the switch: the window shows the new look, the old parts go | connect | visible | `home-facts`, `now-and-then`, `new-map`, `new-words`, `new-place`, `own-ai-text` |
| `lying-down` | the rings tip over and become the map; shown as a film | designer | middle | `new-map` |
| `from-corner` | the way between the small window and the large one, "read again", a pause for alerts | connect | high | `new-home`, `edge-ring`, `lying-down` |
| `edge-card` | the card, the key, and the movement into the window | corner | visible, high | `from-corner` |
| `new-rooms` | the first run, connecting and the settings in the new look | designer | visible | `new-home` |

"Needs" is the order of the merges, not of the work: a builder goes on with the next piece on top of one that is submitted, and does not wait for its verdict. A piece with more than about 1,500 changed lines of program, tests not counted, is cut in two: nobody reviews more than that well.

## 1. How much is checked

**One complete run per piece, on GitHub,** for the commit that is submitted. It takes half an hour to an hour, depending on the machine GitHub gives, and costs the PC nothing; on the PC, with its owner and three sessions using it, the same run took 85 minutes when it was shorter than today. Nobody repeats it: not the builder, not the verifier, not the coordinator.

**The breaks on purpose** (the second workflow, `mutants.yml`) belong to that run only if the piece changes what they break or the tests that should notice: rules, registry, collectors, `scripts/stage1/lib/`, the scene tests. For every other piece they can find nothing, and no verdict waits for them, even where GitHub starts them.

**On the PC only what the change can have broken:** type check, lint, and the tests of the files it touches. No complete run, no scenes, timing, random or breaks on purpose, no installer, unless GitHub has shown a fault that has to be hunted down here.

**The depth follows the risk.**

| Risk | Which | Besides the run on GitHub |
|---|---|---|
| low | papers, workflows, tests, words | the verifier reads the difference |
| middle | code that shows demo data, or that nothing calls yet | one reviewer |
| high | keys, personal data, records, deleting, and whatever decides that something is fine | two reviewers; the verifier breaks up to five promises, those about secrets, loss and false comfort |
| visible | a screen | one reviewer, eight jurors, the console |

**Start time and processor share are measured once,** with the first real picture, when the PC is quiet. No other piece waits for it.

The criteria stand and have been tried (`criteria/`). They are tried again only if they change; what is new in chapter 4 is tried once.

## 2. Submit

The builder runs the quick checks, pushes, and writes `pieces/<piece>/submission-<n>.md`, half a page: branch and commit, the run on GitHub, what is different, the test that proves each promise that matters most, **what could not be checked** and known weaknesses. Nothing has to be broken on purpose for it. If GitHub turns red, the builder repairs that first. Then the next piece begins.

**Push only what you submit.** Every push starts 10 to 18 jobs of half an hour to an hour, GitHub runs 20 at a time for all pieces together, and a new push throws the running ones away. Unfinished work stays local. `main` is merged in only if something other than the five generated pages in `docs/stage1/design/` conflicts; the coordinator makes those again. Two pieces of which only one is called by the app may be submitted in one commit, with one run.

New pieces need promises only for what a user would notice, and for secrets, loss and false comfort: ten lines at most. The promises that exist stay as they are.

## 3. Verify

The verifier looks at GitHub's jobs for the submitted commit: all green, and no test gone or skipped against `main` without a reason. Reviewers may begin while GitHub is still running.

**A job that the clock ended is not red,** if no test failed in it. The verdict names the tests that it did not get to, and nobody repeats the run for them. They have to be green before the merge at the latest: usually in the run of the commit that has taken the newest `main` in.

- A reviewer is a new agent, works alone, and gets the code and its promises, not the builder's explanations.
- A finding counts only if the verifier has made it happen, or can name the line and the input that make it happen.
- **It stops the piece only if** it breaks a must-keep point, loses data, lets a secret out, calls something fine that is not, blames the wrong one, or ends the app. Everything else goes on the list in the verdict and is taken along with a later piece; the piece passes.
- **After a FAIL** only the points that stopped the piece are looked at again: the repair, and the test that shows it. One new reviewer reads the changed lines only if the repair went well beyond them.

## 4. What people see: eight jurors

Only for visible pieces, once their checks and their review are through.

Eight new agents for every submission. None has seen the project, this branch or another juror's answer. Each is an expert with ten years in a field that fits the piece. The eight cover at least four fields, and at least two of them run a small online service themselves. They are not told how it was made, what was changed or why, what it aims at, which side is new, or how many votes it takes. File names, times and texts give nothing away. They hear in two sentences what kind of app it is. Nobody is asked twice or persuaded. An agent that ends without an answer, or has opened anything outside its packet, is replaced by a new one, and the verdict says so.

**A screen that has an earlier version: compare.**

- The new version stands beside the last one that passed or, if none has, the last finished one in the app. A version that failed is never the other side. Same scenes, moment, window size, language and theme, side by side. For every juror the side is drawn at random.
- Each answers alone: what each side tells about the service; left, right or no difference; every defect, on which side, and whether it would stop a release; what they could not see.
- **Eight of eight for the new version: passed. Seven: one more juror is called, and eight of nine pass. Six or fewer: failed.** "No difference" is not a vote for the new version. The key is opened after the eighth answer.

**A screen that has nothing before it: questions.**

- Each juror gets pictures of the whole way in the right order, four in Korean and four in English, light or dark drawn at random.
- Each says in their own words what the app wants from them and why, what it could do with what they give and what it does, what they would press next on every picture, and what the app will not tell them later. Then every defect, and whether it would stop a release.
- The verifier writes down what counts as understood before the first juror is called, and does not show it to the builder.
- **At least seven of eight have understood everything that was written down: passed.**
- Before the first use the verifier tries the questions on a version in which one important sentence is missing. If three jurors do not stumble there, the questions are changed first.

**In both cases it has failed, whatever the votes, if three or more jurors say that the new version has a defect that would stop a release.** It need not be the same defect.

## 5. Verdict

`pieces/<piece>/verdict-<n>.md`, one page: PASS or FAIL and the commit it is about; the votes, if there was a jury; what stopped the piece, the largest first (where, how to see it, why it matters); the list of what can wait; what was not checked. It says that jurors and reviewers are AI, and which model.

After a FAIL the builder repairs what stopped the piece, from the top, and submits again. A point that is wrong, or against a decision of the owner, is answered in the next submission instead.

## 6. Merge

The coordinator takes only commits that passed, several at once where they fit, merges them into the newest `main` and pushes.

- If `main` has moved since the run on GitHub, the merged state is compiled on the PC before the push (type check, `cargo check`).
- If a piece that passed no longer merges without conflicts, its builder takes `main` in, resolves only that, pushes, and tells the coordinator the commit. GitHub's run on it is the check, and the coordinator reads how the conflicts were resolved. It needs no new submission and no new verdict.
- **GitHub runs everything on `main` after the push: that is the complete check after the merge.** If the merged content is exactly what GitHub has tested on the branch, that run is the check, and the one on `main` is taken out of the queue. If it turns red, the merge is taken back with a revert. The builder then merges `main`, first reverts the revert, repairs, and submits again; only the repair is looked at.
- After a merge or revert the coordinator tells the builder whose work builds on it: the piece and the new commit of `main`.

## 7. With the owner's account

Once everything up to `collect-vercel` is in `main`, the coordinator builds an installer. The owner installs it, makes the two keys and pastes them. Then the coordinator compares, without writing a number into a paper:

- how long it takes until the map moves,
- requests and errors, place by place and over the same time, with the pages of Vercel and Supabase: at most 2 % apart where the app was on,
- what the app says without internet, after the PC has slept, and with a key that was taken back.

What differs goes to its builder with the way to see it. Failures that the owner's service does not show (a crash, a timeout) stay open and are named as open: nothing is broken there on purpose. How a key runs out shows itself when the first real key reaches its end.

## 8. Stop

The verifier writes STOPPED at the top of the verdict and tells the builder and the coordinator, who asks the owner, when a piece has failed three times in a row, or when it hardly gets better: the first point of the last verdict is still there, and the builder has not shown that it was wrong; or a second failed jury was at most one vote better than the first. The builder leaves that piece until the coordinator writes, and goes on with another.

## Papers

| Path | Written by |
|---|---|
| `README.md`, `log.md` | coordinator |
| `criteria/`, `tools/` | verifier |
| `pieces/<piece>/promises.md`, `submission-<n>.md` | builder |
| `pieces/<piece>/verdict-<n>.md` | verifier |

All work in one checkout of this branch. Write only your own files and commit them by path: `git add <path>`, `git commit -m "<piece>: submission 1" -- <path>`, `git push origin review`. If git reports `index.lock`, another session is committing: try again, and never delete the lock. Never rewrite history here.

Then send the path, and nothing but the path, to whoever is next: a submission to the verifier, a verdict to the builder, a PASS or a stop also to the coordinator.
