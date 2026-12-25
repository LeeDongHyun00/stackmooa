# player: verdict 1

**PASS** for commit `978dbe5c19f9907acdaaa5170e73b1993c1525eb`, which contains `main` at `67f571c`.

## GitHub

All jobs and all parts of the breaks on purpose passed for exactly this commit. No test of `main` is gone or skipped; 42 Rust tests are new. No demo file, permission or setting of the window has changed.

## Review

One reviewer (AI, Claude Opus 5.6) read the code against the promises, without the submission. The verifier (the same model) then checked the findings in the code. Nothing breaks a must-keep point, loses data, lets a secret out, calls something fine that is not, blames the wrong one or ends the app.

## Can wait, the largest first

1. **A window that already has 1280×800 is not centred for a recording** (promise 16). `Fitting::next` in `window.rs` answers `Finished` as soon as the size is right, and only `Step::Resize` moves the window. 1280×800 is the size the app opens with. To see it: move the window half off the screen without changing its size, then pick the recording scene at 100 %. The play bar can stay outside the picture. A test expects this behaviour ("it already has the size"), and the test for the middle and the trial in the real window both start with another size. It should be repaired before anybody records with it.
2. If the window fails to get the size later (an error of the system, or six seconds), only the log knows. The list has promised the size, and the bar says nothing (promise 17 covers only a screen that is too small).
3. If both the answer and the event of a pause or play get lost, the bar shows the old state until the next step, or until 2.5 seconds after the end of the scene. `useDemo.ts`, `send`.
4. A scene that was given up after eight seconds may run in Rust, and the window may already have the size for recording. The window does not ask again when it gives up. `useDemo.ts`, the timer of `picked`.
5. macOS: whoever goes to fullscreen during a recording gets 1280×800 back afterwards, not their own size. `go_back` leaves fullscreen alone, and `end_recording` then forgets the recording.
6. The test for "no network, nothing written" reads only `src/demo` and does not look for notifications. The code has none.

## Not checked

- **No jury has seen what is visible here.** The bar, the list of scenes and the words are judged with `home`.
- The verifier did not repeat the builder's trials in the real window and under load. After `map-rules` came in, the builder did not repeat the look at the window in its smallest size either (promise 20).
- macOS, a screen reader, and a window that is only covered by another one.
