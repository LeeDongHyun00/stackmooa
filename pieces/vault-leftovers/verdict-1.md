# vault-leftovers: verdict 1

**FAIL** for commit `344b90d9cadcce2a3c070686be1ea3d896851962`, which contains `main` at `d47e8706cbf485613dd012662a7246867c8665aa`.

The core is right: an entry whose name nobody got is taken back, at every moment tried, also in the real vault. But the cleaning can say that nothing failed while an entry it could not remove is still there (promise 9), and a store that refuses is asked again and again (13). Both faults sit in the new code that repairs failed saves.

## Checks against `main`

The submitted commit in a checkout of its own.

| check | `main` | this commit |
|---|---|---|
| install, ci commands, typecheck, lint, audit, build, fmt, clippy, validate, generated files, installer | pass | pass |
| window tests | 118 | 118 |
| engine tests | 136 | 151, and 1 left out unless asked for |
| selftest / scenes / random / release scripts | 38 / 154 / 13 / 6 | 38 / 154 / 13 / 6 |

Timing and cargo-deny were read on GitHub, where all jobs passed for exactly this commit. The mutants are not needed.

The long test against the real vault of Windows was run three times and passed each time:

| given up | before they began | while they ran | after the answer | got their name |
|---|---|---|---|---|
| 712 | 201 | 262 | 249 | 88 |
| 708 | 194 | 260 | 254 | 92 |
| 710 | 194 | 263 | 253 | 90 |

No entry of these tests was left in the vault afterwards.

No jury: nothing is visible. The start was not measured, and this verdict does not need it.

## Promises

22 breaks of 16 promises (all but 17), one at a time, chosen by the verifier. The tests noticed all 22.

## Code review

Two reviewers, each alone: "Rust, threads and credential stores" and "security and failures". The reviewers are AI, Claude Opus 5.6, and so is the verifier. Both found points 1 and 2 on their own. Points 1 to 3 were made to happen by the verifier with a stand-in store behind the submitted code; 4 and 5 are named by line.

## To fix, the largest first

1. **The cleaning says "failed: 0" although an entry stays (promise 9: "and counts it").** `secrets/vault.rs`, `remove_leftovers`: `remove_unsaved` only logs what it could not remove. The loop after it then leaves out the same entries, an AI key because of its kind and any other because it was written in this start.
   - See it: a store that lists but does not let go. Save a provider token and an AI key, and drop both callers before they read the answer. Then clean with an empty list of names in use. The answer is `Done { removed: 0, failed: 0 }` both times, and both entries are still there.
   - Why it matters: whoever shows this result tells the person that all is clean, while a key they gave up is on the PC. For an AI key nothing tries again after the next start.
   - What `remove_unsaved` does remove is missing from `removed` as well.
2. **A store that refuses is asked again at once, and more often each time (promise 13: "asked once, not again and again").** `secrets/vault.rs`, `save` and `remove_unsaved`: right after a refused write the same store is asked to remove the entry, and every later save asks again for every earlier one.
   - See it: a store that refuses everything, five saves in a row. It is asked 2, 3, 4, 5 and 6 times.
   - Why it matters: each refused removal is one more line in the log. On macOS each request may be one more dialog after "Cancel"; that part could not be tried.
   - `asks_a_store_that_refuses_only_once_and_says_why` does not see it, because it counts only the writes of the failed save.
3. **A cleaning without the list does not try again (promises 1 and 7: "with the next save or cleaning").** `secrets/vault.rs`: `remove_leftovers(None)` returns before the failed saves are looked at.
   - See it: a save of an AI key fails and its entry stays; the store works again; clean without a list. The entry is still there. A cleaning with a list then removes it, and reports `removed: 0`.
   - Promise 10 says that nothing is removed without the list. Nobody ever got the names of these entries, so removing them is safe. One of the two promises needs other words.
4. **A comment says more than the code does.** `secrets/vault.rs`, at `unsaved`: "After that an AI key can stay …; the log then says so". The log says so only if a removal was tried and failed. If the app ends between the write and the answer, or before the removal has had its turn, there is no line. "Not promised" in the promises has the same gap: "Only the app log names it".
5. **Promise 14 holds only for a change that is lost within 150 ms**, because the code looks once, after that time. The comment at `InTurn` in `secrets/tests/system.rs` reports later losses, and the submission names them as a known weakness. The promise and the comment at `Sure` ("Entries that nobody changes are safe") should say so too.

## For later pieces

Not counted here:

- Before AI keys can be saved, their names need a place in the database, so that a cleaning can find them.
- The first command that uses the vault needs a time limit and a visible "cannot be checked": one open dialog holds up every other call.
- `BeingSaved` and `Saved` still reach the window as an internal error. That is named in the submission.
- Whoever cleans must pass no list when the database was replaced by an empty one. An empty list removes every token.
- If the thread of the vault has ended, a removal nobody waits for is lost without a line in the log.
- `docs/stage1/05-security.md`, line 21, gives the name of an entry without the identifier of the app.
- A held token can outlive its ten minutes if the clock is set back by less than it has been held.

## Not checked

- macOS beyond GitHub's own run: real dialogs, a locked keychain, a build signed differently.
- A locked vault of Windows.
- Other programs that change the vault at the same moment for a long time.
- The start of the app and its use of the processor, see above.
