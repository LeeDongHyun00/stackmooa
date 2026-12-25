# home: submission 2

- **Branch:** `feat/home`, **commit** `31fc59a97e1d0f2e3835b134d0f362e6e64751c3`, four commits on `main` at `844d259`. [Pull request 20](https://github.com/LeeDongHyun00/stackmooa/pull/20).
- **GitHub**, just begun when this was written: [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51790843264), [mutants](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51790843320). CI of the second commit, `cab4a61`, was [green in all jobs](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51787935781).
- **On the PC:** 315 window tests (coverage 96 %), 5 browser tests, type check, lint, `validate.ts`, 28 demo tests in Rust: passed.

`submission-1.md` still holds for everything that is not named here.

## What stopped it

| Point | What was wrong and what is different | Test |
|---|---|---|
| 1, animations off | The strip took an event that was already shortened for its full width. It is loosened before it is measured, and measured again when the letters arrive. | `screen.test.ts`, every scene with and without less motion |
| 1, the dots | The test switches motion on itself. It passed on GitHub with `cab4a61`. | the same |
| 1, names of the AI buttons | Decided: the short ones of the drawing. The test of `home-data` asks for them now; line 16 of its promises still holds. The sentence that asking changes nothing was missing on the screen and now stands in the text for the AI. | `home-data.test.ts` |
| 1, time zone | Only the test was wrong. | run in two zones |
| 2, chart of database errors | Without requests beside them, errors have a scale of their own. | `Home.test.tsx` "errors of the database ..."; the browser test now hears `Log.entryAdded`. With the old code it reports "Infinity". |
| 3, charts in an opened place | A step whose failures were not read stays empty. | `Home.test.tsx`, the same test |
| 3, road to Realtime | Not read: a question mark, "Unknown", nothing moves. Failing: red road, crossed sign, "Some fail". All offline: no sign at all, and that holds for every road. | `map.test.ts` "a road that stays open" |

## Taken along

- **"Timeouts 13" on the gear:** a little more room between the two things, finer steps in the search for a free spot, and where none is free, words touch a road before they lie on a thing. `map.test.ts` now also looks at the maps beside an opened place and in low windows: there no word lies on a thing, a name, other words or the edge of a provider. `measure.ts` compares words with things.
- **Half an hour called an hour:** "544 requests in the 30 minutes we could check of the last hour" (new text `home.hour_requests_part`).
- **The text for an AI** stays with the problem it was opened for, also when that problem ends.
- **Refused requests** were drawn red in the opened place. They are normal answers and are grey now.
- **At 200 %** an opened place stood below the map, outside the window. It is scrolled into view (`screen.test.ts`). Found by an automatic review on GitHub, like the next one.
- **With more than ten events today** the button to the earlier ones could be cut (`fitToday.test.ts`).
- **A link to the dashboard** that cannot be opened says so.

## Different from the drawing, not named before

- Beside the chart it says "Failed" instead of "Server errors", because the chart also shows timeouts.
- The opened place has the two AI buttons and up to two links to official documents.
- **With a place opened, the things on the map stand further right than in the drawing**: by your measurement Auth 44 px, Functions 37 px and Site 21 px. This submission moves them by a few px more. The words of a road in trouble need that room.

## Known weaknesses that are left

- Beside an opened place and in the smallest window, words touch the edge of a road in `lost-connection` ("Count unknown", "Unknown", English) and in two test maps.
- In the smallest window with a place opened and the play bar, the photo of Storage comes close to the name of Auth. In the picture nothing is covered.
- The browser test opens things only in the last step of each scene, so "Timeouts 13" is kept by `map.test.ts` and not by the browser.
- The points under "Can wait" are untouched.
- The time from a press to the picture was not measured again.
