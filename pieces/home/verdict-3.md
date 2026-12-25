# home: verdict 3

**PASS** for commit `d01ca3de74f87e15ff0e6a414b1549744f2e0876` (submission 3).

By the rules only the repair, its test, the start and GitHub were looked at. The rest stands in verdicts 1 and 2: the review, the 13 must-keep points, the comparison with the drawing and with the owner's reference, and the jury, **8 of 8 for the new version**. Reviewer, jurors and verifier are AI (Claude Opus 5.6). No person has judged it.

## What was looked at

- **The period (must-keep point 11, promise 6): repaired.** In an opened place every number of a problem carries its own period: "13/min · 24% fail (over 10 minutes)". Read in the five scenes concerned, in both languages, at 1280×800 and 960×640: all right, and no line runs out of the panel. The test opens every place in every scene and compares number and period, also in the heading.
- **The start (must-keep point 2, promise 19): kept.** Measured in turn with `main` (`c68bee7`), release build:

| | `main` | `home` | Allowed |
|---|---|---|---|
| start, middle of five | 1258 ms | **766 ms** | 1000 ms |
| the four from the second start on | 1247 to 1259 | 747 to 772 | 1000 ms |

- **GitHub:** all eight jobs are green for this commit ([run](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51797010674)). Against `main` no test file is gone and no test is newly skipped.
- **The difference:** nothing came in besides the two repairs and what `main` already had.

With this, all 13 must-keep points hold.

## Can wait

- **The processor share in the demo** was 6.8 % this time, 3.1 % in verdict 2, and single readings reached 13 %. The middle stays under the 10 % allowed, but not by much. `main` has no moving map and takes about 1 %. The motion itself was not changed.
- Everything under "can wait" in verdicts 1 and 2. What the jurors named most: offline, "16 can't be checked" does not say of what; with open tables the strip hides the critical event behind "1 earlier event"; the moving dot is hard to see.

## Not checked

- How the shorter start looks. No juror saw a start, and nobody saw real motion.
- People, a real screen reader, macOS, and nine places in the real program.
- The breaks on purpose. They can find nothing here.
