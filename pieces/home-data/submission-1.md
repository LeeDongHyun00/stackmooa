# home-data: submission 1

- **Branch:** `feat/home-data`, **commit** `183ea0a031f1e48c1753a9573d8ca62ac3dc801f`, [pull request 17](https://github.com/LeeDongHyun00/stackmooa/pull/17). It stands on `feat/map-rules` (`2cd2393`), so its own changes are `git diff 2cd2393...183ea0a`, without what came from `main` (`d8541c4`, with `request-limits`). `player` is not in `main` yet; this branch does not need it.
- **GitHub:** [CI](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51771479713), [mutants](https://github.com/LeeDongHyun00/stackmooa/actions/runs/51771479599). Both still running when this was written.
- **On the PC:** 30 tests of this piece, 65 map tests, 208 scenes, 62 selftests, `validate.ts`, type check, lint, 126 window tests, 282 Rust tests, clippy: passed. Of the 242 mistakes made on purpose, the 15 new or moved ones were run: all caught. The timing and random tests ran only on GitHub.

## Where each promise is proved

All in `scripts/stage1/home-data.test.ts`. "Every scene" is every step of the nine demos and the twelve maps, worked out again by the engine and not read from the files.

| Promises | Test |
|---|---|
| 1, 2 | "database, storage and realtime are fine when ...", "they are not fine when the health check could not be read ...", "a health check does not explain failed requests" |
| 3 | "the places we watch are the ones with a rule that decides ..." |
| 4 | "the answer, the road and the opened place say the same number ...", every scene |
| 5 | "every rate comes with its counts, also the one before", every scene; "every rule that shows a share ..." |
| 6, 7, 8 | "a problem says when it was noticed ...", "a title names the time of the deploy ...", "a suspicion says what is suspected ..." |
| 9, 10, 11 | "the hour shows one watched place ...", "a minute that was not read ...", "nobody came is a zero and no share", "about as usual is said only within ..." |
| 12, 13, 14 | "if one part can't be read ...", "the site only opens ...", "a line that counts places ..." |
| 15, 16, 17 | "every sentence of the home screen ...", "the two AI actions ..." |
| 19, 23 | "a 404 has a meaning ...", "no read needs more tries ...", both also with a broken file |
| 20, 21, 22, 28 | "a failed read, every key the app refuses ...", "the database keeps ...", and in Rust `a_403_that_is_not_from_the_api_blames_neither_...` |
| 24 | "a time of which nothing was read is unknown, also beside a deploy" |
| 26 | `validate.ts`, the contract tests in Rust, the job for generated files |
| 18, 27 | Read by hand |

## What changes against `map-rules` (promise 25)

- **One minute.** In `deploy-regression` the problem closes at 06:25 instead of 06:24. This comes from line 24, not line 1: the old minute rested on a zero nobody had read. No other problem opens or closes at another minute in any scene.
- **Verdicts.** Database, storage and realtime went from `not_applicable` to `clear` wherever they were `ok`: 41 steps for the database, 34 for storage, 2 for realtime. No `health` changed. Storage now says its number as "requests" and not as "few" in 29 steps.
- **Headline.** `headline.unknown` became `headline.partly_fine` in `lost-connection` step 2, `logs-unread` and `places-unknown`. The tone stays `unknown`.
- Two old selftests said that a count in an opened place always covers an hour or a day. Promise 4 changes that, so they now also allow the period of an open problem.

## 404 (promise 19)

`missing_permission` in all 24 collectors that send a token: every `supabase.*` one except the public status pages, and every `vercel.*` one. The API gives a 404 both for a deleted project and for a missing permission; the text names the permission.

## The engine

`main` had `request-limits` when this was finished, and three of its tests did not know the new fields. I told the engine's builder and made the smallest change: `limitPer` in a table in `budget/tests.rs`, `BlockedOnTheWay` in `net/meaning.rs`, and the tests for both. `net` still repeats by its own constant and does not read `tries` yet: status pages are asked twice (files: once), `supabase.metrics` up to three times (files: twice). No limit is broken by it, because every repeat waits for a free place. Still to follow in the engine: `ai_setup.secret_ref` among the secret names in use, `MaskKind::Phone`, `error.read_failed`, `error.key_*`, and the new fields in `demo/pressed.rs` when `player` comes.

## From the "can wait" list of `map-rules`

Repaired: a missing road is noticed; one failure among few requests is told; the app's own checks are found with a clock up to two minutes off; the name `lookBackSec` is gone; and from `ci-windows`, a job for timing or random tests fails if no file fits.

## Not checked, and known weaknesses

- A 403 whose body can't be read stays `format_changed`, because nobody knows who sent it. Its sentence says that the service changed its response, which may be wrong.
- Still open from `map-rules`: "there are no functions" never gets old, times in the future stay in the memory of the map, `FunctionStats[]` can't say that one function was not read, two reads of the same database errors count duplicates twice, and one finer cell pushes a longer one out.
- With statistics by the hour, a span shorter than one cell is now unknown and not zero, but the problem behind it still does not open.
- When a place has two open problems, the road and the opened place say the number of the first one that measures the same thing.
- The Korean and English sentences were compared by the values in them and by reading, not by a second person.
