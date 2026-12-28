# edge-window: verdict 1

**FAIL** for commit `06af3d59eb5d65033a0835629fd7245f163343d5`.

Judged by AI (Claude Opus 5.6): two reviewers, alone, and the verifier, who made five breaks on purpose. "Read" means followed in the code and not seen on a screen. The complete run is green.

## What stopped it

**The window can stay over a full-screen program, and with an old "fine".** Read by a reviewer and again by the verifier: `Keeper::look` and `Keeper::show` in `src-tauri/src/edge/mod.rs`.

- After a change of the screen or of a setting of Windows, the next look forgets what was drawn (`seen = None`) and raises the window. If nothing is to be shown in that same look, because a program fills the screen or the switch was just turned off, `None == None` returns before `window.hide()`. So does every look after it.
- A game that changes the resolution when it starts causes just that. The window then lies on top of it, takes the clicks on its plate and is not drawn again. What it said stays, so neither the 3 minutes, nor the 10 minutes, nor waking up puts an end to "fine", until something is to be shown again. This breaks promises 3 and 6, and must-keep points 4 and 15.
- Needed: whenever there is nothing to show, the window is hidden, whatever was drawn before. And a test for it: `Keeper` has none today.

**Two breaks that no test noticed.** Both belong to the same rule, so both need a test:

| Break | Noticed by |
|---|---|
| unread places ignored under "fine" | `without_the_internet_it_is_not_fine` |
| old readings in a new picture count as now | `a_new_picture_of_old_readings_is_not_fine` |
| a picture from before sleep stays valid | `a_picture_from_before_the_sleep_is_out_even_if_its_time_lies` |
| the window shows itself before the settings are read | nobody |
| a picture that is refused leaves the one before it standing | nobody |

The code itself is right in both.

## What holds

- "Fine" is only said if the picture and its readings are new and nothing the headline needs is unread. A demo, no picture and "can't tell" look different. A clock that jumps either way doesn't help an old picture.
- It never takes the keyboard, clicks beside its plate pass through, and no secret or name goes into a log.
- The builder's 51 checks in the real app passed on two versions of Windows.

## To do before release

- A second trouble that begins while the first holds the headline does not open the line (`trouble` and `tell` in `small.rs` compare the headline only). Promise 4.
- The same trouble can open the line again and again, because only the last one told is remembered: two in turn, or one that goes between warning and critical.
- A trouble that ended and came back stays silent if "can't tell" lay in between.
- When pictures stop, a trouble vanishes without a word. The home screen has a sentence for that.
- The switch says "on" even if the window could not start or has ended. It is also shown on macOS, where there is no such window. If saving fails, switch and window can disagree.
- After another window that is always on top has come, this one stays below it, also with a new trouble.
- The place on the screen: a failed save is only in the log, and Windows may give the remembered name of a screen to another one.
- A place that was renamed keeps its old name in the sentence.
- Promise 6 says more than is done: if the setting can't be read later, the last wish stays, and switching can take about 5 seconds.

## Can wait

- An error in the function that receives the messages of Windows may end the app (a guess).
- The same line can be logged every look. The font lacks rarer syllables, Chinese, Japanese and emoji. "Waiting for the first values" is also said when the records can't be read.

## Not checked

The stopper was not made to happen in the running app. Nothing was seen with a real service, several screens or a real game.
