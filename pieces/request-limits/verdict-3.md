# request-limits: verdict 3

**PASS** for commit `c2d3bac742ae78601f702ed1b45407927651c685`, which contains `main` at `e2d590eadea4b0307cdaab2af84d1e9d21529482`.

Only the point of verdict 2 was looked at again. The verifier, an AI (Claude Opus 5.6), read every changed line and ran nothing on the PC. All jobs on GitHub passed for exactly this commit. No test is gone; one has a new name because its answer changed.

## The point

A 403 that is not an error of the provider's API is now `format_changed`, without a repeat (`net/meaning.rs`, `reason` and `is_from_api`). An empty body and an object without the marks of an error (`message`, an object `error`, `missing_permissions`) no longer count as the API's. `a_403_that_is_not_from_the_api_blames_neither_the_token_nor_the_provider` holds ten bodies for three collectors, all with one try. A body that breaks off stays `provider_error` and is asked again. This is what `log.md` decided.

## Can wait

- **The first test with a real account has to look at the 403 for one organization.** If its body is bare text, a missing permission reads as `format_changed`. The submission says so.
- With `Online::Unknown` the reason still reads `provider_error` or `timeout`. Whoever shows it has to look at `online` first. This belongs into the promises of the piece that connects the collectors.
- The list "for later pieces" of verdict 1 still holds.

## Not checked

As in verdict 1: real providers, a real loss of internet, sleep, a company proxy, macOS. Start time and processor share are measured once, for `home`.
