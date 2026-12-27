# collect-vercel: verdict 2

**FAIL** for commit `6e81e116ff7940f9771cfcf3be9c6a9a4503b77f`, which the submission names now. The tries ran on `652ff1a`, which it named first; the lines of the points below are the same in both.

(Submission 1 was replaced before a verdict and is no failed try.)

Judged by AI (Claude Opus 5.6): one reviewer, alone, and the verifier's own tries with made-up answers. "Seen" means the verifier made it happen.

## What stopped it

1. **"No functions, does not apply" stays when the project can't be read any more.** Seen. A site without functions was read. Then `vercel.project` answers 500, 403 or "this key is refused" for 26 hours: AP-4 goes on saying "no functions".
   - A version with functions that went live meanwhile is watched by nobody, and the app says there is nothing to watch. Promises 3 and 7.
   - It has the same cause as point 1 of `collect-supabase`. The repair there has to cover this too: here the "no" rests on two answers, the details and the project.
   - `a_refused_vercel_key_is_said_everywhere_and_not_used_again` looks at OP-1 only.
2. **A project whose live deployment is missing from the answer counts as one that was never deployed.** Seen. It was live before, then `targets` is gone from an answer that is otherwise right: OP-1 says "read" and AP-4 still "no functions", while no live deployment is watched.
   - Read in the code, not tried: `live` is forgotten, so the same old deployment is told as newly live once the field is back. Promise 1.
3. **Deployments whose `target` is missing or has another word are passed over in silence.** Seen. A failed one without `target`, or with `PRODUCTION`: nothing is told and OP-1 says "read".
   - The question asks for `target=production`, so every row should carry it. Rows that don't are another shape, or a sign that the filter does nothing. The submission says that this filter has never been tried on a real answer.
   - A new word in `readySubstate` passes the same way. Seen: nothing is told, "read". An unknown `readyState` is handled rightly.

## What holds

- Seen: a rollback while the app was off is told as a new event at the time it was noticed, and asks for the details again.
- Seen: details without `lambdas`, or without `output`, are "not checked yet" or "another shape", never "no functions". A site with functions is not called fine.
- Seen: a failed production deployment is told once, and an unknown state is said as "another shape".
- No id of Vercel, no environment value and no hook was found in records or log lines, by reading.
- Broken on purpose, three times (functions of another deployment, preview failures, verified domains): each was noticed by the tests.

## Can wait

- **A PC clock that is behind.** Seen: ten minutes behind, one failed deployment becomes 11 events, and one that waits becomes 11 too. The time is part of the id and is cut to "now". 30 seconds do no harm. The contract gives only `deployment.live` and `function.deployed` a time in the id. First on this list, best together with the clocks of `collect-supabase`.
- A project that was never deployed gets no line for AP-4 at all, not even "not checked yet" (seen).
- An unverified domain is stored with its name, and the rule for `dns.status` reads only facts without one. Also when it is the only domain. For `own-site`.
- `lambdas[].output` can also hold static files, as the reviewer knows the public description; only `functionName` tells them apart. Then a static site would say "not checked yet" for ever. To be compared when a site with functions is measured. That an empty `output` means "no functions" rests on one site.
- `aliasAssigned` that is `false` or empty for a new id is told as live now.
- One row with an unknown state drops all 20, and a missing plan drops the new live deployment.
- A deployment that waits ends as soon as a newer one is being built.
- When Vercel's status page can't be read, only the log says so. The list of parts for makers is to be compared with the real page.
- The general test for wrong shapes (`no_parser_takes_an_error_or_another_shape_for_nothing`) doesn't run for Vercel's parsers.

## GitHub

The run of the first commit was cancelled by the later push. The one of the new commit (52128108257) had not ended when this was written, and nothing here rests on it. The next submission needs a complete run for the commit it names.

## Not checked

A real Vercel, a site with functions, a real rollback, how the rules and the window show these states.

Next time only the three points and their tests are looked at.
