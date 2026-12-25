# home-design: verdict 1

**PASS**, for the packed file `home-design-1.zip`, SHA-256 `c83ac3f38fb46a0601cac8ee31d9948837b9ca070db8782a698e2a7ca9220520`. Version 3 against version 1.

The jurors are AI agents playing a role, never people. Model: Claude Opus 5.6. No person has judged this version.

This passes the drawing. It says nothing about the app: `home` gets its own checks, code review and jury, and is measured against this file.

## Checks

Run by the verifier on the unpacked file. They take the place of the common command. There is no `main` to compare with.

| Check | Result |
|---|---|
| Checksum | the one in the submission |
| `--check` | 1,883 texts in 36 windows, 0 faults, lowest contrast 5.17 |
| `--shown` | 310 windows, 0 faults |
| `--keys` | 15 of 15 |
| `--measure` | 6.0 to 8.1 % of one core while moving (limit 10), 0.3 % stopped, a press shows after 40 ms at most (limit 50) |
| Small signs on the roads | 75 pictures in 3.0 seconds, so about 25 a second (24 needed) |

The PC was fully loaded during `--measure`. Load makes these values worse, not better, so they hold. They are not exact.

## Must-keep points

Read by the verifier in the jury's scenes and in nine more: four other moments, nine places, two small windows, an opened road, the guide, the table. No "no".

| Point | Result |
|---|---|
| 1 | yes as far as a drawing can show it: no error in the console, under the app's security rules |
| 2 | the signs and the processor share: yes. First screen within a second, and 60 pictures a second for what opens: not checked |
| 3 | a drawing reads no service |
| 4 | yes, **on one condition**, see point 1 below |
| 5 to 10, 12, 13 | yes |
| 11 | yes. 24 % over 10 minutes stands in the answer, on the road, in the opened place and in the table |

## Votes

| Juror | New version was | Chose | Defects that stop a release, new version | The same, version 1 |
|---|---|---|---|---|
| developer with an online shop | right | new | 0 | 2 |
| owner of a booking service | left | new | 0 | 1 |
| UI and UX designer | left | new | 0 | 3 |
| information designer | left | new | 0 | 1 |
| site reliability engineer | right | new | 0 | 2 |
| accessibility expert | right | new | 0 | 2 |
| writer of interface texts | right | new | 0 | 1 |
| software tester | right | new | 0 | 2 |

**Eight of eight for the new version.** Nobody opened a file outside the packet, and nobody was replaced. The scenes were the eight of `criteria/jury.md` and a ninth with movement as six still moments. The words for the ninth scene are new and were not part of the trial.

What decided it, in the jurors' words: the new version says how much failed, what still works and what it does not know. Version 1 says "Everything looks fine" while two places carry no mark, and gives the time of noticing as the beginning.

## What to fix

Nothing here holds up the PASS. `home` should not take these over. "Jurors" is how many of eight named it; the verifier looked at every line in the picture.

| | Where | What | Why | Jurors |
|---|---|---|---|---|
| 1 | Storage and Database, every calm scene | the tick and "All 6 places we watch are fine" are true only if the app really checks these two. The drawing turns "no verdict" into a tick by itself (`judged` in `truth.js`), counting on data that `home-data` will bring | without that check it is an all-clear for something nobody checked: must-keep point 4, and a "no" for `home`. Three jurors said unasked that this would stop the release | 3 |
| 2 | every opened place | the last line is always faded, also when nothing follows. With the open tables, "Storage Unknown" is pale with half the panel empty below it. The cause: `.sheet::after` lies over the last line even where nothing scrolls | it looks cut off. `--check` does not see it, because it reads the colour of the text and not what lies on it | 8 |
| 3 | open tables, the list of today | the newest event (3:05 PM) is the hidden one; "+1" does not say so | the owner misses what came last. It is on purpose in the code: the least serious goes first. Then say what is behind the number | 6 |
| 4 | 960 × 640, bottom | the title of the list is gone and "Play arrows" is a bare triangle | both have to be guessed. The concept says the words go only where one event would not fit; here there is room | 8 |
| 5 | small window, and Korean in trouble | the line "Site itself opens" almost touches the buttons | crowded where the owner reads under stress | 8 |
| 6 | "3 per min" before Auth, with an opened place and at 960 × 640 | the number lies across the edge of the road | hard to read; `--shown` calls it clean | 8 |
| 7 | between Users and Site | the label runs over the edge of the Vercel field | untidy | 8 |
| 8 | something unknown, right of Functions | "Count unknown" stands between the dashed lines, elsewhere beside the road. "3 per min" right below "Edge Functions" reads as its number | the most crowded spot of all scenes | 7 |
| 9 | the long shared road | no arrow and no number until it forks (named in the submission) | it looks unused, and this is how users reach Supabase | 7 |
| 10 | open tables, the explanation | the most important sentence is among the smallest, with "Row Level Security" and "public key" unexplained and empty space below it | the owner who does not write code does not follow it | 7 |
| 11 | the moving dot | so small that two of six moments show no movement | the movement says almost nothing | 7 |
| 12 | trouble, Site to Functions | "24% fail" replaces the number of requests | how much is hit can no longer be seen on the map | 6 |
| 13 | trouble, healthy roads | arrows thin and pale | the direction is hard to see | 6 |
| 14 | opened Functions, server errors | the small chart is a few pixels high | no course can be read. The scale is now honest; a larger chart would keep it so | 6 |
| 15 | Users to Site in trouble | "Some fail" beside a ticked Site | it takes a moment to see that the failure lies behind it. The opened road explains it well | 5 |
| 16 | more traffic than usual | the dashed line in the chart has no word, unlike on the calm day. The list says "5×", the headline "7.5×" | the list keeps the number of its moment. Say so, or it reads as two numbers for one problem | verifier |

**Not taken over from the jurors:**
- "No button to repair the missing access" (5) and "no way to roll back" (1): the app never says how to repair. A way to the official documentation, as in trouble, would be allowed where something could not be read.
- "There is ample room" for the second event of the open tables: false at 1280, its sentence does not fit.

## Where the owner's reference is still better

Noted by the verifier alone, without a vote. The jurors did not see it.

- One press on "login" or "payment" leaves only that path and fades the rest. Nothing like it here.
- The roads are lines in a strong colour that end at a place, with the arrow on the line. They are quicker to follow than white roads on a pale ground.
- Response time and error rate of the whole service stand at the top on a calm day, too. Here the calm day shows one place.
- The map has more air, and larger things for its size. It can be zoomed.
- In the chosen picture the roads are carved into the ground and the places are basins. The new version has flat white roads and plates. The jury did not mind; whether the owner does, only the owner can say.

## Not checked

- No person has judged it, and all jurors are one model with the same blind spots.
- Nobody saw real motion, only still moments. The change from calm to trouble was not judged.
- The jury saw the open tables, something unknown and an opened place in English only, and the small window with one problem only.
- The first screen within a second, 60 pictures a second for what opens, the real app window, a real screen reader, a Mac.
- The verifier broke no promise on purpose: a drawing gets no code review. What the submission says about its own breaks was not repeated.
- What the submission itself calls never tried: two places of the same kind, long real names, a refresh while something has the focus.
