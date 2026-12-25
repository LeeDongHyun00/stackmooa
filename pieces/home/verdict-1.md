# home: verdict 1

**FAIL** for commit `1808b48f8c14a217e690eb4bcd88d607c56bf4b8` (submission 1). Points 1 to 3 stop it. **No jury was called and nothing was timed**: both come once the checks and the review are through.

The reviewer is an AI agent (Claude Opus 5.6), and so is the verifier. Every point below was made to happen by the verifier, except where it says otherwise.

## What stopped it

**1. Three jobs on GitHub are red** ([run](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51785661289)), must-keep point 1. There are four causes.

- **"화면 재기", a real fault: the count of hidden events is lost when animations are off**, in the settings or in Windows. In English at 960 and 1000 px the newest event takes the whole line, and "1 earlier event" is pushed out of sight, partly or completely. GitHub names five more scenes besides `duplicate-requests` 4, which is hit worst. On this PC the line then stands at `data-tight="false"` although the words do not fit. With motion on it did not happen here at 960 and 1100 px. Breaks promises 16, 18 and 27.
- **"화면 재기", the dots:** the test finds 0 of 8. Probably GitHub's Windows has animations off, so the test has to switch motion on itself. Not proved. The test for the boxes should run with motion on and off.
- **"장면":** the two AI buttons are now "AI에게 물어보기" and "AI용으로 복사". `home-data.test.ts:270` still asks for the names that passed with `home-data`. The drawing has the short ones. Decide on one, and say so in the submission.
- **"앱":** `answer.test.ts:52` expects 3:01 PM and gets 6:01 AM, because GitHub's PC has another time zone. Only the test is wrong.

**2. The chart of database errors is empty exactly when there are errors, and the console shows errors.** `duplicate-requests` 4 or 5, open Database or Data API: "8" beside an empty chart, and "`<rect>` attribute x: Expected length, Infinity" in the console. `PlaceSheet.tsx`, `TrendLine`: without a trend of requests of the same length, `values` is `[]`, and `Bars` divides by 0. Must-keep point 1, promises 23 and 37. The browser test opens this very place and stays green, because it does not listen to `Log.entryAdded`. It should.

**3. What could not be read, or fails, looks fine in two places.** Must-keep point 4.

- **Charts of errors in an opened place:** a minute whose requests were read but whose errors were not is drawn as a clean bar. `chart.ts` avoids this for the large chart, `TrendLine` does not.
- **The road to Realtime** (`roads.ts`, `signOf` and `label`): `lasting` is asked before everything else. Tried with `all-places` and a changed road. Not read: the open line stays, its dot moves, and the words are "Stays open". Failing: the same, with no word on the map. Everything offline: the dot still moves on the grey road. No demo has Realtime, but the engine sends all of these (`flow.ts`).

## Take along now

They would not stop the piece alone, but it comes back anyway, and jurors would see some of them.

- **"Timeouts 13" lies on the gear of Functions**: `duplicate-requests` 4, English, 1280×800, with a place opened. `measure.ts` compares words only with words, not with things. Promise 2.
- **Half an hour is called an hour:** with `failures: null` and 30 unread minutes, `hourContent` says "Data API requests · over 1 hour: 544", where the full hour has 1,070. `answer.ts:161` leaves before it asks how much was read, and both usually come from the same missed reading.
- **An open AI text changes to another problem** when a graver one arrives, without a word, and "Copied" stays (`Band.tsx`: `Actions` has no `key`). Read, not tried. Better keep the text on the problem it was opened for.
- **Name these differences from the drawing** in the next submission; the rules call an unnamed one a "no". "Failed" instead of "Server errors" beside the chart. The AI buttons and two links in the opened place. With a place opened, Auth stands 44 px, Functions 37 px and Site 21 px further right, which is more than "a little".

## Can wait

From the review, read by the verifier in the code or taken over as named, not tried:

- A value of 0 and an unread one both draw nothing in the small charts, and the note calls every gap unread.
- Details that never answer stay without a note. One place that hangs holds back the others in the answer's chart.
- One period stands over all roads in the table and in "Requests in", although each road may have its own. Without a flow the window takes 300 seconds.
- The focus can stay on something that has become hidden, for example an event pushed out of the strip.
- Of several pieces of evidence only the first is shown. The panel with all problems is empty once they end. The time the app was off counts as seen when the panel closes, even if it was not scrolled to.
- A provider's mark does not say how grave its problem is.

Not a fault: the tick in `lost-connection` 4. The sentence speaks of now, all six places are read again, and the missing 16 minutes stand beside it.

## Compared with the drawing

All scenes of promise 1, both languages and themes, 1280×800, measured. With nothing opened, every place and name stands within 4 px, with the same pictures and the same signs. The roads' numbers stand in the same spots. What else differs is named in the submission, comes from the data, or is listed above.

## Not checked

- The jury, start time, processor share, time from a press to the picture, and the slower start of the trial.
- The must-keep points one by one; that belongs to the passing round, with the comparison to the owner's reference.
- The breaks on purpose were still running.
- High contrast, a real screen reader, the real app window, macOS.

Next time only the points under 1 to 3, what was taken along, and GitHub are looked at. Then come the jury and the measuring.
