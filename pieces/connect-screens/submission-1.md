# connect-screens: submission 1

- **Piece:** `connect-screens`. Builder: connect. Risk: visible.
- **Branch:** `feat/connect-screens`, **commit** `12b458cb3e8d61bf33d5984075ab66c83e3bd48a`. It stands on `connect-keys` (`8b7d325`); only the last commit is new.
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/24
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52112476050

## What is different, and how to see it

About 1,200 changed lines of program, in `src/features/connect/` with small changes in `src/screens/`. The first screen now offers connecting first and the demo second. From there: what it takes, making each token, pasting, the answer, the project, "it only watches while it is on", the own map. The settings have a part about the connections.

Every page can be opened without an account, after `npm run dev`: `/preview.html?connect=<state>&locale=ko|en&theme=light|dark&bar=off`. In the order of the way: `start`, `make-vercel`, `paste`, `answer-vercel`, `make-supabase`, `paste`, `answer-missing`, `pick`, `before`. All states are in `src/features/connect/states.tsx`. The settings and the map that waits have no such address; the tests show them.

## Promises

Tests are in `src/features/connect/Connect.test.tsx` (C), `pages.test.tsx` (P) and `scripts/screen/screen.test.ts` (S).

| Promise | Test |
|---|---|
| 1 | C: "the token goes to Rust once and stays nowhere in the window" |
| 2 | P: "a Vercel token is not made before it was said that it can do more" |
| 3 | P: "missing and could not be checked are two things, each with what it means" |
| 4 | P: "different troubles have different words, and none but a refusal blames the token" |
| 5 | P: "what fits is chosen already, but somebody says yes", "an empty list and an unread one are not the same" |
| 6 | C: "two tokens, one question at a time, and then the own map", "what the app doesn't see can be read before the map…" |
| 7 | C: "without a picture nothing is called fine" |
| 8 | C: "nothing is removed before it was said what is lost", "a removal that has begun can't be waved away, and what went wrong is said" |
| 9 | C: "the settings show when a token runs out…", "a token without a project says that nothing is watched…", "a token that shows nothing any more can be replaced before there is a service" |
| 10 | C: "the keyboard has a place after a token was removed…"; S: "on every page of connecting nothing is wider than its place, and the buttons are in sight" (light only) |

## Not checked

- No real provider, and not in the finished app's own window.
- The words on the providers' pages that their documentation does not state: the names of some fields and buttons. Our drawing uses general words there. Somebody who makes a token should compare: on Vercel the field for the name and the choices for the expiration; on Supabase the button that creates the token, the field for the name, and whether 7 days are still the default.
- No real screen reader.

## Known weaknesses

- Until judge's function for the picture exists, the own map says after connecting that it can't be shown yet.
- A made-up day for the end of a token can't be recognised. The day the person chooses is what the app goes by.
- At 960×640 the longest answers scroll. The buttons stay in sight.
