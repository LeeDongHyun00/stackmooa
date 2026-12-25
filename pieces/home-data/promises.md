# home-data: promises

Branch `feat/home-data`, after `player`. Builder: window. The sentences that state something, and the data behind them. Labels, buttons and hints belong to `home`. "Scene" means every step of the nine demos and every map fixture.

**Verdicts**
1. Database, storage and realtime get a verdict from the health check of Supabase. They are `ok` in `normal` step 3.
2. They are never `ok` if that check could not be read, or if there are failures no rule explains.
3. The number of places "we watch" equals the number of places with a verdict, and "all fine" is said only if every one of them is `ok`.

**One problem, one number**
4. Every problem has one value and one period, the same in the answer, on the road and in the opened place. A test compares them in every scene.
5. Every rate comes with its counts ("30 of 124"), also in the comparison with before.
6. A problem gives the time the app noticed it. A beginning is given only where the data knows it, as a value of its own.
7. A title does not say "just" about a deploy that is more than 5 minutes old; it gives the time.
8. "Suspected" says what is suspected, the link with the deploy, and not that the failures are.

**Calm, partly read, still working**
9. Each scene names one watched place with its requests of the last 60 minutes, minute by minute, its failures in that hour and its usual level. Minutes that were not read are marked and never count as zero.
10. No sum over places and no "0 %" without requests is ever given.
11. "About as usual" is said only while the last hour is within the limits of the rule for a surge; otherwise nothing is said about the bars.
12. If everything that could be read is fine and something could not be read, the headline says that what could be checked is fine, and names what could not and why. Its tone is not `calm`.
13. What still works is named from the places that are `ok`, and from no others. Where the site opens but some requests to it fail, it says that the site opens, not that nothing is wrong with it.
14. In `lost-connection` each count of places says what it counts, or there is one entry.

**Words**
15. Every new sentence of the designer's list that states something exists in Korean and English and means the same in both.
16. The names of the two AI actions tell them apart. One sentence says that asking changes nothing: "물어봐도 서비스는 바뀌지 않아요" / "Asking doesn't change anything in your service".
17. The opened Data API gives the official name and a plain one; the map keeps the official name.
18. No sentence tells how to repair something.

**For the engine**
19. A 404 from Supabase has a meaning in every collector that can get one. It stands under `onStatus` in `docs/stage1/collectors/`, `validate.ts` fails where it is missing, and the submission lists collector and meaning.
20. A read that failed and a key the app refuses each have a text.
21. The name of an AI key has a place in the database, so that a leftover in the vault can be found.
22. An event keeps its source; the start of a coverage may be unknown.
23. Limits are given per route, and no read needs more tries than its limit allows; a test compares both numbers for every route.
24. A span of time of which nothing was read gives "unknown", never 0, also when a rule splits it at a deploy.
28. A 403 whose body is no error of the provider's API says in both languages that something on the way refused the request. It blames neither the token nor the provider. The documents say the same: `01-architecture.md`, chapter 5, no longer counts every other 403 as a missing permission. This follows the decision on `request-limits`.

**The rest stays**
25. Against `main` no problem opens, closes or is announced at another minute, except where line 1 now gives a verdict; the submission lists each of these.
26. Rust types, contract files, schema and demo files agree and are made by the scripts byte for byte.
27. The security document says what the app does about proxies and what `request-limits` and `redact` decided.
