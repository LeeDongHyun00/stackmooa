# Log

One line for every verdict and merge. Written by the coordinator.

| Date | Piece | Round | Verdict | Merged as | `main` after it |
|---|---|---|---|---|---|
| 2026-12-25 | `home-design` | 1 | PASS | nothing to merge, a drawing | unchanged |
| 2026-12-25 | `ci-windows` | 1 | PASS | `e2d590e` | the tree is the one the verifier checked, bit for bit; all checks again on GitHub: passed |
| 2026-12-25 | `request-limits` | 1 | FAIL | | |
| 2026-12-25 | `vault-leftovers` | 1 | FAIL | | |
| 2026-12-25 | `map-rules`, with `demo-data` | 1 | FAIL | | |
| 2026-12-25 | `request-limits` | 2 | FAIL | | |
| 2026-12-25 | `vault-leftovers` | 2 | PASS | `6afe8f5` | GitHub: passed together with the next line |
| 2026-12-25 | `request-limits` | 3 | PASS | `d8541c4` | compiled on the PC before the push; GitHub: passed |
| 2026-12-25 | `redact` | 1 | FAIL | | |
| 2026-12-25 | `home-data` | 1 | FAIL | | |
| 2026-12-25 | `map-rules`, with `demo-data` | 2 | PASS | `67f571c` | compiled on the PC before the push; GitHub: passed |
| 2026-12-25 | `records`, with `store-leftovers` | 1 | FAIL | | |
| 2026-12-25 | `redact` | 2 | PASS | `257d769` | GitHub: passed |
| 2026-12-25 | `records-condensing` | 1 | FAIL | | |
| 2026-12-25 | `player` | 1 | PASS | `7d2163e` | in `Cargo.toml` two new lines met at one place, both kept; compiled on the PC before the push. Submission 2 has the very same files, so it needs no verdict; GitHub: passed |
| 2026-12-25 | `home-data` | 2 | PASS | `844d259` | with `player` taken in: `ed825b2`, passed on GitHub, the same files as `main` now |
| 2026-12-25 | `engine-leftovers` | 1 | FAIL | | |
| 2026-12-25 | `home` | 1 | FAIL | | without a jury |
| 2026-12-25 | `records`, with `store-leftovers` | 2 | PASS | `c68bee7` | one merge for this line and the next two: the last branch holds the other two and `main` |
| 2026-12-25 | `records-condensing` | 2 | PASS | `c68bee7` | |
| 2026-12-25 | `engine-leftovers` | 2 | PASS | `c68bee7` | the same files as `bd7ae93`, which passed on GitHub; `main` passed there too |
| 2026-12-25 | `mutants-paths` | 1 | PASS | `f88c342` | one push for this line, `home` 3 and `stage-3-papers` |
| 2026-12-25 | `home` | 2 | FAIL | | the jury: 8 of 8 for the new version. One number stands under the wrong period |
| 2026-12-25 | `home` | 3 | PASS | `13dcbc1` | the coordinator looked at the real window, built from the same files: see the last decision |
| 2026-12-25 | `stage-3-papers` | 1 | PASS | `d07f06b` | papers only |

## Decisions of the coordinator

