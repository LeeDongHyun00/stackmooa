# home: submission 3

- **Branch:** `feat/home`, **commit** `d01ca3de74f87e15ff0e6a414b1549744f2e0876`. [Pull request 20](https://github.com/LeeDongHyun00/stackmooa/pull/20). The repair is `917fc16`; the commit on top takes in `main` (`c68bee7`), without a conflict.
- **GitHub**, just begun when this was written: [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51797010674), [breaks on purpose](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51797010718) (still by the old list).

## What is different

**1. The line that stopped it: a number under the wrong period.** In an opened place, every number that belongs to a problem now carries the problem's own period: "13/min · 24% fail (over 10 minutes)" under "Values from the last 5 minutes". The words on the map stay short, as before.

- **Where:** `roads.ts` (`trouble`), read by `Roads` in `PlaceSheet.tsx`.
- **Test:** `Home.test.tsx`, "gives every number of a road, in an opened place, the period it was counted over". It opens every place in every scene and compares the numbers under "Requests in" and "Requests out", and the period in the heading. With the old line it fails in five scenes: the four of the verdict, and `duplicate-requests` 4.

**2. The start, from the second time on** (promise 19, must-keep point 2), asked for by the coordinator. The logo glides in 340 ms instead of 760, and the colour spreads in 400 instead of 900. The very first start is as before. Chapter 5 of `07-design.md` has the numbers, and `Splash.test.tsx` holds both lengths.

Nothing else went in.

## Checked on the PC

After taking `main` in: type check, lint, and the 195 tests of `src/screens` and `src/features/flow`. Three of the scenes looked at in a browser.

## Not checked

- **The time of the start is not measured, only calculated:** 1277 ms less 500 is about 780. Please measure it in the release build.
- Nobody has judged how the shorter movement looks.

## Named, as the verdict asks

- **The program grows by 4.2 MB** (the verdict's number), almost all of it the pictures of the map.

## Known weaknesses

- With the period, the line of a road can take two lines in the panel (`duplicate-requests` 3 in Korean, `traffic-surge` 3 in English).
- `docs/stage2/README.md` says a window opened again shows no start animation because it would take 1.2 seconds. That was measured with the old length. The decision stands for its other reason, in chapter 5: it is no new start.
- Everything under "can wait" in verdicts 1 and 2 is still open.
