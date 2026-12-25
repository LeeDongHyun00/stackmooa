# map-rules, with demo-data in it: submission 1

- **Branch:** `feat/map-rules`, **commit** `4e2c0c733f357b4084e5ea723f791c9a30292585`. Contains `feat/demo-data` (`a38e3cd`) and `main` (`e2d590e`).
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/11, now against `main`. PR 3 is in it.
- **GitHub:** [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51764760732), [mutants](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51764760785). Both were still running when this was written.
- **On the PC:** `validate.ts`, 62 selftests, 208 scenes, 60 map tests, 126 app tests, type check, lint, `cargo check --tests`: all passed.

## What is different

`demo-data`: nine finished demo scenes, and a value that was not read is never shown as one of now. `map-rules`: which places and roads are on the map, and what each road says, comes from data (`registry/roads.json`) and from what every reply has seen.

New in the merge: a quiet place whose few requests were refused is told as refused, not as failed (both branches had an answer; the later one stays). Also the documents of points 3 to 6 of the verdict on `ci-windows`, and the wording in PRD A-14.

## Tests for the promises that matter most

| Promise | Test |
|---|---|
| demo-data 4, 5: no old or half-read value as one of now | "a stream and a card show no value read before the cut"; "refused requests and failed sign-ins of a partly read hour ..." |
| demo-data 9: no place is fine with too few requests | "ten requests are needed ..."; `fineWithFew` runs in every scene. In the nine demos the list is empty. In test scenes it happens only in the minute a problem closes |
| demo-data 20: problems open and close as before | 300 random situations compared with `main`, all the same. Before the merge with `map-rules` |
| map-rules 1 to 5: nothing vanishes by silence, order or parts | `map.test.ts` |
| map-rules 6 to 8: "can't tell" is never fine | `map.test.ts`; `falselyFine` in every scene |
| map-rules 13, 14: own values only, zero is not unknown | "each road has the failures and the time of its own callers"; the slow-road scenes |

**Promise 26, what differs from `demo-data`.** Compared by script in every step of the nine scenes: only `nodes`, `edges`, `flows` and `details` differ. Headlines, problems, timelines and place texts are the same. Every place and road has `firstSeenAt` and `lastSeenAt`, and every road a `timeoutRatio` where it can be told. Besides that:

| Where | From → to | Steps |
|---|---|---|
| users → site, share of failures | number → none | all with a number before |
| functions → Data API, users → Data API, time | another number: that of its own callers | A |
| users → login, users → storage, share and time | none → number | A |
| Data API, login → database, share | number → none | A |
| storage → database, amount and basis | estimate → "can't tell" | all except `lost-connection` 1, 2 |
| storage → database, share | number → none | A |
| cards of functions and database | new note: a direct connection is not seen | all |

A = every step of `deploy-regression`, `duplicate-requests`, `normal`, `open-table`, `recording`, `traffic-surge`, and `lost-connection` 0 and 3 (counted from 0).

## Not checked, and known weaknesses

- **The labels of the callers (map-rules 10 to 12) were read in public code and never seen in a real log.**
- The chapter with the results (`docs/stage1/README.md`, 6) says that all 226 mistakes are caught. That is true only if the mutants run is green.
- The random numbers in that chapter were measured before the rules of the map came in; it says so.
- One mistake was taken off the list: without its guard a road with no response time still is not slow. The behaviour keeps its test.
- "Slow" covers only roads to the Data API and Edge Functions. If browser and phone share a road, it is slow when one of them is, beside a time that is the average.
- "Worth a look" is weaker than "미리 챙길 일" (promise 29, changed): the words of the drawing that has passed were kept.
- No jury has seen what changes on the bare screen.
