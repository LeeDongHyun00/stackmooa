# connect-screens: verdict 1

**SENT BACK** for `12b458cb3e8d61bf33d5984075ab66c83e3bd48a`, without a jury. By the coordinator's word (`log.md`) this does not count as one of the three failed tries.

Judged by an AI (Claude Opus 5.6), with one reviewer of the same model who worked alone. No person looked at it. "Tried" means in a browser, with the whole app of this commit and a made-up Rust side.

## Why it goes back

**The steps for the key of Supabase do not match the real page**, which could be seen only after the submission. Who follows them does not get a key with the 11 permissions:

- The page first asks for the kind of access. The drawing doesn't show that choice, and the one the page recommends ("Project") does not offer all 11. It has to be "Organization".
- The page has a preset called "Read-only". It gives 42 permissions, among them reading secrets, and lacks one of ours. "Set all 11 to Read only" sounds like it.
- The permissions stand in five folded groups, in another order. The last step names the number of permissions, and nothing can be changed afterwards.

## What else has to be right in submission 2

A jury would not have found these. Largest first.

1. **The own map can stand still and go on saying "Things look fine right now".** `LiveHome.tsx` asks for the pictures without knowing which one is due. Tried: the second of four pictures gets lost on its way, as `useHome.ts` itself describes. The later ones never appear, nothing asks again, and the notice about an old picture can't appear at all. If the number has to come from Rust, write here what `home-rust` has to send.
2. **A first picture that takes longer than 7.5 seconds never comes** (`useHome.ts`). Tried with 12 seconds: "Your map can't be shown yet. Something went wrong inside the app", and it stays so when the picture arrives. There is no button to try again. The page before it says that the map appears when values come in.
3. **A provider without a project is left out in silence** (promises 5 and 9; `PickPage.tsx`). Tried: both keys saved, Supabase's sees no project, its list was read to the end. The page asks "Watch this project?", shows Vercel alone, and never says that Supabase will not be watched.
4. **An old refusal stands there while a new token is being asked about** (promise 4; `useKey.ts`, `ask` keeps `check`). Tried: "Asking Vercel" and "Vercel doesn't accept this token" at the same time.
5. **"This token can't see any project" is said although the list was not read to its end** (promise 5; `AnswerPage.tsx`, `projectsIn`, with no projects and `allProjects: false`; read). It sends somebody off to make a new token that is not needed.
6. **A removal that failed gives only a reason** (promise 8; `Connections.tsx`, `Sure`). Tried: "The system's secure storage isn't available". Not said: that it was not removed, and when removing everything, that one token may be gone already and the records are still there.

## What holds

- GitHub: run 52112476050 for this commit, all jobs green.
- The whole way with the keyboard alone, at 1280×800 and 960×640: the focus begins at the top of every page, and comes back after the question and the list.
- The token goes to Rust once per check. Afterwards it was nowhere in the page, its fields or its storage (tried).
- All 26 states in both languages, light and dark, at both sizes: nothing sticks out, the buttons are in sight, no error in the console.

## Can wait, cheap ones first

1. "Remove the service and its history" does not say that the tokens stay valid at the providers. The question for a single token does.
2. Closing "What can be seen now" or "What this app doesn't see" closes the settings too, and the focus is lost (tried). `Sure` stops the event, `Drawer` doesn't.
3. If the browser can't be opened, the message with the address lies below the visible part, also at 1280×800 (tried). Only its upper edge can be seen.
4. At 960×640 the box about the Vercel token is cut off in its title, while "Open Vercel" is in sight (tried).
5. "To try again, paste it once more" also stands where the same token can't help: a missing permission, the key of another service.
6. A past day under "Another day" answers "Pick one", although one was picked.
7. If the vault can't be used, nothing says what to do. "Your token works" stands above it, with the button to save.
8. Who has both keys can't choose to watch only one of them.
9. The end of a token can't be entered later, only with a new token.
10. If the list can't be read after a removal, the removed token is still shown as connected (read).

## Not checked

Understanding (no jury), the finished app's own window, a real screen reader, a real provider.
