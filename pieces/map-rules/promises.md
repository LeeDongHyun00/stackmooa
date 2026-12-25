# map-rules: promises

Branch `feat/map-rules` (PR 11), after `demo-data`. Builder: window. Rules, contract, reference engine and data; no Rust collectors and no screens. "Reference engine" is the model in `scripts/stage1/`.

**One map**
1. Messages in parts, late, twice and in any order end in the same map.
2. A message changes only the places its collector is responsible for. A partial or failed answer removes nothing.
3. Only the provider's own complete list, read twice in a row, takes a place away. The timeline says so, and the history stays.
4. Silence takes no place and no road away.
5. A provider that is not connected has no places. The users are always there. Two projects of one provider do not share roads.

**There, not in use, can't tell**
6. Data API, login, storage and realtime are there after one request that is not the app's own; not in use only after a complete look back without one; otherwise "can't tell".
7. "Not in use" is not believed for more than two days.
8. While the app can't tell whether a place exists, neither the headline nor the place says that all is fine.
9. A function that is deployed but never called is on the map, with a road that says zero.

**Who asks**
10. Browsers and phone apps are the users; pages made on a server are the functions, if the project has functions.
11. A caller without a label gives a guessed road with the number if the project has one kind of function, guessed roads without a number if it has both, and no road if it has neither.
12. A request that several functions could have sent is never put down to one of them.

**What a road says**
13. "Nobody came" is zero and "can't tell" is empty; the two are never the same value.
14. Every road shows only the failures and times of its own callers. A road into the database never shows those of the place in front.
15. Users to site: the number is borrowed and marked as an estimate, a failed share is never given, but "some fail" is possible.
16. A 504 is a failure with a share of its own, never slowness.
17. Refused requests (400 to 499) are told as refused and never as failures of a road.
18. Realtime is one lasting line without an amount.
19. A direct connection to the database is never drawn; the cards of functions and database say that the app does not see it.
20. A seen road stays; a guessed road may be withdrawn when the logs answer.
21. A road says over how many seconds its value was taken.

**The app's own checks**
22. The app's health checks are taken out of the numbers, counted apart, never make login "in use", and never push a number below zero.

**Memory and news**
23. Places and roads remember when they were first and last seen. The first look back brings no news; after it the first request to a place is told once.
24. The schema can tell "read, nothing found" from "never read", and how many seconds of a cell were read.

**The rest stays**
25. The rules for places and roads are data in `registry/roads.json`, and `validate.ts` fails when an entry is missing or disagrees with the collectors.
26. The nine scenes keep their headlines, problems, timelines and place texts against `demo-data`. Only places, roads, their values and the notes on cards differ. The submission lists every one that differs, by scene and step.
27. There are twelve map fixtures that the app's tests can load, made by the script byte for byte.
28. `docs/PRD.md` A-14 asks the same question about open tables as the app.
29. The English and Korean words for things to take care of early stay "Worth a look" and "미리 챙길 일", as in the drawing that has passed. The English is weaker: it does not say "early".
30. The tests on purpose-made mistakes run on Windows in three parts and none of the mistakes goes unnoticed.

Not promised: "slow" on roads to the site, functions, login and storage. The rule covers only the Data API and Edge Functions.

Could not be checked, and will stand so in the submission: lines 10 to 12 rest on the labels of the callers. These were read in public code and never seen in a real log. That is the first thing to try when real collectors are built.
