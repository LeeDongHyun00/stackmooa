# home: promises

Branch `feat/home`, after `home-design` and `home-data`. Builder: window. "The drawing" is the version that has passed. "Scene" means every step of the nine demos.

**Like the drawing**
1. These demo steps look like the drawing at the same moment: `normal` 3, `deploy-regression` 4 (also with functions opened), `open-table` 3, `traffic-surge` 3, `pause-risk` 2 and `lost-connection` 3, at 1280×800, in both languages and themes, without the player's bar.
   Equal are: which places and roads there are, where they stand (within 4 px), their colours, marks and signs, and the words. Different may be: values and times that come from the app's data, the window's own frame and buttons, the sentences of `home-data`, and the gaps of the drawing that this paper closes. The submission names and explains every other difference. `few-places-1`, `busy-1`, `unknown-1` and `appears-1` are no demo steps; they are compared through a test page with the same data.
2. The layout is one pure function for two to nine places. No scene has positions of its own, and no name, number or place covers another, also with two places of the same kind and with long names.
3. All connections are the same kind of road, request and answer are read from arrows, and no description stands under a place.
4. A place or road that may not exist is transparent and dashed; "nobody came", "can't tell" and working traffic look different.

**True**
5. The window works out no truth of its own: state, verdict, number and period, what still works and every sentence come from the snapshot. Nothing fills a gap in it.
6. One problem has the same value and period in the answer, on the road and in the opened place, in every scene.
7. "OK" appears only for a place whose verdict is clear, whose health is `ok` or `info` and whose text says nothing more than values; tested for every combination of health, verdict, reason and text. The users are never judged.
8. Mark and word of a state come from one function, and what is seen on a place or road is what is read aloud and what its opened view and the table say.
9. The answer never drops the counts of a problem, or the note that its cause is not certain, without a visible way to them, at any window size. Its background shows the severity; two problems each have a field of their own.
10. Intent is asked, not judged. No text tells how to repair something.
11. Every word comes from the locale files, in Korean and English.

**Use**
12. A place, a road, the guide and the table open beside the map and not over it. A place can be opened, read and closed with the keyboard alone, and the focus returns to where it was.
13. Places come before roads in the keyboard order, every stop has a visible ring, and a road says whose value it reads.
14. A changed headline is announced once. A change of numbers only, or a press, announces nothing. A further problem that arrives is announced too.
15. A new picture every second, also one with new numbers, moves neither the focus nor an opened place, and loads and draws no clay again. The scroll position of an opened place stays.
16. From 960×640 with the player's bar to 2560×1440, in both themes and both languages, nothing is cut or overlaps; a test measures the boxes in every scene. At 200 % zoom everything can be reached by scrolling, and the failing roads keep their arrows and their number.
17. In high contrast every place, road, arrow and mark can still be seen.
18. Events that do not fit into the strip of today are counted ("+2") and can be reached.

**Light**
19. From the second start on, the first screen stands within 1 second, in a release build. The verifier measures lines 19 and 20 in turn with `main`.
20. What opens or moves is drawn 60 times a second, the signs on the roads at least 24 times, with at most 10 % of one processor core, also with nine places and in trouble.
21. From a press to the first frame that shows it, at most 50 ms pass.
22. Nothing moves while the window is hidden, with reduced motion, or after the switch.

**Safe**
23. The security rules, `freezePrototype` and the permission files are as on `main`, and the console shows no error in any scene.
24. Connecting a real account is not possible yet, and the screen says that it shows demo data.

Not promised: anything on a Mac, a real screen reader, a PC without a graphics card in the real app window.
