# demo-data: promises

Branch `feat/demo-data` (PR 3). Builder: window. "Scene" means one of the nine demos in `docs/stage1/demo/`, in every step and in both languages.

**The data is made, not written by hand**
1. All demo files and design pages come out of the scripts byte for byte as they stand in the repository.
2. Every trend, count and usual value in a scene is what the raw messages of that scene give. A changed value is caught by `validate.ts`.
3. Every combination of what a person can press in a scene has its own ready screen.

**What was not read is never shown as known**
4. A place that could not be read has state "unknown", is never judged clear, and shows no value of now on its card or its roads.
5. An hour that was only partly read is not called "the last hour"; the text gives the minutes that were read.
6. A place without one reading in the hour is not called quiet, and a list that was never read is not called fine.
7. A road without requests has no failure rate, not 0 %.
8. The timeline shows each outage of reading once, and tells apart what was filled in later and what never was.

**Fine is said only with grounds**
9. A place is called fine only with at least 10 requests in ten minutes, one hour or three hours. One exception, as on `main`: the minute in which an open problem closes. The submission lists every scene and step where that happens; a test fails for any other.
10. Three failures in ten minutes, one hour or three hours, one of them in the last ten minutes, are enough to judge a place with fewer than 10 requests. This holds also when all three only fit into three hours.
11. A place with failures, refused requests or failed sign-ins gives their number and does not say "no problems".
12. A group says the most serious thing open on it or in it, and is not called fine while a place in it has too few requests to judge.
13. A row of checks on a card never contradicts the place it belongs to, and says the same on every card.

**Slow and failing mean one thing**
14. A road is slow only while the place at its end has an open "slower than usual" problem **and** the last five minutes are still over the limits that keep that problem open. A place without a response time, or another place's problem, never makes it slow.
15. While the usual is still being learned, the fixed limits for learning decide about "slow".
16. A road is painted as failing only with at least three failures or, with fewer visible failures, an open incident at the place its numbers come from. A road without requests is never painted, also when that place has an open incident: the place itself carries the mark.

**Problems keep their truth over time**
17. A timeline entry says what was true at its time; every rise in severity has an entry of its own.
18. A finished problem keeps title, evidence and severity from one moment, its worst.
19. The question about open tables asks whether they are open on purpose, not whether the data may be public.

**Nothing is lost against `main`**
20. No alarm is lost, late or new: in `main`'s own scenes and in random ones, problems open and close and notices go out in the same minutes.
21. No scene tells how to repair something.
22. The Rust types and the contract files agree, and every text exists in Korean and English.

Lines 14 (its last sentence) and 15 have no test that notices a break today; tests come with the submission.

Not promised: "slow" for the site, functions, login and storage, because the rule covers only the Data API and Edge Functions; that the biggest sentence names a database that cannot be read (the second line does), and a state for the users during an internet outage (they are never judged).
