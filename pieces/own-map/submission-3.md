# own-map: submission 3

- **Piece:** `own-map`. Builder: connect. Risk: high.
- **Branch:** `feat/own-map`, **commit** `e85c522ce790515bbe1707a157b663dba82a53a9`
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/32
- **GitHub:** complete run https://github.com/LeeDongHyun00/stackmooa/actions/runs/52290175420, breaks on purpose https://github.com/LeeDongHyun00/stackmooa/actions/runs/52290175452. Both were still going when this was written.
- It stands on `main` (`29456d5`), so `home-rust`, `signs-of-life` and `edge-window` are in it.

## What stopped it

| Point of verdict 2 | Now | Test |
|---|---|---|
| 1, a new token that still lacks the permission counted as "We can read Supabase again" | It is said only after what the problem was about was really read since. A lost item stays lost until then, also with a new token, with "Look again", and while it is "not checked yet". The rule is in `main` with `home-rust`; the part of the collectors is here. | T: `a_new_token_that_still_lacks_it_reads_nothing_again` (three kinds of trouble, reads the timeline), `a_lost_permission_is_told_as_back_only_once_it_was_read_again`, `a_part_that_no_token_ever_read_ends_no_problem_either`. Over every state an item can have: `scripts/stage1/read-again.test.ts` |
| 2, text below 1rem on the three pages in place of the own map | 1rem | `scripts/screen/screen.test.ts`: "on the pages of connecting text is large, …" measures these pages too |

T is `src-tauri/src/collect/tests.rs`.

## To do before release

| Point | Now | Test |
|---|---|---|
| 1, a foreign answer with status 200 | A project without its region and a deployment without its id are not understood, so they make nothing sure | `src/collect/read/tests/states.rs` for the project; in `mod.rs` beside it `no_parser_takes_an_error_or_another_shape_for_nothing` for the deployment |
| 2, "Look again" after a permission was given back | The item is tried at once | T: `a_permission_that_was_given_is_tried_at_once` |
| 3, "We couldn't read Vercel" with Vercel alone | Judge's headline no longer says so of what nobody tried to read | in `main` with `home-rust` |
| 4, a permission hidden behind another reason | Judge's order: first what only the user can do something about. `collect/coverage.rs` does the same | in `main` with `home-rust` |

## Also different

- **A server's writes after midnight** were told as a person's if one answer held both (in `main` since `signs-of-life`). The question now asks when a person or visitor last wrote. Test: `a_server_after_midnight_is_no_person_although_one_answer_holds_both`. The changed question has not run on a real log.
- **The scrollbars of the map:** a shadow at its edge no longer makes it scroll. Only pictures are cut, never a name or a focus ring. `scripts/screen/measure.ts` checks it in every scene.
- "Today" in what people did goes by the clock of the provider, like the rest of the picture.

## Changed in judge's files

Only `home/feed.rs`: if something stored can't be read and was left out, every picture says so for a day.

## Merged

`signs-of-life`: conflicts in `collect/mod.rs`, `spans.rs`, `watch.rs`. `home-rust`: only design pages. `edge-window`: design pages and two tests side by side in `home/feed.rs`.

## Run here

On the merge with `main`: 373 Rust tests (`collect`, `contracts`, `commands`, `connect`, `edge`, `home::feed`, `app`, `window` and the samples of `home` and `rules`), all 483 tests of the window, 143 of the model, type check and linters. Before `edge-window` came in also `store` and all scenes of the model (373 tests). After the last changes: the readers' 82 Rust tests, the window tests of the map and the screens, and the screen test over every scene, language and size.

**Not run here:** the long Rust tests of `home` and `rules`. They run on GitHub.

## Not checked

The built app, a real key, a screen reader.

## Known weaknesses

- What stands under "Can wait" in verdict 2 is as it was, and so is the question that waits while the PC sleeps for more than a day.
- At 960×640 the steps for the Supabase token still scroll.
- Pressing something in the own map does nothing useful yet: that is `own-details`.
