# player: what will be true

Playing the demo scenes in the app, and pressing what they show. The home screen around it is still the bare one; the new look is the piece `home`.

**Playing**

1. "데모로 둘러보기" on the first screen opens a scene without a token or an account.
2. Every scene in `docs/stage1/demo/` can be picked, and the app has exactly the scenes of that folder.
3. Every scene plays to its end. At every step, and for every combination of what can be pressed, the screen is the one in the file, apart from the times and answers that the press itself fills in.
4. Pause, play, start over, another scene and end do what they say. The picture answers a press at once and does not wait for the limit of one picture a second.
5. Title, caption, time and picture always belong to the same scene and step. An old picture never stands under a new caption.
6. If a picture or an answer from Rust is late or lost, the app asks again after 2.5 seconds and says that what shows may be old. A scene that does not come is given up after 8 seconds, with a word.
7. Opening ends within 8 seconds, with a picture or with a message and a way to try again.
8. The end of a scene names the next one.
9. A press that Rust refuses says so, with the reason.

**Pressing**

10. Putting a finding away, "의도했어요" and undo work in every scene that offers them. Starting over or another scene forgets them.
11. The demo writes nothing to the database, uses no network, and sends no notification and nothing to an AI.
12. The mark "데모 데이터" is in view the whole time, also with a drawer or a card open and while recording.
13. The text to copy for an AI exists in Korean and English, and every sentence of the demo reads the same as in the reference (`format.ts`), exact halves included. It asks an AI; it does not say how to repair anything.
14. Only `https` addresses on the allow list of `docs/stage1/05-security.md`, chapter 5, open in the browser: no user name, password, port or look-alike host.

**The window**

15. Hiding or minimizing the window pauses the scene. When the hidden window is thrown away to save memory, or the page loads again, the demo ends and the first screen comes.
16. The recording scene gives the page exactly 1280×800, centred, once. A window that is moved meanwhile stays where it was put. The submission names one command that tries 15, 16 and 18 with a real window of a build with a name and identifier of its own, and that closes the window and deletes the build's data folder afterwards.
17. If the screen has no room for that, the window is left alone and the bar says why.
18. Every way out of the recording scene gives back the old size and place, also a maximized window. The recording size is never remembered as the user's own.
19. The caption is read out by a screen reader when it changes, and everything can be reached with the keyboard.
20. At 960×640 and 1280×800, in Korean and English, light and dark, the play bar covers nothing and nothing is cut off.

**Fitting in**

21. The demo files are those of `main` after `map-rules`; this branch brings no copy of its own.
22. The test `what_the_window_presses_reaches_the_scene_that_plays` passes 200 times in a row on Windows while a second program keeps every processor core busy; the submission names the command.
23. The security settings (CSP, `freezePrototype`, permission files) are as in `main`.
24. The console of the window shows no error in any scene, from opening it to its end.

**Not promised**

- How the home screen looks.
- "내 서비스 연결하기" out of the demo: no account can be connected yet.
- A question the user types is not masked in the preview. Nothing is sent in the demo; masking has to come before that.
- Which picture a real small screen shows, and a real screen reader: tried with stand-ins only.
