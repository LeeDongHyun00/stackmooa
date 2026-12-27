# model-faults: verdict 1

**FAIL** for `20a448f3eda62f24b5ce33d8f59f7165db75f70f`. One point stopped it.

Judged by an AI (Claude Opus 5.6), with one reviewer of the same model who worked alone. Tried with the model itself: made-up values, the rules run every minute for an hour.

## What stopped it

**A few live values still hide the failures of the hour before (promise 3), and the app says that all is well.** A place gives one value an hour; after that its minutes are read live. All four rows are at Edge Functions:

| What was read | The card says | Headline |
|---|---|---|
| Control: an hour in minutes, 30 of 120 failed, then 20 good minutes | 480 requests, 20 failed | calm |
| The same hour as one value, then the same 20 minutes | 400 requests, `ok`, `clear` | calm |
| The same with 100 of 120 failed | 400 requests, `ok`, `clear` | calm |
| 48 of 60 minutes read, none failed; the value of the same hour knows 30 failures | 96 requests, `ok`, `clear` | calm |

- **Rows 2 and 3.** The hour sticks out of the last 60 minutes, so `between` in `world.ts` leaves it out of the sum. `lastHour` in `unread.ts` cuts the same value to size and counts it as read. So the card speaks of a whole hour (`isPart: false`) and leaves its failures out. If only the failures come by the hour and the requests by the minute, they are left out in the same way.
- **Row 4.** That is the rule of the 80 % in `02-data-format.md`. It is meant so, but it breaks the promise when the longer value knows of failures that the minutes don't have.
- **What has to be true:** failures that a longer value knows are told, or the card says that only a part was read. Which of the two is yours to choose.
- **How likely:** no collector of today was seen to lead there. The live question about Edge Functions asks for the whole last hour again. But how long its steps are is not confirmed, and the Rust engine will be compared with this model.
- `main` does the same. It counts here because this piece promises to repair it.
- Why the tests miss it: they try hourly values alone, and they ask `readMetric` about a window in which the hour fits.

(In the control the 10 failures older than an hour are left out. That is right.)

## What holds

- GitHub: runs 52112940520 and 52112940627 (breaks on purpose) for this commit, green.
- Promise 1: hourly values alone show their failures at any minute; before, the card said "still collecting" (tried).
- Promise 4 for the form that is collected today; promise 5 (both read).
- Promise 6: a deployment more than two minutes after the look makes "no functions" unknown; before, it stayed for ever (tried).

## Can wait

1. **A deployment within two minutes after the look** leaves "no functions" standing for ever, if nobody can look at the new one (tried with 30, 60 and 120 seconds; `map.ts`, `isTooOld`). Comparing the deployment that was looked at would be exact.
2. A list that was only partly read becomes "0" once all its known entries are answered "intended" (`conditions.ts`, `objectsOf`; read). With the rules that ask for an answer it had no effect that could be seen.
3. The same database errors with different labels (`sqlstate` alone, and `sqlstate` with `constraint`) would be taken away twice (read). One collector sends one form today. **For `collect-supabase`:** never both forms.
4. **For `collect-supabase`:** an answer that was cut off at its row limit must not turn the missing minutes into zeros. The model's parser has no input for "cut off" (`from-provider.ts`; read).
5. A place with hourly values says "requests stopped" after its first empty hour, because it never learns what is usual at that time of day. With 100 requests an hour by day that is every night (first hour tried).
6. Database errors that could not be read count as 0 in `hasDatabaseErrors` (read). The item itself then says that it can't be checked.
7. `readShareBefore` compares how long both were read, not whether it was the same time (`world.ts`; the reviewer got a share of 400 %).
8. `checkRegistry` looks only at rules whose `source` is the item, not at `requires` (`cross.ts`; read).

## Not checked

A real service. The Rust side was read, not run again; it is compared with the model on GitHub.
