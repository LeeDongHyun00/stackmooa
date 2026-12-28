# own-details: verdict 2

**PASS as soon as both runs are green** for `ce9820be5226cfb5d226ab35207375ede61d7c03`: 52300423330 (complete run) and 52300423365 ("일부러 틀리게"). They hadn't finished when this was written. As in verdict 1, a comparison with the model that is red would stop it.

Judged by an AI (Claude Opus 5.6). Only the repair was looked at, and the test that shows it. The change is small, so there was no new reviewer. Every answer was made up.

## What stopped it is repaired

The model now takes a value and the time beside it from the same reading (`newestFact`). With the sorting taken away the new test fails. The comparison at the edges of a time also agrees here with two other sets of cases: from 549586, one of the three that had failed on GitHub, and from 700000.

## The three small points

- A press now tells that something stored could not be read. Tried as before, with six damaged records.
- No item says "no problem" beside its open problem any more. Tried minute by minute through all demos, with the rules in use.
- The two breaks that nobody noticed have tests (read).

## Still to do

Points 4 to 6 before release, the five points before a rule that asks a question is switched on, and "can wait", all as in verdict 1. One small thing is new: if a press fails after it judged once, the notice about what could not be read is lost all the same (read; can wait).

## Not checked

As in verdict 1.
