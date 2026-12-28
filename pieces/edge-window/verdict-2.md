# edge-window: verdict 2

**PASS** for commit `31f40a216ed759f0226ba6a3a1fca9ab3fe32df1`.

Judged by AI (Claude Opus 5.6): the verifier read the changed lines and made the three breaks. Only the points that stopped submission 1 were looked at again.

GitHub: complete run [52273246831](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52273246831), green for this commit.

## What had stopped it

| Point | Now | Put back on purpose |
|---|---|---|
| the window stays over a full-screen program with an old "fine" | `stage.rs` hides it at every look that has nothing to show, whatever is remembered | noticed by `nothing_stays_when_there_is_nothing_to_show_whatever_happened_before` |
| a refused picture leaves the one before it standing | hidden, and drawn again at the next look | noticed by `a_refused_picture_leaves_nothing_standing_and_is_tried_again` |
| shown before the settings are read | off until the first answer; after that the last wish stays | noticed by `nothing_is_shown_before_the_settings_are_read_…` |

The builder also made it happen in the real app: the old code stayed over the game 4 of 5 times, the new code never. The verifier did not repeat that run. It was made with the window code of `f2e285c` and lines for the trial; that code is the same in this commit.

## To do before release

- A second trouble that begins while the first holds the headline does not open the line. A trouble without a finding that ended and came back unseen stays silent. When pictures stop, a trouble vanishes without a word. All three are for `edge-ring`.
- The switch says "on" if the window could not start or has ended, and it is there on macOS. If saving fails, switch and window can disagree.
- In one real run of `2d73dcc` the demo was not in the small window after 15 seconds, and nobody knows why. If it comes again, it has to be found.
- The points under "can wait" of verdict 1 that submission 2 doesn't name are unchanged.

## Not checked

The other repairs from the list (a trouble told once, the line above other windows, a new name) were read, not broken on purpose. The window was not looked at again.
