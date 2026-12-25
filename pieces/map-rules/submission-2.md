# map-rules, with demo-data in it: submission 2

- **Branch:** `feat/map-rules`, **commit** `2cd2393b075c44ce7e85b6ff343463eb391e9ac7`, one commit on top of submission 1. `main` (`e2d590e`) is in it. Pull request 11.
- **GitHub:** [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51767327681), [mutants](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51767327442). Both still running when this was written. The mutants run of submission 1 was cancelled so that this one can begin.
- **On the PC:** 65 map tests, 208 scenes, 62 selftests, `validate.ts`, type check, lint: passed. The new and changed mistakes in the code of these four points: all caught.

Only the four points that stopped the piece were repaired.

| Point | Now | Test in `map.test.ts` | Mistake that is caught |
|---|---|---|---|
| 1. Realtime turns everybody away | Refused requests of realtime are counted. The place is `unknown` with "240 of 240 requests refused", and the card counts only the connections that were let in | "realtime that turns everybody away is not fine and was not opened" | "refused openings of realtime are left out", "whoever realtime turned away counts as an opening" |
| 2. Flutter blamed on the functions | The table and the query know `framework=flutter`, `supabase-flutter/`, `supabase-kt/`, `platform=Android` and `platform=iOS`. A Flutter app in a browser is a browser | "the libraries for phones are known by their labels" (runs the lines of the query in their order) | "Flutter is nobody" |
| 3. Storage `ok` while its log can't be read | The main item of storage and realtime is SB-4, the log their numbers come from. Without it they are `unknown` at once | "storage and realtime can't be checked when their log can't be read, ..." | "storage is fine while its log can't be read" |
| 4. A check erases a user's failure | A failure is taken only from the step the request was taken from. A check has a fourth answer, `none`: the app gave up waiting. Then no failure is taken, because nobody knows whose it was | "a failure stays with the users unless ...", "a user who fails every other minute is seen ..." (30 requests, 30 failures) | "a failure is taken without knowing whose it was" |

**What changes elsewhere:** no demo. In the map fixtures every Supabase place `realtime` has one more series (`http.client_errors`), and in `logs-unread` storage goes from `ok` to `unknown`. `01-architecture.md` and `02-data-format.md` say the same as the code.

## Not checked, and known weaknesses

- The labels were read in the public code of the libraries as it is today, not in older versions and not in a real log. `supabase-kt` counts as a phone also where it runs on a server or desktop; it can't run in the functions of Vercel or Supabase, so these are never blamed for it.
- If the app gave up on a check and the log has a failure in that same step, a user gets it. One too many is shown, none is hidden.
- The app's job on GitHub failed in submission 1 at a test of the vault, which `vault-leftovers` repairs. It can fail here again until that piece is in `main`.
- The points under "Can wait" go along with `home-data`, not here.
