# new-map: submission 1

- **Branch:** `feat/new-map`, **commit** `adc1db6814a459e10b6e5355435f69834eee2b89`. Contains `main` (`ee2c522`) and stands on `feat/home-facts` (`46cdf96`), which has to be merged first.
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/38. GitHub: https://github.com/LeeDongHyun00/stackmooa/actions/runs/52260674888, not finished when this was written.

## What is different, and how to see it

The new map on a page of its own: `npm run dev`, then `/town.html?demo=normal&step=1&locale=en&theme=dark`. The button at the foot goes to the next step. Nothing in the app shows it yet. About 1,050 lines without tests, 98 pictures, the colours in `tokens.json`.

## Promises

| Promise | Proof |
|---|---|
| 1 fits | `plan.test.ts` over all scenes. And 360 pictures measured in a headless browser with the script of the builder: no overlap, cut, scrollbar, text under 16 px or button under 44 px. The same script found the faults of a page broken on purpose |
| 2, 3 | `Town.test.tsx`: "only the road that fails…", "a road in trouble is marked wherever it runs", "under a place stands only its name", "a place that may not exist…" |
| 4 | `ring.test.ts`: "nobody came, not read yet and never read…", "three requests in an hour…", "the only request of a minute is seen to fail". `Town.test.tsx`: "a place that can't be read and has no hour…" |
| 5 | `Town.test.tsx`: "nothing at first, then each new minute once, then nothing" |
| 6 | `Town.test.tsx`: "every place, road and provider is a button…", "a road opens with Enter…" |
| 7 | `node scripts/stage1/build-design.ts` stops when a pair is too weak |
| 8 | `Town.test.tsx`: "every kind of place has a picture…" |

One reviewer read it; nine findings, eight repaired. The ninth in part: see the second weakness.

## Not checked, and known weaknesses

- Not seen in the app's own window, nor tried with a screen reader. Motion was seen in still pictures and in the tests, not as a film.
- Edge functions right beside the street share their piece of road with the users' requests. The road on to the Data API has no "?" of its own there; pointing at it and its spoken name say so. Trouble on it is always marked.
- `duplicate-requests` step 4 in English at 960×576: the words are 289 px high and leave less margin than the plan asks for. Nothing touches.
- Failures that weren't read are said only when the ring is pointed at, not in the ring.
- A very quiet service can get the headline "too few requests" above a calm picture. The words belong to another piece.
- The small ring in the corner has to follow the same rule for ticks as `ring.ts`.
