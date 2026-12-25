# home: submission 1

- **Branch:** `feat/home`, **commit** `cab4a61579d696c339b319f89f8c16c8f2eb2c6a`, two commits on `main` at `844d259` (with `player` and `home-data`). [Pull request 20](https://github.com/LeeDongHyun00/stackmooa/pull/20).
- **GitHub**, just begun when this was written: [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51787935781), [mutants](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51787935909). CI has a new job, "화면 재기": it measures every scene in Edge.
- **The first commit, `1808b48`, was red on GitHub.** One fault was in the screen: with animations switched off, the count of earlier events lay on the next button. The rest were tests: one expected Korean time, one the older names of the AI buttons, one moving dots on a computer without animations. All repaired in the second commit. The browser test now also runs with less motion, and with two-digit hours.
- **On the PC:** window tests with coverage (96 %), browser test, type check, lint, `validate.ts`, selftests, 28 demo tests in Rust, clippy: passed.
- **To look at it:** `npx vite`, then `/preview.html?demo=deploy-regression&step=4&locale=ko&theme=light&bar=play`. `bar=play` is the app with its play bar, `bar=off` without. The answers of commands are stand-ins there; in the app they come from Rust.

## What proves the promises that matter most

| Promise | Test |
|---|---|
| 5, 8, 25: no truth of its own, no tick without a verdict | `Home.test.tsx` "every scene", both languages; `placeState.test.ts` |
| 7: "OK" | `placeState.test.ts`, every combination |
| 6: one number | `Home.test.tsx` "the value of a problem is the same ..." |
| 12, 13, 15, 40: keyboard, new picture, vanished place | `Home.test.tsx` "with the keyboard alone", "a new picture"; `screen.test.ts` with real keys |
| 14: read out once | `Home.test.tsx` "is read out only when ..." |
| 2, 30, 31: map and words | `map.test.ts`, every scene and test map in five sizes, by calculated letter widths |
| 16, 18, 26 to 29: cut, covered, counted, fade | `screen.test.ts`: all scenes, two languages, 960×640, 1100×700, 1280×800, 2560×1440, with and without the bar, light theme; the last step of each scene with everything opened |
| 16: 200 % | `screen.test.ts`, a window of 640×400 |
| 34: dots | `screen.test.ts`, six pictures of three scenes |

**Measured by hand** in headless Edge, not kept as tests. Moving dots: 3 to 9 % of one core for all browser processes, 2.4 % or less with reduced motion. From a press to the picture, finished build of the preview: 5 to 47 ms, once 53 ms (eight places, the first opening). After that the layout was made about twice as fast; the time was not measured again. High contrast and the finished build under nearly the security rules of the app were looked at in a few pictures: no error except a missing favicon of the preview.

## Different from the drawing

- **English on the map is "13/min", not "13 per min".** In small windows the words were torn apart by their road.
- The AI buttons are called as in the drawing ("AI에게 물어보기", "AI용으로 복사"), so the test of `home-data` for their names was changed. Line 16 of its promises still holds.
- In maps narrower than about 1,130 px the places move a little sideways, and the ground of Vercel begins about 10 px further right. Otherwise words cross its edge (promises 30, 31, 35, 38).
- The way things grow while the scene changes is left out. The new picture simply stands there.
- An opened place has more words than in the drawing: the roads with their numbers, what is watched, and when each value was read.
- With eight or more places the map scrolls in small windows. The drawing dropped numbers instead.
- In `deploy-regression` and `traffic-surge` the headline is the one the merged rules choose.
- The points 1 to 16 of the verdict on the drawing are promises 25 to 39.

## Known weaknesses

- **Promise 21 was missed once by 3 ms** (above). Please measure it.
- Beside an opened place at 1280×800, "Count unknown" can stand on both sides of its road (`lost-connection` in English). In two test maps a label comes within a few px of a thing or a road when the window is small. No demo scene does that in the sizes of the test.
- Test maps with many rows need to be scrolled at 960×640 with the bar. The nine demos fit.
- With an open problem and something unread, the headline does not name the problem; its card stands beside it. This comes from the rules.
- The dark theme is only looked at, not measured. It has the same sizes.
- `usualPerMinute` is rounded, so a very quiet place shows "Usually 0/min".

## Not checked

- **The real app window with this screen**: only the preview. Start time and processor share there (19, 20) are yours to measure.
- That opening and moving is drawn 60 times a second (20).
- Whether every place stands within 4 px of the drawing (promise 1). No test keeps that; the pictures were compared by eye.
- macOS, a real screen reader, a PC without a graphics card.

## Changed outside the window's files

`src-tauri/src/demo/playing.rs`: one line for the new field `service` of `DemoState`, and one line in its test. The engine session was told.
