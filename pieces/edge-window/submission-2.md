# edge-window: submission 2

- **Branch:** `feat/edge-window`, **commit** `31f40a2`, which contains `main` (`2bf8b84`). New since submission 1: `2d73dcc` and `f2e285c`, only in `src-tauri/src/edge/`, and the merge of `main`. The only conflicts were the generated design pages, which are built again.
- **Pull request:** https://github.com/LeeDongHyun00/stackmooa/pull/36
- **GitHub, complete run:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52273246831, passed
- **GitHub, the real app:** https://github.com/LeeDongHyun00/stackmooa/actions/runs/52267739592, all 55 checks passed on both versions of Windows. It ran on `f2e285c`, before the merge; `edge/` is the same since

What isn't named here stands as in `submission-1.md`.

## The stopper

You were right, and it came with my last repair before submission 1. What stands on the screen is now known in one place, `edge/stage.rs`, behind a small interface. If there is nothing to show, the window is hidden at every look, whatever is remembered. The same place hides it after a refused picture.

**Made to happen in the real app:** a program changes the resolution and fills the screen in the same moment, three times; and the switch goes off while Windows tells of changes, three times.

| Code | Game | Switch |
|---|---|---|
| `06af3d5`, [run](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52265093246) | stayed 4 of 5 times (in a sixth the game did not get to the front) | stayed 6 of 6 times |
| `2d73dcc` and `f2e285c` | gone every time | gone every time |

## The breaks that nobody noticed

I made them again, and each now fails its own test:

| Break | Noticed by |
|---|---|
| nothing to show, but the window stays | `stage.rs`: `nothing_stays_when_there_is_nothing_to_show_whatever_happened_before` |
| a refused picture leaves the one before it standing | `stage.rs`: `a_refused_picture_leaves_nothing_standing_and_is_tried_again` |
| the window shows itself before the settings are read | `wishes.rs`: `nothing_is_shown_before_the_settings_are_read_…` |

## Also repaired from your list

- The same trouble no longer opens the line again and again: `two_troubles_in_turn_are_told_once_each_…`, `a_trouble_that_comes_back_much_later_is_told_again_…`
- A line that opens, or whose sentence changes, comes above other windows that are always on top: `a_line_that_opens_comes_above_all_other_windows`
- A renamed place has its new name: `a_place_that_was_renamed_is_called_by_its_new_name`
- Promises 4 and 6 now say what is done.

## Run here

On the merged state: the 91 Rust tests of `edge`, the settings, the home picture and the contracts, clippy and fmt; the type check, lint and `App.test.tsx` of the window; the check of the stage 1 papers. Another AI reviewer, who did not write it, read `2d73dcc` and found no way left for something old to stay. What else it found is repaired in `f2e285c`, except the line over a film, below.

## Not repaired; the switch is off until then

- A second trouble while the first holds the headline; a trouble without a finding that ended and came back while nothing could be seen; the sentence when pictures stop. All three belong to what the line says, and that is `edge-ring`.
- The switch says "on" if the window could not start, and is there on macOS.
- The place: a failed save is only in the log, and names of screens can change hands.

## Known weaknesses, new or changed

- A line that opens can now come above a full-screen program that is itself always on top, if another window is in front.
- For about a second after a game lowers the resolution, the small window can still be seen: the screens are asked for without waiting.
- **The lost press of submission 1 is most likely explained:** in a later run the mouse stood in the middle of the screen instead of on the ring. The machine had moved it.
- **Not explained:** in one real run of `2d73dcc` the demo was not in the small window 15 seconds after the demo button was pressed. I can't tell whether the page took the press. The probe now tells the two apart, and the run after it passed.
