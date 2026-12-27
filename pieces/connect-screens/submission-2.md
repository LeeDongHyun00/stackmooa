# connect-screens: submission 2

- **Piece:** `connect-screens`. Builder: connect. Risk: visible.
- **Branch:** `feat/connect-screens`, **commit** `6e8819b7bab699bf0d4047155e4a837245a9116b`. It stands on the repaired `connect-keys` (`9c55e46`).
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/24
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52120846807. Still running when this was written.

## What changed since submission 1

- **The guide to the Supabase token** follows the real page: "Organization" instead of "Project", the 11 permissions one by one in the order and the groups of the page, that the token can then read all projects of the organization, a warning not to take the preset "Read-only", and the line "Read on 11 capabilities, across 1 organization." to compare before the last button.
- **The guide to the Vercel token** opens the right page (`/account/settings/tokens`) and uses the words that stand there.
- The answer about a missing permission says that a token can't be changed later, so a new one is needed.
- A token that no longer works, and a check where nobody answered, have the words of the repaired `connect-keys`.

Points 1 to 6 of verdict 1:

| Point | Now | Test |
|---|---|---|
| 1. The own map could stand still | The window asks again every 15 seconds. Whoever asks gets the newest picture, so a lost one is made up for. If not even that comes, it says that the picture may be old. Nothing is needed from Rust. | `useHome.test.ts`: "a picture that got lost comes with the next question…" |
| 2. A late first picture never came | It never gives up. The page says that the app keeps asking. | `useHome.test.ts`: "the first picture may take as long as it wants" |
| 3. A provider without a project was left out in silence | The page says that this token sees no project and that this provider will not be watched. | P: "a provider whose token sees no project is not left out in silence" |
| 4. An old refusal stood there | It goes when the next token is sent. | C: "the no to one token is gone while the next one is asked about" |
| 5. "Can't see any project" for an unread list | "What this token can see is not known yet." | P: "a list that was not read to its end is not an empty one" |
| 6. A failed removal gave only a reason | It says that the removal is not finished, that a token may be gone already and, for everything, that the records are still there. | C: "a token that was not removed is not called removed", "a removal that has begun can't be waved away…" |

From "can wait": 1, 2, 3, 5, 6 and 10 are done. From verdict 2 of `connect-keys`: if nobody knows whether there is internet, the title no longer says that the provider did not answer (P: "different troubles have different words…").

Tests for the guide: P: "all 11 permissions are there in the order of the page, and what is easily missed stands out", "the choices on the page of Supabase that open too much or too little are named", "the drawing of Vercel has the words of its page".

## What is different from `main`, and how to see it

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
- The words of the guide were compared with the real pages in English on 2026-12-27, up to the last button. Nobody has seen the page after it, where the token is copied.
- No real screen reader.

## Known weaknesses

- With "Organization" the Supabase token can read all projects of that organization, not only the one that is watched. All 11 permissions can't be had otherwise. The app says so in step 2.
- Until judge's function for the picture exists, the own map says after connecting that it can't be shown yet.
- A made-up day for the end of a token can't be recognised. The day the person chooses is what the app goes by.
- At 960×640 the longest answers scroll. The buttons stay in sight.
