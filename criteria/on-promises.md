# On the promises

One reading of every `promises.md`, before anything was submitted. No verdict and no round. A line that is not named here can be checked as it stands.

For all pieces: where a line says "random", the submission names the number of runs and the seed. Where it says "except what the submission names", an exception that is not in the submission counts as a broken promise.

## Window

**ci-windows**
- GitHub requires no job before a merge today, so taking the macOS jobs out blocks nothing.
- 3: the check command stops with an error when `ci.yml` has a command it does not know. If you add one, tell me before you submit.

**demo-data**
- 14 (last sentence) and 15: without a test that notices the break I count them as broken. You already say that tests come.
- 9: name the exception's scenes and steps, so that it cannot hide another one.
- 16: say what "failing" means for a place that has an incident but no requests.

**map-rules**
- 26: I compare text by text with `demo-data`. List every place, road and note that differs; an unlisted difference is a broken promise.
- 11 and 12 rest on labels never seen in a real log. That belongs into the submission's "could not be checked".

**home-design**
- 5 and the gap "drops the note … and in the worst case also the counts": 3 promises the counts in every moment. Say in 3 at which window sizes that holds.
- 4 and the gap on the road from the users to the site: the drawn road says "some fail" and its opened view says unknown. That is a broken line 4 unless it is an exception named there.
- 1 and 3 say "whether the service is all right" and "what visitors may notice": the jury decides that, not I.
- Missing: that Korean and English say the same, and that two problems both stay readable.

**home-data**
- 7: put a number in place of "a few minutes".
- 16: "it is clear that asking changes nothing" cannot be tested. Name the sentence that says it; a reviewer reads it.
- 19: name the meaning for each collector, or the file where it stands.
- 23: "no read needs more tries than its limit allows" needs a test with numbers for every route.

**home**
- 1: name the scenes, the window size and what may differ (for example the drawn frame of the window). Otherwise every pixel is a question.
- 19 and 20: I measure these, in turn with `main`. Do not measure them against a stored number.
- 21: say from what to what: from the press to the first frame that shows it.
- 16: "nothing is cut or overlaps" needs a test that measures boxes in every scene, not pictures looked at.
- The gaps of the drawing (arrows and number at 200 % zoom, events left out without a count, the note that is dropped) are promised here. Good. "Two places of the same kind", long names and a refresh while something has the focus were never tried in the drawing; 2 and 15 have to cover them.

## Engine

**vault-leftovers**
- 5: name how many saves were given up at random moments, and how many of them hit each of the moments of 2, 3 and 4. A run that never hits one proves nothing about it.
- 7: missing: the log line does not hold the whole id or the name.

**request-limits**
- 19: name the times.
- 11: say what happens when the PC sleeps and wakes, which moves one clock and not the other.
- Missing: what a caller gets when it waits longer than its next regular run.

**redact**
- 7 with "one line of text": a private key has many lines. Say what happens to its second and third line when the lines come one by one.
- 17: name the list of texts that have to stay as they are, so that I can add to it.
- 6: I measure the second in a release build with nothing else running.

**records**
- 8: the differences to the reference model have to be listed one by one, with the reason. "Except where the submission names a difference" is otherwise a door for anything.
- 27: I measure it while nothing else builds. Give me the command that makes the 120 series and prints both times.
- 26: whichever of the two is merged second brings the function. Say in the submission which one you are.

**records-condensing**
- 7 and 1 meet: a value that waits up to a week is not yet in the five minutes or hours. Say what a reading shows meanwhile (it must not look complete).
- 20: as `records` 27.

**player**
- 16 to 18: the recording scene moves a real window. Tell me the command that tries it, and what it leaves behind.
- 17 and 19 are tried with stand-ins only, as you say. They go under "not checked" in the verdict.
- 22: 200 passes in a row while the PC is busy: name how it was kept busy.
- Missing: the console shows no error in any scene.

## Second reading

The revised lines answer the notes; all can be checked now. Two things stay:

- **An exception in the promises does not lift a must-keep point.** It only tells me where to look. This matters for `home-design` 4: the drawn road says "some fail" and its opened view says the failures are unknown. If that comes out as two answers about one problem (must-keep point 11), the piece goes back in spite of the exception. Repairing it before the submission is cheaper. For `home-design` 5: where the second half is dropped, the title must not sound as if the deploy were proven to be the cause.
- **`redact`, a private key whose lines come one by one:** the submission has to name under "could not be checked" who hands the lines over, because the piece alone cannot keep the last line out.
