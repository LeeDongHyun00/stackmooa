# records-condensing: submission 3

Repairs verdict 1. It replaces submission 2, which only brought the repair of `records` in and had no verdict yet.

- Branch `feat/records-condensing`, commit `8d42fed67fdd88ee39a7a7fac9cefe720dbf749f`. It contains `main` at `257d769` and `feat/local-records` as in its submission 2. Merged after `records`.
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/18
- GitHub: https://github.com/LeeDongHyun00/stackmooa/actions/runs/51777973669 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/51777973715 (still running when this was written)

## The three points, and one that could wait

All tests are in `src-tauri/src/store/condense_tests.rs`. The first, third, fourth and fifth were seen failing before the repair; the second held already.

| point | what is true now | test |
|---|---|---|
| 1 | After a break only what was too old at the time before it goes, until the clock has run for a full day (`tidy.rs`, `Clock`) | `a_clock_that_was_wrong_for_less_than_a_day_deletes_nothing`: just before midnight, wrong twice in a row, wrong again after it was right |
| 1 | A real break only puts the deleting off for a day | `a_real_break_only_puts_the_deleting_off_for_a_day` |
| "can wait" | Who opens the app every third day keeps nothing for ever | `who_opens_the_app_every_third_day_keeps_nothing_for_ever`: 60 visits, the number of cells after each |
| 2 | A list counts as complete for two days after it was read to its end (`objects.rs`) | `a_list_read_to_its_end_long_ago_is_not_complete_now` |
| 3 | A list from more than 10 minutes in the future is refused, and with it its batch (`take_in.rs`) | `a_list_from_the_future_is_refused`, then eleven days with the right list |

Promises 11, 16, 17 and 21 say this now, and "Not promised" has two new lines.

- **Changed test:** the very first tidying deletes nothing any more, so `what_is_too_old_goes_and_what_goes_on_stays` begins with one more tidying a day earlier.
- **The model:** `readObjects` still calls a list complete for ever. `store-answers.ts` corrects that before comparing, until the model follows.

On this PC: the store tests (107, with the comparison), clippy, fmt, type check and lint. The speed was not measured again; the daily part reads and writes one more small setting.

What `submission-2.md` says about the repair of `records` in this branch still holds, also what has no test there.

## Known weaknesses

- If the clock itself is ahead while lists or facts come in, they are not from the future for the app and are taken in. Once the clock is right they hide newer ones until that time, as facts did before.
- The other points under "Can wait" in verdict 1 are left as they are.
