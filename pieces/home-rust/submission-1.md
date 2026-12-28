# home-rust: submission 1

Branch `feat/home-rust`, commit `ffd6901`, [PR 33](https://github.com/LeeDongHyun00/stackmooa/pull/33). Risk: high.

GitHub: complete run [52254388681](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52254388681), green. Breaks on purpose [52254388830](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52254388830), green.

## What is different

About 3,200 added lines without tests and papers, twice what the README wants. It was not cut, because one comparison proves the whole picture. A good order to read:

1. `src-tauri/src/home/judge.rs`: what the loop calls. Then `states.rs`, `verdict.rs`, `headline.rs`, `unread.rs`, and the rest of `src/home/` (`glance`, `flow`, `roads`, `seen`, `steps`, `monitor`, `timeline`, `say`).
2. `rules/about.rs`: what a problem is about, and so what has to be read before it is over. In the model `lib/conditions.ts` and `lib/past.ts`. Chapter 2 of `03-rules.md` has it in words.
3. `migrations/0005_home.sql`, `store/states.rs`, `store/awake.rs`: what is kept. The migrations before it are untouched.
4. `scripts/stage1/lib/engine.ts`: what was wrong in the model, too.

The seven points of verdict 1 of `judge-rust`, in model and app:

| Point | Done |
|---|---|
| 1, "twice as bad" | a tolerance of 1e-9 |
| 2, breaks nobody noticed | a test for each, also for `fold` and "on purpose" |
| 3, 4, a state without its problem, a row nobody understands | left out, named in `Judgement.not_understood`, and the problem opens again |
| 5, a clock set back | counts as a break, like a jump ahead |
| 6, answers after starting over | stay until what they are about was judged |
| 7, not checked is not clear | a missing row is "not checked yet"; quiet time counts only as far as it was read; "loading again" needs an answer with the right page |

An automatic review on GitHub found three more, all real, repaired with a test each. The last two were wrong in the model, too:

- An hour whose value is stored but isn't over, after the clock was set back, hid that nothing could be read.
- An outage first seen when it was already over lost its line in the timeline once it was filled in.
- With two sites, an answer about the one silenced new failures of the other.

A random case on GitHub found one more, wrong only in the app: a problem that no request can confirm any more was called current for too long.

Rule 5 of the headline is new, as ordered: "We can't check 4 of 6 places right now" instead of "What we could check is fine" (`headline.some_unread`). `miscountedUnread` in `lib/state-check.ts` compares the number with the marks of the map at every step of every scene. A place that may not exist counts as unread, as on the map. The line "of the places we watch … are fine" in the answer beside it leaves such places out, so its total can be smaller.

## Promises

`cargo test --lib rules::`, `home::` and `store::`. The model plays a situation, the same messages go through `Store::take_in`, and after every step the whole home screen is compared field by field.

| Promise | Test |
|---|---|
| 1 | `rules/model.rs`: all eight comparisons, among them `the_tests_of_the_home_screen_are…`, `random_situations_are…`, `long_runs_are…`; `home/tests.rs`: `the_steps_of_a_problem_are_kept…`, `the_screen_carries_seven_days_of_the_timeline` |
| 2 | `scripts/stage1/read-again.test.ts` and `limits.test.ts`, played in the app by the same comparison |
| 3 | `home/tests.rs`: `what_nobody_read_yet_is_never_called_fine`; `limits.test.ts`: "an item nobody said anything about is not fine…" |
| 4 | `store/states_tests.rs`: `rows_that_cannot_be_read_are_left_out_and_named`, `earlier_problems_that_cannot_be_read…`; `home/tests.rs`: `a_problem_that_cannot_be_read_any_more_is_opened_again_and_told` |
| 5 | `home/tests.rs`: `a_problem_goes_on_after_a_restart…`; `store/states_tests.rs`: `problems_answers_and_switched_off_rules_survive_a_full_disk` |
| 6 | `rules/measure.rs`, by hand: `cargo test --release --lib rules::measure -- --ignored --nocapture`. On one PC: 8 ms in the middle and 10 ms at most with the 14 rules in use, 11 and 15 ms with all 47 |

## Not checked

- Nothing was tried with a real service, and no window shows the picture yet (`own-map`).
- The time was measured on one PC, not on GitHub.
- The 14 mistakes of `judge-rust` were not made again to see them noticed. By reading, 13 have a test now. The last one, number 43 (a deployment exactly one step before the end of what was read), changes no result.

## Known weaknesses

- A place whose requests stop, while its collector still says "read", can be called fine for about a minute before "requests stopped" is said.
- What was judged or answered while the disk was full is lost if the app is closed before there is room, and `judge` does not say that it only waits.
- Only the tables of what was judged live with a row nobody understands. In any other table such a row still stops the judging.
- `has_succeeded` takes failures that were not read for successes. The history of old problems is never tidied.
- A failed deployment that was seen stays hidden while the deployments can't be read. The picture only says that they can't be read. Built next, on `feat/seen-event`.
- The checks on GitHub do not name `read-again.test.ts` and `limits.test.ts` yet; they run there through the comparison with the app.
