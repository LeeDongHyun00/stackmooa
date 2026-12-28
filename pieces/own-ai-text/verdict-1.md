# own-ai-text: verdict 1

**FAIL** for commit `c0d7c0def4ee6361c107961e3bde16208b20e6b4`.

Judged by AI (Claude Opus 5.6): two reviewers who read the code, and the verifier, who ran it with made-up secrets and broke five promises. Only this commit was judged, not `own-map` below it. GitHub was green ([run 52266073950](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52266073950)).

## What stopped it

**1. The text says more than the window knows.** `preview::write` leaves out `doubt` and `unconfirmed_since`. The window shows both, right above the button that copies the text. Tried with the scenes, in English:

| Problem | The window also says | In the text |
|---|---|---|
| Errors went up after the 3:01 PM deploy | We don't know yet if the deploy caused it | missing |
| Requests seem to be repeating | We don't know yet if the same person sent them again | missing |
| Your project may be paused soon | We don't know when that would be | missing |

So an AI is told of the deploy and not of the doubt, and can blame the wrong one. In the same way, a problem that can't be confirmed at the moment ("Checking whether this is still happening") is told as if it were going on; this one was read, no scene showed it.

*Needed:* both sentences in the text, and a test over all scenes that every doubt the window shows is in it, in both languages.

**2. `Masker::question` shows a secret that was already masked.** If the lines masked alone and the whole read differently, the whole is taken. But the whole can hide *less*:

| Question | Line by line | What comes out |
|---|---|---|
| `API_KEY = opensesame` / `why does this fail?` | `API_KEY = [토큰]` | `API_KEY = opensesame why does this fail?`, nothing counted |
| `token: 'oops` / `secret: 'open sesame'` | both masked | `token: '[토큰]'open sesame'` |

And `is_whole` doesn't look everywhere: after one line of 2,020 characters that ends in `password=`, or after 900 and 1,200 characters, the value on the next line stays. The comment "Each begins before the last one ends" is not true for long lines, and the test uses short ones only.

Nobody can reach this in the window of today, because it always sends the same sentence. It stops the piece all the same: masking the question is what promises 2 and 3 are about, and the command takes any question.

*Needed:* what one of the two ways hides is never shown by the other; every line break is looked at with what stands on both sides; the four questions above as tests.

## What holds

- Title, impact, numbers and names all go through the masking, and a line break in a name can't hide anything.
- Masked in every try: private keys of 1,700 and 3,300 characters behind 0, 400 and 950 characters of text, also without their end; keys on one line or wrapped at 40 and 64; `password=` with the value one to three lines further; connection strings broken before the `@`; old line ends and invisible characters.
- Harmless things stay: counts, times, versions, names of tables, error messages.
- 4,000 characters take 52 ms at most, in a build for tests. Nothing is locked meanwhile.
- Nothing is sent, and no error or log line holds the question, the problem or an ID.

Broken on purpose, one at a time:

| Break | Noticed by |
|---|---|
| the command hands over no projects, so their IDs stay | **nobody** (all 769 tests) |
| projects that can't be read count as none | **nobody** (the 58 tests of this piece and its neighbours) |
| the names a question asks about are not masked | `what_is_personal_leaves_every_part_of_the_text` |
| a secret over several lines is not looked for | two tests in `masked.rs` |
| the opening time of a problem is not looked at | the test in `app.rs` |

## To do before release

- Two tests for promise 4, see the first two breaks. The code is right in both. They fit into the repair.
- What the person has answered as intended is listed like the rest ("open on purpose"), while the number leaves it out. *Read, not tried.*
- The text often doesn't say which provider it is about ("This project has no automatic backups"), and never that an app is speaking. "We can't check Supabase because the connection was lost" can be read as a fault of the service. One opening line would do for both.
- An empty list of projects counts as "read". A service with a problem always has one.
- The builder says that the window warns of names of projects. It names only tables and functions (`preview.names`).
- Keys wrapped at about 20 characters or less stay partly or wholly readable, and the `[토큰]` at their start looks as if all was found. The last short line of a wrapped key can stay too. Either join the lines without a space as well, or say so in the promise.

## Can wait

- `비밀번호` alone on a line with the value below it; an email or IP address broken over two lines.
- Names of tables with `ghs_` or `sbp_` in them are cut (`public.daily_highs_and_lows`). *Read, not tried.*
- One secret in the query of an address is counted twice. The window doesn't show the numbers.
- The number of requests behind a rate of the time before is not in the text.
- `previewId` is the same for every question. That has to change before `ai_ask`.

## Not checked

How a real AI answers these texts; very long lists of subjects; the button in the real app with a real service.
