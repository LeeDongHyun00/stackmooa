# own-details: verdict 1

**FAIL** for `0f0784bbfa29da43ecc1dd62212a1d69fbd6bb50`. One small point stops it: the comparison with the model is red, and rightly so. The error is in the model, not in the app.

Judged by an AI (Claude Opus 5.6), with two reviewers of the same model. Every answer was made up. **Tried** means that I made it happen with this commit; **read** means that it was only found in the code.

## What stops it

**Points 1 and 16: the model and Rust name different times for the same value.** GitHub, run 52292596851, job "모델과 Rust (나머지)": `moments_at_the_edge_of_a_time_are_judged_like_in_the_model`, 3 of 213 cases. An opened site says that the state of its address (`dns.status`) was seen at 07:30, the model says 05:18.

`cardFacts` in `scripts/stage1/lib/card.ts` takes the time of the fact that **arrived** last. `readFact` in `world.ts`, which gives the value beside it, sorts by time first, and so does Rust. If an older reading arrives after a newer one, the model puts the old time beside the new value. The seeds change every day, so the job would be red on some days and green on others.

Looked at again: this repair, a test with fixed readings that arrive in the wrong order, and both runs. Nothing else.

## What holds

- **Promises 1, 3, 4 and 5** (tests of the piece, and read). A refused press changes nothing.
- **Promise 2 for charts and lists**: a hole is never drawn as zero.
- Four of six breaks on purpose were noticed: an empty list read in part counts as empty; a cell with a hole is drawn; another time of the same problem is taken too; an answer to something less serious is still shown.
- Two presses, or a press and a background picture, can't overtake each other, and no two locks wait for each other (read). No key and no personal data in the new log lines (read).

## To do before release

They don't stop the piece. The first three are small and fit into the repair.

1. **A press swallows "something stored could not be read".** Tried: six records damaged, then a problem folded. The window hears that nothing was left out, and the next picture no longer knows of it. Without the press it reports all six. `pressed` drops `not_understood`, `publish_now` always says `false`, and `write_fold` judges once before that.
2. **An item says "no problem" beside its open problem.** Tried with the rules in use: in the demo `deploy-regression`, step 4, `a-10.errors-up` is still open at the server functions while the only item there says "no problem". That happens while a problem is ending. The model does the same, so the comparison can't see it.
3. **No test notices two breaks:** a picture that fails after a press is told as an error (promise 7, named by the builder); an old value is called the current one (`trend.rs`, promise 2; tried with the tests of the opened place, not with the long comparison).
4. **A press judges also while the app doesn't know the time.** Tried: with a clock that is 26 hours ahead, folding opens "no data" for both providers, and that is stored with a time in the future. It was still open when the clock was right again; no new readings came in this try. The loop waits in that case, `press` and `detail` don't.
5. **An opened place never looks at how old its verdicts are** (read). If judging fails again and again while reading works, it goes on saying the last "no problem". The home screen grows old after three minutes.
6. **Old backup values stay as today's if a project moves to the free plan and its backups can't be read any more.** Tried with the records alone: "daily, last one ok" five days later. Normally the empty list of the free plan replaces them at once. An item that doesn't apply counts as "being read now" in `is_read_now`.

## Before a rule that asks a question is switched on

1. **Promise 6 doesn't hold after a day.** Tried: "intended" can be taken back for 23 hours. After 25 hours the problem is gone from the records and the answer can't be reached, but it goes on hiding the thing.
2. **An answer can count for something worse than the person saw.** Tried: six things shown as a warning become errors just before the press. The answer is stored for errors. The level that was shown has to come along with the press.
3. Answers are kept without the project (read). With two projects, one answer may count for both, if their keys are the same.
4. If one of nine things has gone meanwhile, the whole answer is refused (read).
5. An open problem says "answered" again if its list can't be read just then (read).

## Can wait

1. A picture can still say an earlier time than the press before it: `asked` starts after a write and a queue (read; the second half of promise 8).
2. An opened place that was asked for before a press can arrive after it, and nothing in it says so (read).
3. If another program holds the database, the window can stand still for seconds after a press, not 50 ms (read).
4. The growth per day can be that of two days if yesterday is missing. A daily value has no time beside it (read).
5. With two Vercel projects a line can name the wrong one (read).
6. Request charts are always drawn by the minute, and stay empty where the provider gives longer pieces (read).
7. A rule that is switched off can look like "no problem" (read). Nobody can switch one off yet.

## Not checked

The built app, a real key, the time a press takes with full records. Promises 9 and 10 were only read. Whether readings always start on a whole minute; if not, their charts would stay empty (`store/drawn.rs`). The run "일부러 틀리게", 52292596828, hadn't finished.
