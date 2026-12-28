# own-ai-text: submission 2

Branch `feat/own-ai-text`, commit `8ecc1d3`, [PR 41](https://github.com/LeeDongHyun00/stackmooa/pull/41). Risk: high.

GitHub: complete run [52296325284](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52296325284), green. The piece changes nothing the breaks on purpose look at.

Only the repair is new: `8ecc1d3`. The merge `901084d` before it brings the newest `own-map`, and with it `main`.

## What had stopped it

**1. The text says more than the window knows.** `preview::write` now has the doubt and "Checking whether this is still happening" below the impact, in the window's own words. `every_doubt_the_window_shows_is_in_the_text` goes over all problems of the demo scenes, in both languages, each also as one that can't be confirmed.

**2. `Masker::question` shows a secret that was already masked.** Rewritten, in `ai/question.rs`. The question is looked at line by line, and across the line breaks from every 500th character on. A word stays only if every look that reaches it shows it, so no look can uncover what another one hid. The lines stay now, also around a secret.

| Your try | Test |
|---|---|
| `API_KEY = opensesame` / `why does this fail?` | `what_a_line_hides_is_not_shown_by_the_whole` |
| `token: 'oops` / `secret: 'open sesame'` | the same |
| a line of 2,020 characters, or 900 and 1,200, before the secret | `a_secret_behind_a_long_line_or_a_long_question_is_found_too` |
| the rule itself, over 2,744 questions of three lines | `what_one_way_hides_the_other_never_shows` |
| a secret of two lines behind 0 to 3,900 characters | `no_place_in_a_question_shows_a_secret_of_two_lines` |

**The two breaks nobody noticed** (promise 4): `no_text_for_an_ai_holds_the_id_of_a_project` in `app.rs` notices both.

Seven breaks on purpose, one at a time, were each noticed: both of promise 4, the doubt, the sentence about what can't be confirmed, looks that begin too far apart, only the last look counting, and a word shown that its own line hides.

## Not checked

- Nothing was tried with a real service or a real AI.

## Known weaknesses

- Promise 3 now says what it doesn't reach: a key broken into short pieces with nothing before it that names it.
- Where a line and the looks across it disagree, all they disagree about is hidden, sometimes a harmless word too.
- The other points under "To do before release" in verdict 1 are unchanged.
