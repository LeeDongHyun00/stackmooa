# home-data: submission 2

- **Branch:** `feat/home-data`, **commit** `f7a096fa9f1cea800b190b882bf8ee6e07dfae93`, [pull request 17](https://github.com/LeeDongHyun00/stackmooa/pull/17). `main` (`67f571c`) is in it. Without what came from `main`, the repair is commit `f7a096f`.
- **GitHub:** [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51773519811), [mutants](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51773519732). Both waiting when this was written. The push may have cancelled the runs of submission 1.
- **On the PC:** 38 tests of this piece, 62 selftests, 65 map tests, 208 scenes, `validate.ts`, type check, lint, 282 Rust tests: passed. Seven new mistakes, and the older ones in the same lines: all caught.

Only the five points were repaired.

| Point | Now | Test in `home-data.test.ts` |
|---|---|---|
| 1. A refusal on the way silences the alarm | `blocked_on_the_way` stands in all five lists of the three rules. A new reason that is in no list makes a test fail | "every reason a read can be lost for ...", "a refusal on the way is told like any other lost read, and is no recovery" |
| 2. The end is never told after a repair by a deploy | In the moments after a deploy the rule has seen too little; it is not unable to read. The problem stays confirmed, `a-10.errors-up` does not open beside it, and the end is told | "a new deploy that repairs the failures ends the problem ...", "a deploy does not confirm what can't be read at all" |
| 3. "What we could check is fine" beside an open problem | Said only if no other problem is open, seen by the user or not, and no failure is plain to see. Otherwise the headline is the one of `map-rules`. The problem about the lost read itself does not count: that is what the sentence says | "what could be checked is not called fine while a problem is open ..." |
| 4. The wrong deploy | A problem that opens again takes the time of its own deploy. While it stays open the time does not move | "a problem that comes back names the deploy it came back with" |
| 5. The hour | All cells are as long as the longest one in the hour. Failures are given only if they were read for the same time as the requests, else unknown. "As usual" needs a usual level of at least 100 in the half hour | "the hour is right when its cells have two lengths ...", "nothing is as usual where usually nobody comes" |

## Compared with `map-rules`

90 random situations of five hours and 36 with two deploys (three failure rates, two volumes, repaired by the second deploy, later or never) were played through both engines, minute by minute: what opens, closes and is announced. **One kind of difference:** where the second deploy repairs the failures, `pc-7.deploy-regression` closes and is announced one minute later (31 instead of 30). The ten quiet minutes now begin with the first minute that was really read. This is the same minute as in `deploy-regression` (06:25). The script for this was not kept in the repository.

## Known weaknesses

- With an open problem and something unread, the headline says that something could not be checked and does not name the problem. `map-rules` does the same; the card of the problem is there.
- If the hour holds one long cell, all of it is shown in cells of that length.
- The points under "Can wait" were left for later pieces.
