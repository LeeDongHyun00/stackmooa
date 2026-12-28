# collect-leftovers: submission 1

- **Piece:** `collect-leftovers`. Builder: connect. Risk: middle.
- **Branch:** `feat/collect-leftovers`, **commit** `b48b33ef49dbf09050a490d8d75700660a0b9fef`. It stands on `36b982d` (`collect-vercel`, passed). New are only the commits after it.
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/31
- **GitHub:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52206076548 and https://github.com/LeeDongHyun00/stackmooa/actions/runs/52206076503. Still running when this was written.

## What is different

- The collector `supabase.function_stats` is gone. `supabase.logs.edge` decides about Edge Functions, in Rust and in the model. SB-6 rests on it, and needs "Logs" instead of "Usage analytics".
- An answer that says no carries a date too, and it is used now. The status page comes from a cache, so its date only counts if nobody else told the time and the clock is off by an hour or more.
- What is read seldom decides how long it can still wait only once somebody told the time.
- A list of Vercel with a row nobody can read is stored as far as it was understood, and OP-1 says "another shape".

## Tests

In `src-tauri/src/collect/`: `tests.rs` (T), `hands.rs` (H), `read/tests/gateway.rs` (G), `read/tests/vercel.rs` (V).

| Promise | Test |
|---|---|
| 1 | G: `the_functions_are_counted_like_every_other_place_but_have_one_road`; T: `a_pc_whose_clock_is_wrong_reads_the_same_as_one_that_is_right`; model: "all calls of Edge Functions are added up into one road, and the time is weighted by requests" |
| 2 | `src-tauri/src/connect/tests.rs`: `a_look_at_one_item_forgets_nothing_about_the_others`; the map fixture `logs-unread` |
| 3 | T: `an_outage_is_noted_at_the_right_time_also_if_nobody_else_answers_well`; `src-tauri/src/net/tests.rs`: `an_answer_that_says_no_tells_the_time_as_well` |
| 4 | T: `what_is_read_seldom_is_read_in_time_whatever_the_clock_says_at_the_start`, `what_was_to_wait_longer_than_it_ever_does_is_asked_at_once`, `a_function_deployed_while_the_app_was_closed_is_looked_into_at_once` |
| 5 | H: `only_a_date_of_the_provider_makes_sure_what_time_it_is`; T: `the_records_are_told_every_minute_that_the_app_is_on` |
| 6 | V: `a_failed_deployment_is_told_also_beside_one_nobody_can_read`; T: `a_failed_deployment_is_kept_from_a_list_that_does_not_count_as_read` |

Run here: the Rust tests of `collect`, `connect` and `net`, the model tests, the type check. The rest runs on GitHub.

## Files of judge that changed

`registry/items.json`, `budgets.json`, `vocabulary.json`, `roads.json` (a note), `02-data-format.md`, `09-traceability.md` (generated); in `scripts/stage1/`: `lib/from-provider.ts`, `lib/fixture-data.ts`, `map.test.ts`, `mutants.ts`; the map fixtures (generated). judge was told before; no answer yet.

## Not checked

- The new numbers against the real service. That the log leaves `OPTIONS` out was measured there with the same query.
- How old the date of the real status pages can be.

## Known weaknesses

- **The home picture doesn't show the failed deployment of promise 6 yet.** It is in the records and in the timeline, but a rule keeps silent while its item is unread. That is in judge's engine; judge has a proposal.
- If only the status page answers and the clock is wrong by less than an hour, an outage is written down that much too early or too late.
- If neither the provider nor a status page sends a date, the clock of the PC is used after a minute, as before.
