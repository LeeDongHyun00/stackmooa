# home: verdict 2

**FAIL** for commit `31fc59a97e1d0f2e3835b134d0f362e6e64751c3` (submission 2). **One line stops it.** Everything else has passed: GitHub, the three repairs of verdict 1, the jury, the timing. The jury does not vote again if only this line and its test change.

Jurors and verifier are AI (Claude Opus 5.6). No person has judged it.

## What stopped it

**One number stands under the wrong period.** Must-keep point 11, promise 6, and a difference from the drawing that the submission does not name.

- **See it:** `deploy-regression` step 4, open Functions, scroll to "Requests in". It says "Values from the last 5 minutes" and below it "13/min · 24% fail". The 24 % covers 10 minutes (30 of 124), as the same panel says further up. In the last 5 minutes it was 27 % (17 of 63).
- **Also** in `recording` 3 (23 %), `duplicate-requests` 3 ("Timeouts 13") and `traffic-surge` 3 ("Takes 1.3 s"; the line below it does say "over 10 minutes").
- **Where:** `PlaceSheet.tsx`, `Roads`, line 41. It takes the short words of the map, which carry no period. The view of a road and the table use the long ones: "24% (over 10 minutes)".
- **The drawing** left the share out here whenever the problem has its own period (`sheet.js`, `roads`). Either way is fine.
- **The test** should compare the period of every problem's number in "Requests in" and "Requests out", in every scene.

Verdict 1 named the heading's period under "can wait" and did not see that a demo scene shows a wrong one. That was the verifier's miss.

## Jury: 8 of 8 for the new version

Against the home screen of before (`feat/home-redesign`), nine scenes, both sides drawn by lot. The new version stood on the side given here.

| Juror | Chose | New version | "Stops release" |
|---|---|---|---|
| developer of an online shop | right | right | old |
| owner of a booking service | left | left | old |
| UI/UX designer | right | right | old |
| information designer | right | right | old |
| site reliability engineer | left | left | old |
| accessibility expert | right | right | old |
| writer, Korean and English | left | left | old |
| tester | left | left | old |

Nobody was replaced or asked twice, and nobody opened anything outside the own packet. Nobody saw real motion, only six stills. What decided it: the time of the last check, and an opened place that tells something.

## Measured in the real program

| | `main` | `home` | Allowed |
|---|---|---|---|
| start, middle of five | 1276 ms | **1277 ms** | 1000 ms |
| processor share, first screen | 0 % | 0.3 % | 10 % of one core |
| processor share, demo | 1.2 % | 3.1 % | 10 % |
| the same, paused in trouble | | mostly 1 to 7 %, once 13 % | 10 % |
| dots | | 24 times a second | 24 |
| everything else, also while something opens | | 165 times a second, longest gap 8 ms | 60 |
| from a press to the picture | | 0.2 to 18 ms | 50 ms |
| hidden, or less motion | | nothing moves, 0 % | nothing |

**The start misses must-keep point 2 and promise 19, and does not stop the piece.** `main` misses it by the same time, `home` does not touch the start animation (0.9 s of it), and by the rules such a point counts only for the piece that is meant to repair it. No piece is.

## Must-keep points

| | |
|---|---|
| 1 | yes. All eight jobs are green, no test gone or skipped. No error in the console of the real program or in any demo scene |
| 2 | the start no, see above; the rest yes |
| 3 | yes. The window sends nothing by itself, and no account can be connected |
| 4 | yes. Promise 25 too: only a clear verdict gives a tick (`placeState.ts`), and with Functions not judged yet the answer says "5 of 6" |
| 5, 6 | yes. The text for an AI asks for causes, can be read first, and nothing leaves the app |
| 7, 8, 9, 10 | yes |
| 11 | **no**, see above |
| 12, 13 | yes |

Compared with the drawing, everything else that differs is named.

## Take along now

- The program grows by 4.2 MB, almost all of it the pictures of the map. The submission should name it.

## Can wait

Named by the jurors and looked at in the pictures by the verifier. In brackets how many of the eight.

- **Offline** (8): "16 can't be checked" does not say of what. It counts checks, while the map shows six places. The strip speaks of 2 places in Vercel: true for 7:05 PM, but it reads as if Vercel were at fault.
- **Open tables** (8): the strip writes out the lesser warning and puts the critical one behind "1 earlier event", though there is room. The answer is crowded, its explanation small.
- **Opened place** (8): it repeats the answer, so that "Requests in" begins at the faded edge.
- **The dot** (8) is tiny and has almost the colour of its arrow. The dot of the long shared road never moves, and that road has no number (6).
- **Smallest window** (7): the chart is gone, and "More" does not say what it hides.
- **13/min beside 124 in 10 minutes** (6): two periods, and the map does not say its own.
- Pale bars and small dark red text on salmon (4). "Before the deploy 0%" beside "They were rare before it" (2). "Functions: no problems" beside "6 database functions" (2).
- From the verifier: `ResizeObserver` reports an unfinished loop now and then when places are opened quickly. It does not reach the console.
- What verdict 1 put under "can wait".

## Where the owner's reference is still better

Without a vote; the jurors never saw it. One press on "login" or "payment" leaves only that path. The roads are strong lines with the arrow on them, quicker to follow. Response time and error rate of the whole service stand at the top on a calm day too. There is more air, and one can zoom. In the chosen picture the roads are carved into the ground; here they are flat and white.

## Not checked

People, real motion judged by anyone, a real screen reader, high contrast by the verifier, macOS. Nine places in the real program: no demo has them. The breaks on purpose: they can find nothing here.

Next time only the line above and its test are looked at, and GitHub.
