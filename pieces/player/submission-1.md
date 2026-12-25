# player: submission 1

- Branch `feat/demo-player`, commit `978dbe5c19f9907acdaaa5170e73b1993c1525eb`, contains `main` at `67f571c` (with `map-rules`)
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/7
- GitHub: https://github.com/LeeDongHyun00/stackmooa/actions/runs/51774244773 and, for the breaks on purpose, https://github.com/LeeDongHyun00/stackmooa/actions/runs/51774244771 (both still running when this was written)

## What is different

"데모로 둘러보기" on the first screen now opens the demo. Rust plays the scenes of `docs/stage1/demo/`, a bar under the home screen steers them, and findings can be put away, called intended and brought back. The home screen itself is the one of `main`.

New packages: `open` (starts the browser) and, through `time`, `num_threads`.

## The tests for the promises that matter most

| | |
|---|---|
| 2, 3, 10 | `the_app_has_exactly_the_scenes_of_the_folder`, `plays_every_scene_step_by_step_to_its_end`, `every_combination_of_every_step_shows_the_screen_of_the_file` |
| 4 to 9 | in `useDemo.test.ts`: "a picture never shows before its words, whichever comes first", "a step whose picture got lost keeps the old words too, says so and is asked for again", "a scene of which nothing comes ends the wait after 8 seconds and says so"; in `Demo.test.tsx`: "a press that Rust refuses says so at the bar, with the reason, until it is read ..." |
| 11 | `the_demo_uses_neither_the_network_nor_the_database` |
| 13 | `same_as_the_window`, `every_finding_of_the_demo_reads_whole_in_both_languages` |
| 14 | `every_link_of_every_scene_opens`, `refuses_everything_that_only_looks_like_them`, `opens_what_was_understood_not_what_was_written` |
| 15 to 18 | `hiding_or_minimizing_the_window_pauses_the_demo`, `a_window_that_is_gone_ends_the_demo`, `a_page_that_loads_again_ends_the_demo_of_the_page_before`, `a_recording_gives_the_window_its_size_and_every_way_out_gives_the_old_place_back`, `the_size_of_a_recording_is_not_remembered_as_the_place_of_the_person` |

**Promise 21:** the scene files are those of `main`; this branch changes none of them.

**Promises 15, 16, 18 and 24, with a real window:**

`node scripts/demo-test/window.ts <empty folder outside the repository> --scenes --hidden`

It builds the app with a name and an identifier of its own, tries it on a desktop nobody sees, closes it, and deletes its data folder and its entry for the login. `--here` shows the window. Without the two options it takes about two minutes, with them about twenty: every scene is played to its end, and a hidden window is thrown away only after ten minutes. Run once here: everything as promised. The page is exactly 1280×800 and centred, every way out gives back a normal and a maximized window, a window moved meanwhile stays, and the console shows no error in any scene.

**Promise 22:** `node scripts/demo-test/under-load.ts` keeps every core busy and runs the test 200 times. Here 200 of 200 passed; the slowest took 372 ms.

Both ran before the last merge of `main`. After it only the type check, lint, clippy and the tests of the demo ran here (28 in Rust, 59 in the window).

## Also changed

Two tests of the update depended on time and failed on a busy machine. They now wait for what happens. They were seen failing when the line they watch over is taken away.

## Could not be checked

- **A real small screen and a real screen reader:** only with stand-ins.
- **Promise 20:** the sizes, languages and colours were looked at in the browser with a stand-in for Rust, before `map-rules` changed some texts. This was not repeated.
- macOS.

## Known weaknesses

- The window trial leaves out two warnings of Tauri about a page that was torn down by loading it again. The trial itself causes them.
- If the scene moves on behind an open drawer, the drawer stays open.
- A question the user types is not masked in the preview. Nothing is sent in the demo.
