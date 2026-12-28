# own-details: submission 1

- **Piece:** `own-details`. Builder: connect. Risk: high.
- **Branch:** `feat/own-details`, **commit** `0f0784bbfa29da43ecc1dd62212a1d69fbd6bb50`
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/44
- **GitHub:** complete run https://github.com/LeeDongHyun00/stackmooa/actions/runs/52292596851, breaks on purpose https://github.com/LeeDongHyun00/stackmooa/actions/runs/52292596828. Both had just begun when this was written.
- **It stands on `own-map`** (`e85c522`, submission 3), which goes in first. Only this is new: https://github.com/LeeDongHyun00/stackmooa/compare/feat/own-map...feat/own-details

## What is different

Details, folding and answering worked only in the demo. Now they work for the own service.

- `home/card.rs` and `home/trend.rs` work out an opened place, after `lib/card.ts` and `lib/trend.ts`. `store/drawn.rs` reads the charts, `store/answers.rs` writes answers.
- `collect/press.rs` writes a press, judges again and shows the picture. Background pictures and presses take turns.

About 1,600 changed lines, a good part of them tests.

## Tests for the promises

P is `src-tauri/src/collect/press.rs`.

| Promise | Test |
|---|---|
| 1 | `rules/model.rs` compares every opened place on every step of the demos and on one in eleven of the other scenes, and fails if none was compared. P: `an_opened_place_says_what_the_model_says` goes through the stored states |
| 2 | `store/drawn.rs`: `minutes_are_put_together_and_a_cell_with_a_hole_is_unknown` |
| 3 | P: `an_empty_list_that_was_only_read_in_part_is_not_known`; the same in `scenes.test.ts` |
| 4 | P: `a_press_shows_the_new_picture_at_once`, `what_can_wait_is_folded_away_and_taken_out_again` |
| 5 | the same two, and `an_answer_changes_the_picture_and_can_be_taken_back` |
| 6 | P: `an_answer_ends_when_the_thing_gets_more_serious_and_can_be_taken_back_when_the_list_is_too_old` |
| 7 | P: `a_press_that_was_written_is_answered_also_when_the_problem_left_the_picture`, `the_problem_as_written_holds_the_answer_before_anybody_judged_again`. **No test** for a picture that fails after the press |
| 8 | `collect/picture.rs`: `a_picture_that_waited_for_a_press_says_no_earlier_time_than_that_one` tests only the sum. **No test** with both at the same time |
| 9 | only read |
| 10 | only read |

## Changed in judge's files

- New files `home/card.rs`, `home/trend.rs`, `store/drawn.rs`, `store/answers.rs`. In `home`, `rules` and `store` otherwise only what may be called from where.
- **The model, four repairs:** the newest value is the one that ends last, and of two that end together the finer one (`trend.ts`); the objects of a list have a fixed order, and an empty list read in part is not known (`card.ts`, `monitor.ts`); the reason that is told doesn't depend on which place was judged first (`monitor.ts`). The demos come out unchanged.

## Run here

97 Rust tests: presses, pictures, collecting, commands, the new files, and the comparison over the demos and the tests of the rules and the home screen. All scenes of the model, type check, linters. **Not run here:** the other Rust tests of `home` and `rules`, and the window tests, for nothing in the window changed. They run on GitHub.

## Not checked

The built app, a real key, the time a press takes with full records of a real service.

## Known weaknesses

- A list that was read in part and has entries doesn't say that there may be more. The contract has no field for it.
- A press waits for a background judgement that is running, and the window waits with it. That order is on purpose: two quick presses must not overtake each other.
- If no picture can be made after a press, the old one stays until the next, up to a minute.
- None of the rules in use asks a question yet, so answering can't be reached in the own service. It is tested with all rules.
- The link to the provider's own page is empty.
