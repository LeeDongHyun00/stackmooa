# home-design: submission 1

- **Piece:** `home-design`, a drawing. Version 3 against version 1. Builder: window.
- **What is judged:** one packed file, `home-design-1.zip` in the folder `design-team/submitted/` of the shared notes. It holds `home/source` and `content`.
- **SHA-256:** `c83ac3f38fb46a0601cac8ee31d9948837b9ca070db8782a698e2a7ca9220520`
- No branch, no commit, no pull request, no part of `main`.

## What is different, and how to see it

Look and idea are those of version 2. Version 3 only repairs what the trial and the builder found in it. The list "was / now" is in `design-team/home-3/concept.md`, new words are in `words.md` beside it.

To see it: unpack, go to `home/source`, set `TOOLS` as its `README.md` says, run `node make.mjs --out <folder>`. `--query "&open=functions@r1"`, `"&today"`, `"&guide"`, `"&table"` or `"&group=Supabase"` opens something, `--size 960x640` changes the window, `--only busy-1` picks a moment.

## Checks, run on the unpacked file

| Check | Result |
|---|---|
| `--check` | 1,883 texts in 36 windows, 0 faults, lowest contrast 5.17 |
| `--shown` (new) | 310 windows, 0 faults |
| `--keys` | 15 of 15 |
| `--measure` | run twice before packing on the same source: 5.7 to 7.9 % of one core while moving, 0.2 to 0.3 % stopped, a press shows after 41 ms at most |

All four now end with exit code 1 on a fault, a value over its limit or an error in the console.

**About `--measure`:** it now waits on an empty page until the browser has settled. Before that, the first case came out at 15 % in five of seven runs, whichever moment was first. Split by process, the page and the graphics process cost the same as always; the rest was the browser setting up its new profile. After the wait every process still counts. Other builds were running on the PC during these measurements.

## Promises

"Broken" means: broken on purpose in a copy, and the check failed.

| Promise | Proven by | Broken? |
|---|---|---|
| 1, 2, 7, 8 | pictures and texts, read by the builder | no test |
| 3 | `--shown`: how many failed is there, what gives way has "More" | no; "More" that does nothing: yes, `--keys` failed |
| 4 | `--shown`: users to site on the map, in the table, opened, for the ear; the rest read | yes for that road |
| 5 | `--shown`: the doubt is there in every window of the two deploy moments; the time read | yes for the doubt |
| 6 | pictures of `unknown-1`, read | no test |
| 9 to 15 | pictures and `map/`, read. For 11 `--shown` also wants a sign on every road that is certain and used | the sign: yes; the rest has no test |
| 16 | `--check`, `--shown` | yes: pale text, low buttons, long names, a small title |
| 17 | `--keys` | yes for the announcement; not for order and focus |
| 18 | `--keys` | no |
| 19 | `--keys` | yes |
| 20 | `--measure` | the limit was lowered to 5 %, and it failed |
| 21 | the app's security rules in `make.mjs`; an error in the console ends every check with 1 | no |
| 22 | `--shown`: the same numbers in both languages, in ten moments, on the screen and in the table; the words read | yes for the numbers |
| 23 | `--check`, `--shown`: nothing cut or covered; that both can be read, read | no |
| 24 | `--keys` | yes for "More" and "+n"; not for the rest |
| 25 | pictures, read | no test |
| 26 | `--shown` at 640×400 and with opened places | yes: a narrower map, 154 faults |
| 27 | `--shown` with two failures and without a usual value | yes for the failures; not for "usual" |

The number comparison of 22 leaves out a lone "1", because Korean writes "1시간" where English says "an hour".

## Not checked, and known weaknesses

- No person and no fresh helper has judged version 3.
- With two problems some of the answer moves behind "More". In small windows up to five quiet numbers leave the map.
- The long shared road carries no arrow. Nothing says whether bars above "usually" are bad.
- The last hour behind the calm proof is made up. The time zone is fixed.
- The buttons for an AI, copy, documentation, "connect", "settings" and the window buttons do nothing.
- Never tried: two places of the same kind, long real names, a refresh while something has the focus.
- Not seen: the real app window, a real screen reader, a Mac.
- Two titles differ from what the app shows today ("배포한 뒤부터 …", "데이터베이스 함수 6개"). The app changes with `home-data` or `home`.
