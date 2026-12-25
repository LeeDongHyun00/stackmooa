# home: promises

Branch `feat/home`, after `home-design` and `home-data`. Builder: window. "The drawing" is the version that has passed: `home-design`, submission 1, SHA-256 `c83ac3f38fb46a0601cac8ee31d9948837b9ca070db8782a698e2a7ca9220520`. "Scene" means every step of the nine demos.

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

**Other than the drawing** (its verdict 1; the number of the point in brackets. Points 1 to 3 are built first.)
25. (1) A place without a verdict gets no tick, in no scene and in no state, and is not counted in "all n places we watch are fine". Nothing in the window turns "no verdict" into a tick. This rests on lines 1 to 3 of `home-data`.
26. (2) An opened place fades at its lower edge only while something follows below it. At the end of the scroll, and where nothing scrolls, nothing lies over the last line. A test compares both in every scene that opens a place.
27. (3) The strip of today never hides the newest event. The button with the number of hidden events says what they are ("1 earlier event"), not only how many.
28. (4) The title of today's list and the words of the button for the motion are there at 960×640 whenever they fit beside one event; a test measures the room.
29. (5) At least 8 px lie between the answer's last line and its buttons, in every scene and both languages.
30. (6, 7) No number or label crosses the edge of a road or of a provider's field, also with an opened place and at 960×640. A test measures it.
31. (8) "Count unknown" stands beside its road, never between its lines. Every number is nearer to its own road than to any place's name.
32. (9) The long shared road from the users to Supabase carries an arrow before it forks. It carries no number, unless the data has one for all of it.
33. (10) The sentence that explains open tables is at least as large as the other explanations in the answer, and says what can happen before it names a technical term. The term stays, for the documentation.
34. (11) In each of six still pictures, half a second apart, a moving dot can be found on every road with traffic. The dot is at least 6 px wide.
35. (12) A road with failures keeps its number of requests on the map, beside the share.
36. (13) In trouble the arrows of healthy roads have a contrast of at least 3:1 against the road.
37. (14) In an opened place the chart of the errors has the scale of the requests, and one error can be seen: at least 2 px high.
38. (15) Where a ticked place has "Some fail" on the road to it, the map names the place where they fail without a press.
39. (16) A line in a chart says what it is in every scene. A value in today's list that differs from the headline gives its time or period.
40. (coordinator) When a place disappears from the data while it is open, no empty panel stays: it says that the place is gone, or closes, and the focus goes to something that exists.

Not promised: anything on a Mac, a real screen reader, a PC without a graphics card in the real app window.
