# request-limits: submission 2

- Branch `feat/request-limits`, commit `59414b7`, contains `main` at `e2d590e`
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/12
- Answers verdict 1. What submission 1 says about everything else still holds.

## What is different, and how to see it

Nothing calls these two parts yet, so the app looks and behaves as before. `cargo test --lib net::` and `cargo test --lib budget::` show what changed.

| point of verdict 1 | now | test |
|---|---|---|
| 1. A lost line blamed on the provider | An answer from before the end of the last try proves nothing, whoever gave it. If the pages cannot be asked again, the result says `Online::Unknown`, and so does the app log. The scenario of the verdict: never `Online::Yes`; `network_down` as soon as the pages may be asked again | `a_line_that_drops_after_a_page_answered_is_not_the_providers_fault`, `an_answer_during_the_last_try_proves_nothing_about_its_end`, `asks_the_status_pages_twice_a_minute_at_most_and_says_when_nobody_knows` |
| 2. A repeat dropped only after the wait | The budget is asked before the wait: the places in use, a rest, and those who stand in front. If others take the place during the wait, an answer after it no longer proves that the line was there | `a_repeat_that_finds_no_place_in_time_is_dropped_without_waiting`, `says_beforehand_when_a_request_can_go`, `what_comes_back_during_a_useless_wait_proves_nothing_about_the_try_before` |
| 3. A clear answer waits for a question | A try that had an answer asks nobody | `an_answer_says_at_once_that_the_internet_works` |
| 4. An older answer ends the hourly pace | Only a success ends it, and only of a request sent after the one with the 402 | `a_402_from_the_logs_means_hourly_until_a_later_request_succeeds`, `the_request_sent_last_says_whether_the_quota_is_used_up` |
| 5. A 403 that is not from the API | Decided: a body that is there but is no JSON object, or cannot be read, makes it `provider_error`. An empty body still counts as the API's | `a_403_that_is_not_from_the_api_blames_no_permission` |
| 6. Headers can be printed | `Heard` prints its status only | `what_an_answer_said_does_not_print_its_headers` |
| `http1_only()` | set | `the_build_has_no_way_to_send_anything_but_get` looks for it |
| The break of promise 4 nobody noticed | A test for caps of 1 to 5 | `a_backfill_gets_one_place_where_the_cap_is_small` |

The second test of point 1 goes further than the verdict: an answer that came to somebody else while the last try was still out was proof too, so a line that drops during a slow request would still have been blamed on the provider.

Each new test was seen failing before the repair.

**Promises made more precise** in `promises.md`: 8, 20, 21 and 22, for points 4, 2, 5 and 1. 20 is weaker in one place: what others do during the wait cannot be known before it.

## Checks

| check | result |
|---|---|
| install, ci commands, typecheck, lint, fmt, build, audit, clippy | pass |
| window tests | 118 pass |
| engine tests | 265 pass, 0 ignored |
| installer | builds |
| window | 165 frames a second, nothing moves that should not; opened at the first try |
| scenes, random, timing | pass on GitHub (Windows) for exactly this commit, not run on this PC |
| GitHub, Windows | all pass |

Tests with a new name, because what they fixed changed:

- `asks_the_status_pages_once_a_minute_at_most` → `asks_the_status_pages_twice_a_minute_at_most_and_says_when_nobody_knows`
- `an_answer_from_another_provider_during_the_last_try_is_proof_enough` → `an_answer_during_the_last_try_proves_nothing_about_its_end`
- `a_402_from_the_logs_means_hourly_until_another_answer_comes` → `a_402_from_the_logs_means_hourly_until_a_later_request_succeeds`

Changed in what they expect: `an_error_keeps_its_status_when_its_body_cannot_be_read` and `a_refusal_that_breaks_off_is_asked_again_and_then_claims_no_more_than_it_knows` (point 5). `what_was_known_before_a_sleep_does_not_count_after_it` lost its half about the remembered answer of a page, because none is remembered any more.

## Promises broken on purpose

25 breaks around what was repaired (4, 8, 18, 20 to 24), five of them breaks of submission 1 in the new code. The other 49 breaks of submission 1 were repeated. Every one of the 74 was noticed.

## Could not be checked

As in submission 1.

## Known weaknesses

Those of submission 1, and:

- If a provider really fails without answering, only one or two runs a minute can be sure of it, because the pages may be asked twice a minute. The others say `Online::Unknown`. Whoever shows the state has to keep the last sure answer for a moment, and must not turn "unknown" into "the provider fails".
- The looks can use both places of the status pages in a minute. A collector of these pages then waits up to a minute longer for its first try.
- `provider_error` for a 403 of a firewall is the nearest reason the contract has. It is not quite right: the fault lies between the app and the provider.
