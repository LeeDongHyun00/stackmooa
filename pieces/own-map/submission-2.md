# own-map: submission 2

- **Piece:** `own-map`. Builder: connect. Risk: high.
- **Branch:** `feat/own-map`, **commit** `1b522ecd8aa0e6c53578256a8cf2bc2f1707b6c3`
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/32
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52217162424 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/52217162330. Still running when this was written.
- It still stands on `7185e0a` of `feat/home-rust`. New since submission 1: `a88807a`, `638b667`, `814a8eb` and `1b522ec`.

## What stopped it

After a connection is taken away, every item says `not_connected`, a new reason. No rule takes that for a recovery. An open problem ends as "Alert closed", without the sentence that the app reads again.

Test, which reads the timeline: `taking_the_connection_away_is_no_recovery` in `src-tauri/src/collect/tests.rs` (T). In the model: "whoever takes the connection away is not told that the app reads again" in `scripts/stage1/home-data.test.ts`.

## To do before release

| Point | Now | Test |
|---|---|---|
| 1, 2 | "Not connected" instead of "Collecting data", and a new picture at once | T: `taking_the_connection_away_is_no_recovery` |
| 3 | Noted at the next start, and again every ten seconds until the records take it | T: `a_connection_taken_away_just_before_the_end_is_noted_at_the_next_start`, `that_nobody_reads_any_more_is_noted_again_until_the_records_take_it` |
| 4 | The live log and the look from outside are "This version doesn't watch this yet" | T: `what_does_not_exist_yet_is_not_about_to_come` |
| 5 | If there is nobody to ask, the first picture doesn't wait for the time | only read |
| 6 | Only an answer that was understood makes the time sure | T: `errors_alone_put_a_clock_right_that_is_wrong_by_hours_but_make_nothing_sure`, `an_old_date_of_a_cached_page_moves_no_incident` |
| 7 | **Not done.** The order is in judge's model (`readingOf`). Judge was asked. | |

## The pages of connecting

- The head shows how far one is, from the first page on: Vercel, Supabase, project. With one provider or a swapped token there are fewer parts. The part that is on fills by thirds.
- The cursor stands in the field for the token. The field's name begins with the title, and its description says why a token was refused.
- Text and fields at least 1rem, buttons at least 2.75rem. The steps for both tokens don't scroll at 1280×800, in both languages.

Tests: "how far they are" and "a swapped token shows only what is left to do" in `src/features/connect/Connect.test.tsx`; "the cursor stands in the field for the token, …" in `pages.test.tsx`; "on the pages of connecting text is large, …" in `scripts/screen/screen.test.ts`. To look at it: `/preview.html?connect=start&bar=off`, also `make-supabase`, `paste-refused`, `answer-empty`, `pick`.

## From the review on the pull request

- A Vercel token that runs out is warned about too. T: `a_token_that_is_about_to_run_out_is_said_for_both_providers`
- A permission that was lost opens its problem. Before, that rule could never open. T: `a_permission_that_was_lost_is_a_problem_and_one_that_was_never_there_is_not`
- What the log no longer keeps is not taken for silence. T: `a_past_the_log_dropped_while_the_question_waited_is_no_silence`; in `spans.rs` `a_gap_from_before_a_long_pause_is_only_asked_for_as_far_as_the_log_goes_back`
- **Open, in judge's `home/judge.rs`:** if a problem comes back after more than an hour, its earlier occurrence leaves the timeline. Judge knows it.

## Changed in judge's files

`not_connected` in the `blocked` lists of three rules in `rules/system.json`, and the lines about the two new reasons in `home-data.test.ts`.

## Run here

The Rust tests of `collect`, `connect`, `demo` and `commands::coverage`, all tests of the window, the model tests, the screen tests for connecting, the type check. **Not run here:** the Rust tests of `home` and `rules`. They run on GitHub.

## Not checked

The built app, a real key, a screen reader. At 200 % the page was only checked before the last small changes to the connecting pages.

## Known weaknesses

- With Vercel alone the headline says "We couldn't read Vercel". Vercel was read; what is missing is not built yet. The sentence is in judge's files, and judge was asked.
- At 960×640 the steps for the Supabase token still scroll.
- If the disk is full when a refused key is noted and the records give that note up later, it is noted only after a restart.
- What stood under "Can wait" in verdict 1 is as it was, and pressing in the own map does nothing useful yet.
