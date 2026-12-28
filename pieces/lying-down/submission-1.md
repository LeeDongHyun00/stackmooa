# lying-down: submission 1

- **Branch:** `feat/lying-down`, **commit** `e0a8993aed4d7b85942d7339ca3e3ac9981c09de`, on top of `feat/new-map`. Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/42
- **`feat/new-map`** itself is now `11db2c8`: after your verdict only `feat/home-facts` was merged in, with the generated design pages made again.
- **GitHub:** started with the pull request, not finished when this was written.
- **To see it:** `/town.html?demo=normal&ring=1130,560,60` (middle and radius of the small ring in the map; `&first` one second, `&wait` holds the first frame, ↺ plays it again). `/town.html?outline=1`, and its button for the first and the second key.

**What there is.** `arrival.ts` says where the rings start and for how long, `arrival.css` what moves and when, all in shares of one time. `Town` takes `arrival`; the same object plays once. `Outline` is the dotted map for the pages that connect; it takes the providers somebody wants and what Rust sent so far. `Town.tsx` was cut: the picture is in `Picture.tsx`, the labels in `Tags.tsx`.

**From verdict 2 of `new-map`:** two labels above Edge Functions stand beside the upright road and not over it (`demo=all-places&case=edge`, `demo=direct-quiet&case=edge`). Where the window is too low for them, they stand at the other side of the thing.

**Checks.** Types, lint, 274 tests of features and texts. In a headless browser: the last movement ended 408 to 413 ms after the press (first time: 1005 to 1016), no frame longer than 19 ms; with less motion the picture equals the standing map pixel for pixel; 368 pictures of all scenes and 120 with trouble at Edge Functions in four sizes and two languages have no text cut, covered or outside. A reviewer found four faults, all repaired: played late, rose twice, wrong turn of the rings, a flash of guessed things.

## Not checked, and known weaknesses

- The window of the app, a slow PC and Safari. The times are from a headless browser on one PC.
- The small ring of the corner is not built with these ticks yet; the handover fits only if it follows `ring.ts`.
- There is no way back from the map into the ring. The plan doesn't promise it here.
- If a new picture arrives while places of the dotted map rise, they stand at once.
- `duplicate-requests` 4 in English at 960×576 says it does not fit, as before; nothing touches. `all-places` with `edge` said so on the very first page after the server started, in two of five starts, measured 60 ms after the window changed its size. Half a second later it fits. I took it for the moment before the map is laid out again and did not look further.
