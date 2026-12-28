# judge-map: submission 1

Branch `feat/judge-map`, commit `bfe72899e5cebb08d8d8bd9d13ddb1cf27ca38cd`, [PR 26](https://github.com/LeeDongHyun00/stackmooa/pull/26). It stands on `feat/model-faults` (`e6e4d85`, PR 25), whose commits show there until that is merged. Risk: high.

GitHub: complete run [52128029287](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52128029287), green. Breaks on purpose [52128029275](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52128029275), green.

## What is different

- `0003_map.sql`: a table for the names of projects. `node` and `edge` keep only what the user changes. The migrations before it are untouched.
- `store/topology.rs` takes in what was seen. `store/map.rs` works out the map at the moment of asking. The model is `scripts/stage1/lib/map.ts`.

## Promises

In `src-tauri/src/store/`; `cargo test store::` runs them.

| Promise | Test |
|---|---|
| 1 | `model.rs`: `the_store_answers_like_the_model` asks for the map and the events of places in all demos, in 60 random cases, and in 600 cases whose times lie right at the edges, with messages late, twice and out of order |
| 1, full disk | `model.rs`: `the_store_answers_like_the_model_when_the_disk_fills_up_halfway` |
| 2 | the same comparison; the model's own tests are in `scripts/stage1/map.test.ts`, for example "not in use is an answer from the past, and is not believed for ever" |
| 3 | `take_in_tests.rs`: `a_place_is_news_only_if_it_was_called_after_the_app_had_looked`, `a_place_is_gone_since_the_newest_list_without_it_whatever_the_order` |
| 4 | `take_in_tests.rs`: `what_was_seen_of_a_project_stays_after_closing_and_goes_with_its_service`; `builds_tests.rs`: `a_file_of_the_build_of_12_25_is_opened_with_everything_in_it` |
| 5 | `take_in_tests.rs`: `a_project_that_names_another_provider_is_refused` |

## Not checked

- Nothing here was tried with a real service.

## Known weaknesses

- A file with the tables of an even earlier build goes aside. From it the projects are carried over, but not moved places and hidden roads. A later piece does that.
- Nothing in the app shows this map yet. The home picture (`home-rust`) will.
- Mistakes were also made on purpose in the Rust code, by hand: eleven in the map, all noticed in the end. That is not part of the run on GitHub.
