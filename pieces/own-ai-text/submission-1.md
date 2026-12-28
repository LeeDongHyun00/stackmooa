# own-ai-text: submission 1

Branch `feat/own-ai-text`, commit `c0d7c0d`, [PR 41](https://github.com/LeeDongHyun00/stackmooa/pull/41). Risk: high.

GitHub: complete run [52266073950](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52266073950), green.

## What is different

It stands on `own-map`, not on `own-details` as planned: the window only asks about problems it shows, and the last picture that was sent holds them. A good order to read:

1. `src-tauri/src/ai/masked.rs`: the masking of a line and of the question.
2. `src-tauri/src/ai/preview.rs`: what is written. No line gets into the text without the masking.
3. `src-tauri/src/commands/ai.rs` and `Feed::finding` in `home/feed.rs`: where the problem comes from.

In connect's files: one test in `app.rs`. `commands/ai.rs` is the exception the plan names. The demo's text goes the same way now, and a test holds that nothing in it is masked by mistake.

## Promises

`cargo test --lib ai:: app::`

| Promise | Test |
|---|---|
| 1 | `a_problem_of_the_own_service_can_be_written_down_for_an_ai_as_the_window_shows_it` in `app.rs` |
| 2 | `what_is_personal_leaves_every_part_of_the_text`, `a_question_keeps_its_lines_and_loses_what_is_personal` |
| 3 | `a_secret_that_goes_over_several_lines_is_found`, `a_secret_at_the_end_of_a_long_question_is_found_too`, `a_line_that_is_too_long_shows_that_its_end_is_missing` |
| 4 | by reading: `?` behind `projects` in `commands/ai.rs` |
| 5 | by reading: nothing in `src/ai/` or `commands/ai.rs` opens a connection |

## Not checked

- It no longer merges cleanly since `signs-of-life` is in `main`: the design pages and three files of connect in `collect/`, all from `own-map`. It takes `main` in after `own-map` has.
- Nothing was tried with a real service.

## Known weaknesses

- Patterns don't find every secret. Names of tables, functions and projects stay in the text, and the window says so before anybody copies.
- Today's window doesn't show the list of what was masked. The AI page of `new-words` does.
- A masked phone number is counted as a token: `redact` has no count of its own for it. connect knows.
- If a secret goes over several lines, the question loses its line breaks, and what is longer than 2,000 characters is cut.
- A problem that leaves the screen while the page is open can't be written down again.
