# new-map: submission 2

- **Branch:** `feat/new-map`, **commit** `eecfa9b9e254df51a18125464ce39f7fc92f3582`, on `feat/home-facts` (`46cdf96`). Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/38
- **GitHub:** no run had appeared when this was written, not finished when this was written.
- **To see it:** `/town.html?demo=normal&case=functions`. Cases (`src/features/town/cases.ts`): `shared`, `functions`, `users`, `both`, `two`, `data`, `uncounted`, `edge`, `starting`; `edge` with `demo=all-places`.

## What stopped it

1. **Shared roads.** Each sender has pieces of its own now. The server functions have the way up behind them, the edge functions the piece beside them, the users the last piece before a place. A sign, its colour and its hit area belong to one road, and a piece that others use too is never painted. Where two roads of one sender are in trouble, each has a label with the place it leads to, and the label opens it.
   Tests in `Town.test.tsx`, "roads that share their way": "whose requests fail can be seen, and is what opens", "under each sign lies the road it speaks of, and no other" (every case on two services).
2. **The first values.** `starting` has the white ground of a change, and no "?" while nothing was read yet. Test: "every tone that a headline can have has its colours", over `TONES`.

## The other points

Done: an uncounted road has its "?" and comes before a counted one on the same piece; the long sentence breaks into lines and is in the name of the button; only the own piece is painted; `isAsUsual` is respected; "there is no count by the minute for this place" is true of both kinds; a place that can't be read says so when pointed at; arrows rest where nobody came; the plan is tested with the line for "?"; names keep room for the dot.
Found on the way: a failure on the road from the users to Edge Functions had no cross. It has one now.

Checks: types, lint, 39 tests of the map. 360 pictures as before and 216 of the new cases measured in a headless browser: no text on another, cut or below 16 px, no button below 44 px.

## Not checked, and known weaknesses

- Where several roads of one sender are fine, only one of them answers the pointer. The keyboard reaches all.
- Two labels above Edge Functions can lie over the upright road beside them; both can be read.
- A failed share below 5 % is still not told by the ring.
- `duplicate-requests` 4 in English at 960×576 is as before.
- Not seen in the window of the app or with a screen reader.
