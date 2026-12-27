# model-faults: submission 1

Branch `feat/model-faults`, commit `20a448f3eda62f24b5ce33d8f59f7165db75f70f`, [PR 25](https://github.com/LeeDongHyun00/stackmooa/pull/25). It stands on `main` (`d07f06b`). Risk: middle.

GitHub: complete run [52112940520](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52112940520), green. Breaks on purpose [52112940627](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52112940627), green.

## What is different

The known faults of the model are repaired before the Rust engine is compared with it. Most of it is in `scripts/stage1/lib/world.ts`, `reading.ts` (new) and `map.ts`, with the matching readers in `src-tauri/src/store/`. Two new entries in the registry: `readBy` in `items.json` (which collectors decide that an item was read) and `absentUntil` in `roads.json`. The Rust store and the model answer alike again, so `store-answers.ts` no longer needs its corrections.

## Promises

Tests are in `scripts/stage1/home-data.test.ts` (H) and `map.test.ts` (M). `node --test home-data.test.ts map.test.ts` in `scripts/stage1` runs them.

| Promise | Test |
|---|---|
| 1 | H: "failures that come as one value an hour are seen at any minute of the next one", "five minutes of a place that gives one value an hour hold that value, not nothing", "a place first used today tells its one failure" |
| 2 | H: "a share before is not known where nobody read the failures", "a list that was read to its end long ago can't say any more that nothing is there"; M: "one function that could not be read leaves no sum behind", "a step that is not over yet is not counted" |
| 3 | H: "a few minutes seen live do not hide the hour they are part of", "an hour that sticks out of the time asked about takes nothing away from the minutes inside it" |
| 4 | H: "database errors that were read twice are counted once" |
| 5 | H: "only the collectors that decide can make an item unread", "an item that needs two collectors is as good as the worse of them" |
| 6 | M: "no functions is only true until the next deployment" |

The Rust side: `store::model::the_store_answers_like_the_model` puts the same questions to both.

## Not checked

- Nothing here was tried with a real service. How long the spans of Edge Functions are is not confirmed.

## Known weaknesses

- The rules look at ten minutes. Where a provider gives one value an hour, `a-10.failing-now` can never judge. The place itself shows its failures, but no finding opens.
- If one Edge Function can't be read, the visible failures of the others are not added up either. The item then says that it can't be checked.
