# new-map: verdict 1

**FAIL** for commit `adc1db6814a459e10b6e5355435f69834eee2b89`.

Judged by AI (Claude Opus 5.6): one reviewer, alone, and the verifier's own tries on `/town.html`. "Seen" means the verifier made it happen, with demo pictures that were changed. "Read" means found in the code. GitHub was still running and decides nothing here.

## What stopped it

1. **A failure on a road that two share is told of the wrong one.** It blames the wrong one and calls the failing one fine. `roads.json` has roads from the server functions and from Edge Functions to Auth and Storage; no demo and no map fixture has one.
   - Seen: "Functions → Auth" fails 40 of 100, "Users → Auth" is fine, in the order of `roads.json`. The cross and "40% fail" stand on the last piece in front of Auth. Pointed at or pressed, the cross says and opens "Users → Auth, Failed: 0%". With the users' road failing and the other one listed later it is the reverse.
   - Seen: whichever of the two fails, the picture is the same. If both fail there is one cross and one number, and nothing says that there are two.
   - Why: both have their hit area on that piece (`Town.tsx`, `sign ?? own`), and the later one lies on top. `piecesOf` gives the sign to the first one in trouble.
   - Needed: what the sign shows and what it opens is the same road, and one can see whose requests fail. A fixture with these roads, and a test that asks what lies under each sign.
2. **While the first values come, the map is black.** Must-keep points 9 and 13. `starting` is a sixth tone of the headline (`TONES`), and Rust sends it. `town.css` and the check of the colours know five. Seen: no roads and no ground, black provider fields, dark names on black. It is the first picture that somebody with a new connection gets.

## What holds

Seen on 360 pages (all demos and map fixtures, both languages, 960×576, 960×640, 1260×660, 1280×800, light and dark in turn), beside headline and five rows:

- No name cut, no scrollbar, no text on another, no text below 16 px, no button below 44 px, no missing picture, no error in the console. Only `duplicate-requests` 4 in English at 960×576 says that it doesn't fit, as the builder wrote. Nothing overlaps there.
- Every place, road and provider can be reached by keyboard, shows where it is and has a name with its values. Enter opens a road.
- Nothing moves at first. A new minute draws its ticks once and the arrows run once; after 1.5 seconds all is still. With less motion nothing moves at all.
- Not read, nobody came and not counted look different. What may not exist is transparent and dotted.

## To do before `new-home`

- **An uncounted road without a piece of its own shows nothing.** Seen: "Functions → Auth" can't be counted, "Users → Auth" can: only the users' arrows are there, no "?". The builder named this for Edge Functions to the Data API; it holds for all of these roads.
- **"We can't tell if any of them failed" is cut** at 960 px for Auth, Storage and the Data API: by 11 to 49 px in Korean, by 33 px in English for the first two. It is the only place that says so. Seen. A screen reader never hears it: it is not in the name of the button.
- **When only the functions' requests to the Data API fail,** the last piece is painted too, though the users go there as well. Seen.
- **The ring compares with the usual even if `isAsUsual` is false.** The contract allows that only if it is true. Read.
- **"Requests here aren't counted by the minute"** is also said of a place that is counted but had no hour yet. Read.
- A place that can't be read now but has an hour says only "The last hour" when pointed at. Read.
- The arrows also run on roads that nobody used. Seen in `few-requests`.
- With several roads in trouble on one piece the later paint covers the first, so a cross can stand on yellow: 1.96:1 in the dark. Read and calculated by the reviewer.

## Can wait

- The plan is tested without the 30 px that the line for "?" takes. The demos and fixtures fit with it; the reviewer calculated other sets of places that don't.
- A failed share below 5 % is not in the ring, and pointing doesn't tell it either.
- A name with a mark and the dot for something to do needs 7 px more than are kept for it.

## Not checked

The window of the app, a screen reader, high contrast, a real service. No jury: nothing calls the map yet.
