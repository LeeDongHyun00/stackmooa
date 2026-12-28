# lying-down: verdict 1

**PASS** for commit `e0a8993aed4d7b85942d7339ca3e3ac9981c09de`.

Judged by AI (Claude Opus 5.6): one reviewer who read the code, and the verifier, who played the movement on `/town.html`. The branch also carries `new-map` and `home-facts`. `home-facts` is not judged yet, so this one can go to `main` only after it.

GitHub: complete run [52279698919](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52279698919), green for this commit.

## What holds

- **The film.** Three scenes, light and dark, Korean and English, held at 0, 60, 120, 180, 240, 300 and 360 ms: one ring stands where the small one was, tips over and becomes the ring of its place; the others come out of it; plates, roads, things and words follow. The words at the top left stand from the start.
- **Held before the window is seen.** The waiting picture equals the first frame, pixel for pixel.
- **Afterwards** the picture equals the map without a movement, pixel for pixel, in all three scenes, for 400 ms and for one second. No mark and no animation is left.
- **The dotted map** with no key, one and both, in two sizes and two languages: only what was read is solid, and only it has a ring.
- No error or warning in the console. With less motion every animation is taken away (read in `base.css`, not played).

## To do before `new-home` shows it

Nothing in the app shows this yet. All of these end in the right map; what is wrong is the way there.

- **A second arrival while the first still runs is not played.** Tried: pressed again after 400 ms of the first, long one, the movement just went on (427 ms) and ended. For the same reason a window that is hidden in the middle holds a half-built map and not the first frame (read). `useArrival` has to begin anew.
- **A place that becomes certain just before or during the arrival** builds itself up a second time after the map stands, because `data-risen` takes over when `data-arriving` goes. Read, not seen.
- **In the dotted map** a place with trouble or one that can't be read differs from a good one by colour only, and a screen reader hears just its name.
- **The ground of the dotted map** takes its colour from the headline of what was read. With Vercel read and calm, it says "calm" under places of Supabase that nobody has connected. It should stay as at the start until everything wanted is there.
- **A provider whose group is known without its places** disappears from the dotted map. Then it looks as if the user had no Supabase. Whether the app ever sends such a picture was not checked: either a test shows that it can't, or the guesses stay until the places are there.
- **The arrival plays again when `Town` is built anew,** for example after another page. Whoever wires it in has to drop the object after it was played.

## Can wait

- Waiting has no end of its own if the signal "seen" never comes.
- A ring of zero, negative or tiny size is not refused.
- With a new minute read, ticks and the cross of a failing road come up to 800 ms after the press.
- Roads run by drawing them anew in each frame. Measure on a slow PC.
- The users are always drawn as fine in the dotted map, also if the picture says otherwise.
- The labels moved beside upright roads were not looked at again.

## Not checked

The real window, a slow PC, Safari, a screen reader, and the small ring of the corner, which isn't built with these ticks yet.
