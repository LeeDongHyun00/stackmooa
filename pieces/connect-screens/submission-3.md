# connect-screens: submission 3

- **Piece:** `connect-screens`. Builder: connect. Risk: visible.
- **Branch:** `feat/connect-screens`, **commit** `4d597408c71dd53c51d96b54d60c2e16b16a4d7c`.
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/24
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52128103103. Still running when this was written.

## The point that stopped it

When no new picture comes, the map goes away. The page that takes its place is grey and says "How it is right now is not known", when somebody last looked, and which problems were there then. No band, no tick, no "fine".

- **Late** means: two questions in a row without an answer (about 45 seconds), or a picture older than 3 minutes, also if Rust answers but only repeats it, or sends one that was made long ago.
- **The time of the last check** is counted on from the picture, on the map too, in steps of 15 seconds. After a sleep, or when the window comes back, it is looked at right away.
- A screen reader hears that nothing is known, and what is known again.

Tests in `Connect.test.tsx`: "once no new picture comes, nothing in the window says that it is fine", "a problem that was there when it was last seen is still named". In `useHome.test.ts`: "a picture that got lost comes with the next question…", "a picture that Rust only repeats grows old…", "whoever wakes the PC or opens the window…", "a picture that was made long ago is old in the moment it comes…".

## From "can wait"

| Point | Now |
|---|---|
| 1 | Both warnings about the tokens stand above the steps, in sight at 960×640. |
| 2 | The exception stands apart: "그 밖의 DB 에러 알림. 중복, … 은 알려요". Also in the README of the app. |
| 3 | The vault, a missing "Projects", no project, a token of another provider and the limit each say what to do. |
| 4 | "Make a new token" is the main button if the token sees no project or may change anything, "Try again" if a list was not read to its end. |
| 5 | "The token itself has to be deleted on the page where you made it." |
| 6 | "Remove the connection and history from this app" |
| 7 | Supabase's step 1 says that the watching ends with the 7 days. No length is recommended. |
| 9 | "Windows credential store" everywhere |

Also new: one sentence under Vercel's list says which token shows a project that is missing there.

So pages of the way did change: `make-vercel` and `make-supabase` (order, one half sentence), `paste` (one sentence), `answer-empty`, `answer-legacy` and `pick-one-side` (main button), the list of Vercel.

## Not checked

- The page for a late picture has no address in the preview. It was looked at once in Korean at 960×640, light, with the problems of a demo; afterwards only the bullets of its list changed.
- As in submission 2: no real provider, no real screen reader, not the finished app's own window.

## Known weaknesses

- For up to 3 minutes a picture that is only repeated still counts. Rust has to make one at least once a minute; the piece that calls judge's function has to see to that.
- While the map is gone, what was open on it closes.
- A clock that is wrong by less than 2 minutes can't be told from age, so the time can be off by that much.
- Point 8 is for the piece that builds the notices.
