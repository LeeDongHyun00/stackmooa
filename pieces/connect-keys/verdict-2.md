# connect-keys: verdict 2

**PASS** for `9c55e4649d561129dd17425f9862f360cf2b3099`. That is the submitted commit `08c74a4dc1716b4c83e248637c73cfd35c4e7f7e` with the new `main` merged into it.

Judged by an AI (Claude Opus 5.6). Looked at again: the five points of verdict 1, and what the merge changed by hand. No new reviewer, because the repairs stay within those points. Everything marked "tried" ran against the piece's own servers with made-up keys.

## The five points

| Point of verdict 1 | Now (tried) | Undone on purpose |
|---|---|---|
| 1. A password was sent | Nothing leaves the PC: a password, a database address and foreign keys in both fields, also a good key with an address or a password behind it. 0 requests each. | 1 test red |
| 2. A key that no longer works counted as fine | After a restart and a 401 it is `invalid`, and no service is suggested. If the provider is only down, it stays `ok`. A new key makes it `ok` again. | 1 and 2 tests red |
| 3. "Missing" although nobody answered | 503 and 429 are each told as what they are, and "missing" is not said again. | 4 tests red |
| 4. A silent line was "no answer" with the reason `timeout` | Repaired in about half of the cases, see below. | 2 tests red |
| 5. An old key that begins with `sbp_fc` | It counts as one that may do everything. | 1 test red |

**Older data files:** a project gets its provider from its connection. If the connection was lost, the project is left out and the report says so. Without this step 2 tests turn red (tried).

GitHub: runs 52116349278 for the submitted commit, 52119209120 and 52119209091 (breaks on purpose) for the merged one, all green.

## Can wait, the first one until `connect-screens`

1. **Point 4 depends on chance.** Tried at 8 points of the spread that the app gives its waits, for both providers: in 8 of 16 checks the answer is still `connect.no_answer`. The third try then ends before the 40 seconds are over, and the question whether there is internet is cut off in the middle. `silence` may not ask the same page again so soon, so nobody knows. The test servers wait without any spread, so no test can notice.
   - It does not stop this piece: the reason is now empty, which means "nobody knows on which side", and the text blames neither the key nor the provider.
   - **In `connect-screens` it will count:** `problems.ts` turns the same answer into "Supabase did not answer", without looking at the reason. Somebody without internet reads that in half of the cases. Either the question is no longer cut off, or the title says only what is known.
2. If the limit of requests was reached a moment ago, checking again says for a while "Not everything could be checked again", and not that it is waiting for the limit (tried).
3. Points 2 to 7 of the list in verdict 1 are unchanged.

## Not checked

A real provider, the real form of a Supabase key with chosen permissions, the real vault of Windows with this piece, the app window, macOS.
