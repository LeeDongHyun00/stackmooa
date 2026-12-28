# collect-read: verdict 3

**PASS** for `561e57cfdd2e498b152ab1a46fe1f222367e8b7a`.

Judged by an AI (Claude Opus 5.6). Only the four points of verdict 2 and their tests were looked at. Every answer was made up. I tried on `0f4bbfc`, which holds this commit.

## Before it goes into `main`

`main` has moved. `scripts/stage1/map.test.ts`, line 155, came with `model-faults` and still gives `healthChecks` to `fromGatewayLog`, which this piece no longer knows. Merged as it is, `npm run typecheck` fails (seen on GitHub in the run of `collect-vercel`). I took the word out in a merge of all three pieces with `main` (`687e6b3`): 324 tests of the store, the connections and the loop, and 123 of the model, were green. If the new commit adds only `main`, that line and the generated files, a green run is enough and nobody looks again.

## The four points

| Point | Now (tried) |
|---|---|
| 1. A finding of an unknown category vanished | `SECURITY_V2`, `security`, none, and a new word beside `PERFORMANCE`: the list is unread. `PERFORMANCE` alone: left out. |
| 2. Rows that don't fit became zeros | Errors and requests of another day: an error. Usage by five minutes: no number. Statistics by the hour with a remembered minute: 3 hours, no zeros (before: 177). |
| 3. Unknown words were passed over | Health `DEGRADED` with `healthy: true`: unread; with `false`: the database is told as broken. Only unknown parts: unread. Backups: read, with its test. |
| 4. An open incident ended when its title changed | Read, with its two tests. |

`message` and `errors` beside an empty result are errors now too (tried).

GitHub: runs 52199646196 and 52199646179 for this commit, all jobs green.

## Can wait

1. **The share of failures of Edge Functions comes out too low,** because the statistics also count the browser's `OPTIONS`. Named by the builder and planned. It has to be done before release: the rule for failures goes by a share.
2. When the app's own look at the health had to be repeated, all tries that may have got through are taken away. If they never arrived, up to two real visitors are missing on a quiet service (read).
3. The rest of "can wait" of verdict 2.

## Not checked

A real incident, and a real answer that was cut at its limit.