| Date | Decision | Why |
|---|---|---|
| 2026-12-25 | **The criteria hold; all pieces may begin, `home-design` and `home` too.** Still open: whether the check command notices a slower start. Until it has, no piece that changes the program gets a PASS; every other check, the reviews and the jury go on. | Counted again from the answers themselves with the keys: none of 40 jurors chose a broken copy, all 40 gave it a defect that stops a release, all 16 said "no difference" to the same version twice. The records of all 56 jurors show no file opened outside their packets. Measuring needs a quiet PC, and its owner is using it. |
| 2026-12-25 | `ci-windows` needs no start time and no processor share. | It changes only workflows and documents. |
| 2026-12-25 | `home-design` is submitted as version 3. It keeps the look of version 2 and repairs only its known gaps and what the jurors of pairs 6 and 7 named on both sides. | A known fault is repaired before a submission, not after it. Nearly all 16 jurors named the same ones, for example that "Functions: no problems" stands beside "6 functions with admin rights". |
| 2026-12-25 | New piece `store-leftovers`: weak points of `main` in the database, the settings and the login start that nobody planted. | The two reviewers of the trial found them. Some call something fine that is not. |
| 2026-12-25 | `home` is measured against the file of `home-design`, submission 1 (`c83ac3f3…`). The 16 points of its verdict become lines in the promises of `home` before it begins, or its submission says why a point is wrong. Points 1 to 3 come first. Without point 1, which rests on lines 1 to 3 of `home-data`, `home` gets no PASS. | Votes and defects counted again from the eight answers: eight for the new version, no defect in it that stops a release. The data behind the drawing says "no criterion yet" for the storage, and the drawing shows a tick: right for a drawing that waits for `home-data`, wrong for the app. |
| 2026-12-25 | One more line for `home`: when a place disappears from the data while it is open, no empty panel stays behind. It says that the place is gone, or closes, and the focus goes to something that exists. | Seen by the coordinator: the drawing opens an empty panel for a place it does not know. A function that is deleted while its panel is open would look like that. |
| 2026-12-25 | `ci-windows` is merged; `main` is `e2d590e`. `demo-data` and all engine pieces take it in before they are submitted. In `mutants.yml` it meets `map-rules`: keep the three parts of `map-rules`, on Windows only. | |
| 2026-12-25 | If `main` has not moved since the verifier's checks, the merge gives exactly the tree that was checked. Then the checks after the merge run on GitHub, on `main`, and not a third time on the same PC. If one fails there, the merge is taken back. A piece that changes the program is still started on the PC and looked at before the push. | The same files on the same PC give no new answer, and with three sessions building, one complete run took 85 minutes. |
| 2026-12-25 | `request-limits`, point 5: a 403 is `missing_permission` only if its body is an error of the provider's API. Any other 403 is `format_changed`, without a repeat. The sentence for it ("something on the way refused the request") and the line in `01-architecture.md`, chapter 5, come with `home-data`. | The document says "every other 403", and the builder kept to it. But a page of a firewall says nothing about the token, and nothing about the provider either. |
| 2026-12-25 | The points around `ci-windows` in its verdict: 3 to 6 go into the next piece of the window that changes those documents. 1 and 2 (`release.yml`) are repaired before the first release tag, which nobody sets without the owner. | None of them can do harm today: a release stops while the public key and the address are empty. |
| 2026-12-25, evening | **The owner wants less checking: it took too long and wasted too much.** `README.md` is new from "How much is checked" on: one complete run per piece, on GitHub, and nobody repeats it; the depth follows the risk; after a FAIL only the repair is looked at; nobody waits. | One complete run on the busy PC took 85 minutes, on GitHub it takes 12. The second runs of the verifier and the coordinator found nothing that GitHub had not. The tests noticed 45 of 46 breaks on purpose. What found the real faults were the reviewers and the jurors. |
| 2026-12-25, evening | No piece waits any more for the measurement of a slower start. It is made once, for `home`. This replaces the first decision of this table where it says otherwise. | Nothing that waits for a verdict now is started with the app yet, so there would be nothing to measure. |
| 2026-12-25, evening | `demo-data` goes into `main` together with `map-rules`, and `store-leftovers` together with `records`: one submission, one run, one review each. | They stand on each other. |
| 2026-12-25, night | No verdict on `records`, `records-condensing`, `engine-leftovers` and `home` waits for the breaks on purpose. | Against `main` the first three change one file there, `scripts/stage1/store-answers.ts`, which nothing breaks and no scene test reads. `home` changes the expected names of two buttons in one test. |
| 2026-12-25, night | The runs of the breaks on purpose that were still going for merged pieces, for `main` and for `home` are cancelled. | They can find nothing there (line above), and they kept machines busy that other runs wait for. |
| 2026-12-25, night | **The owner wants the work to stop once `home` is in the app and the coordinator has looked at the window**, before the test with people. No new piece begins. `home` is judged as before: a FAIL still sends it back. | The owner's decision. |
| 2026-12-25, night | The start (must-keep point 2) is repaired with the next submission of `home`: from the second start on the start animation is shorter. The jury does not vote again for it. | 1276 ms instead of 1000, in `main` as in `home`; 900 ms of it are the animation. No juror saw the start. The owner gets a copy to use when the work stops. |
| 2026-12-25, night | The pull requests 2, 4, 5 and 8 are closed without merging; their branches stay. | `home` replaces all four. |
| 2026-12-25, night | **The coordinator has looked at the real window**, built from the files that are in `main`, in Korean at 1280×800: first start, second start frame by frame, settings, the list of scenes, five scenes, two opened places, the text for an AI, dark, 900×600. It also opened with a data file of the version of 2026-12-24, and a changed setting was still there after the next start. No error in the console. | One small thing for later: under the small chart of an opened place the two times run into each other. Not looked at: English, four of the nine scenes, the recording size, the tray. |
| 2026-12-27, evening | **Stage 4 begins: real accounts are connected.** The owner puts the test with people off and allows the browser with their own sign-ins to be used for it. `README.md` is new: goal, points 14 to 19, who does what, files, pieces, chapters 4 (screens with nothing before them) and 7 (the owner's account). | The owner's decision. |
| 2026-12-27, evening | Two new builders, **connect** and **judge**, take the place of window and engine. | Connecting an account runs through window, Rust and documents alike. With the old division every step would have needed both builders. |
| 2026-12-27, evening | The defaults in chapter 12 of the product plan hold: attacks are only shown as information; no reading of changes to the database structure in this version; planned jobs only where Vercel runs them; no request other than GET, also for older logs; the PC may go to sleep; keys of Vercel that can write are accepted, and the screen says so. | They were due at the start of stage 4, and the plan says what holds without another decision. |
| 2026-12-27, evening | **A key is checked** by reading the list of projects and then making one small read for each permission. A 403 of the provider's API names the missing permission. If the provider does not tell when a key runs out, the person picks the date. | Left open by the plan. It uses only calls that the collectors make anyway. |
| 2026-12-27, evening | **One service in this version.** `service_create` is refused while one exists. `service_remove` is new: the keys first, then the rows, after a clear question. Removing only a connection keeps the service and its history; its places then cannot be checked, and the screen offers to connect again. | The plan described removing a service, but no command did it. |
| 2026-12-27, evening | **Which two projects belong together:** suggested only if exactly one pair fits, because the names are the same without case, hyphens and endings such as web, app, api, db, prod, dev. The person always confirms. The app never says later that a pair is right. | The plan said "similar" and nothing more. |
| 2026-12-27, night | **The owner allows one test project at Vercel and one at Supabase,** in an account used only for this and inside the free plans. The coordinator makes them in the owner's browser; what goes into them is written by the measuring session. Keys for them are made by the owner. | A crash, a timeout or a run-out key cannot be tried on the owner's own service, and that service has no functions, so its live log is empty. |
| 2026-12-27, night | A wrong key and a key that has run out get the same answer from both providers. The app tells them apart only by the end date that was saved with the key; without a date it says that the key no longer works, and not why. | Measured with made-up keys and with two old ones. |
