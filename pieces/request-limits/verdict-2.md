# request-limits: verdict 2

**FAIL** for commit `59414b7cd5c6e970df4673cded6196f362129066`, which contains `main` at `e2d590eadea4b0307cdaab2af84d1e9d21529482`.

One point is left, and it is small: a refusal by something on the way is still put down to the provider. Everything else of verdict 1 is repaired.

Only the repair was looked at. The verifier, an AI (Claude Opus 5.6), read every changed line and the tests, and ran nothing on the PC. All jobs on GitHub passed for exactly this commit. No new reviewer: the repair stays with the points of verdict 1.

## What stopped the piece

**A 403 that is not from the provider's API becomes `provider_error` (blames the wrong one).** `log.md` decides it for this piece: such a 403 is `format_changed`, without a repeat, because a page of a firewall "says nothing about the token, and nothing about the provider either". `home-data`, promise 28, builds on that.

- See it: `net/meaning.rs`, `reason`, returns `ProviderError` where `is_from_api` is false. `a_403_that_is_not_from_the_api_blames_no_permission` fixes that with a page, `Forbidden`, a list and a broken object.
- `is_from_api` lets an empty body and any JSON object through as the API's. The decision asks for an error of the provider's API: neither `""` nor `{"blocked":true}` is one, and both end as `missing_permission` today.
- A 403 whose body breaks off stays as it is: nobody knows who wrote it, and it is asked again.
- Promise 21 and the last known weakness of the submission change with it.

After this only these lines and their test are looked at again.

## Repaired

| point of verdict 1 | seen in |
|---|---|
| 1. A lost line blamed on the provider | No answer is remembered any more (`internet.rs`, `recently`). What nobody knows is `Online::Unknown`, in the result and in the log. The test goes through the course of events of the verdict |
| 2. A repeat dropped only after the wait | The budget is asked first (`run.rs`, `next_try`; `limits.rs`, `soonest`). The test has both waits of the verdict, 8 s and 50 s |
| 3. A clear answer waits for a question | `run.rs`, `online` |
| 4. An older answer ends the hourly pace | `limits.rs`, `Quota::after` |
| 6. Headers can be printed | `gate.rs`, `Heard` |
| HTTP/1.1 only; promise 4 with small caps | set, and a test each |

## For later pieces

- With `Online::Unknown` the reason still reads `provider_error` or `timeout`. Whoever shows it has to look at `online` first, or the fault of point 1 comes back on the screen. This belongs into the promises of the piece that connects the collectors.
- The list "for later pieces" of verdict 1 still holds.

## Not checked

As in verdict 1: real providers, a real loss of internet, sleep, a company proxy, macOS. Start time and processor share are measured once, for `home`.
