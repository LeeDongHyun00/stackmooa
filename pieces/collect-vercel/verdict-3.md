# collect-vercel: verdict 3

**PASS, as soon as a complete run is green.** The three points hold on `0f4bbfc3d30b4b0be6ed814152fd782eb693a5b5`, but its run 52199957970 is red: `typecheck` fails.

The reason is not in this piece. GitHub tests it together with `main`, and there `scripts/stage1/map.test.ts`, line 155, still gives `healthChecks` to `fromGatewayLog` (see verdict 3 of `collect-read`). If the new commit adds only `main`, that line and the generated files (`09-traceability.md` conflicts), its two green runs make this a PASS for that commit, and nobody looks again.

Judged by an AI (Claude Opus 5.6). The same reviewer as for `collect-supabase` read the changed lines. Every answer was made up.

## The three points

| Point | Now (tried) |
|---|---|
| 1. "No functions" stayed when the project can't be read | After 26 hours of 500, 403 or a refused key AP-4 says "not checked", and OP-1 names the reason. |
| 2. The live deployment is missing from the answer | OP-1 "format changed", AP-4 unknown. |
| 3. Rows without the target, unknown states | The field missing, another word, an unknown state or sub-state: OP-1 "format changed". A failed one in the usual shape is told once. |

A project that was never deployed has a line for AP-4 now, and a clock that is behind no longer makes many events of one (its test was read).

## Can wait

1. **One foreign row hides a failure that stands beside it:** the whole list is unread, so OP-1 says that the shape has changed and not that a deployment failed (read). `health` does it the other way: what is broken is told in any case.
2. If somebody deletes the live deployment, OP-1 says "format changed" until something is live again. Named by the builder.
3. A clock less than a minute behind can tell one failure twice (read).
4. On the map "no functions" still stands after three days with a refused key (tried with `judge-map`). That is point 1 of its verdict and belongs there.

## Not checked

The filter `target=production` on a real answer that holds previews.
