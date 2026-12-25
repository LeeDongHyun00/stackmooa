# request-limits: submission 3

- Branch `feat/request-limits`, commit `c2d3bac`, contains `main` at `e2d590e`
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/12
- GitHub: all jobs passed, https://github.com/LeeDongHyun00/stackmooa/actions/runs/51767724195

## The point of verdict 2

A 403 that is not an error of the provider's API is `format_changed` now, without a repeat (`net/meaning.rs`, `is_from_api`). As such an error counts a JSON object with

- `message` that is a text (Supabase),
- `error` that is an object (both), or
- `missing_permissions` that is a list (Supabase).

Everything else is a refusal by something on the way: a page, `Forbidden` as bare text, an empty body, `{}`, `{"blocked":true}`, and a body that is too large or badly packed. A 403 whose body breaks off stays `provider_error` and is asked again, as the verdict says.

Tests, both seen failing before the repair: `a_403_that_is_not_from_the_api_blames_neither_the_token_nor_the_provider` (new name; ten bodies for three collectors) and `an_error_keeps_its_status_when_its_body_cannot_be_read`. `every_status_has_its_reason` holds the shapes that do count. Promise 21 says it this way.

Nothing else changed. On this PC: the tests of `net` (79), clippy, fmt.

## Could not be checked

**The shape of a real 403 for one organization.** The notes of stage 0 say it holds "only `Forbidden`", not whether that is bare text or the `message` of an object. If it is bare text, that one refusal now reads `format_changed` instead of `missing_permission`. One request with a token that lacks the permission answers it; it belongs into the first test with a real account.

Otherwise as in submissions 1 and 2, without the last known weakness of submission 2.
