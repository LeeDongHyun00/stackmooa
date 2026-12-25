# home-design: promises

A drawing, no code of the app: version 2 against version 1. Builder: window. These lines hold for every drawn moment, in both languages and both themes, unless a line says otherwise. "Normal size" means windows from 960×576 to 2560×1440.

**The answer**
1. The first thing on the screen says in one sentence whether the service is all right, and its background shows how serious it is.
2. On a calm day it says what that rests on: how many places are watched and fine, equal to the ticks on the map, and the requests and failures of one named place.
3. In trouble it says what is wrong at every size. How many of how many requests failed, it says in every drawn moment at every size of `--check` with failures, except `busy-1` in English at 1260×660, where only the share is left.
   What visitors may notice and what still works, it says for one problem at 1280×800 and larger, and for two problems at 1920×1080 and larger. Below that one or both go. Whether people understand it is for the jury.
4. One problem has one number and one period in the answer, on the road and in the opened place. Another period always carries its own label. Exception: the road from the users to the site says "some fail", while its opened view, the table and its name for a screen reader say that the failures are unknown.
5. It says when the app noticed, and that the link with the deploy is not certain. Exception: `busy-1` in English drops the second half at 960×576, 960×640, 1260×660 and 1280×800.
6. If something could not be read, the answer says so and never uses the calm form.
7. Open tables are asked about ("on purpose?") and not judged.
8. No text tells how to repair something; there are ways to an AI and to the official documentation.

**The map**
9. All connections are the same kind of road. Request and answer are read from arrows. The failure sits on the answer.
10. No description stands under a place.
11. A place or road that may not exist is transparent and dashed and has a question mark. "Nobody came" and "can't tell" look different, and neither looks like working traffic.
12. Estimates say that they are estimates.
13. Realtime is one line with a head at both ends and no amount.
14. Users reach Supabase directly as well as through the site; no road is drawn that Vercel and Supabase do not have.
15. The same program draws two to nine places; no moment has positions of its own.

**Use**
16. No text is cut or lies on another one, text contrast is at least 4.5:1 and buttons are at least 40 px high, in the 28 windows of `--check`.
17. Places come before roads in the keyboard order; an opened place takes the focus and gives it back; a new headline is announced once and a press announces nothing (`--keys`).
18. At 200 % zoom the page scrolls and is not wider than the window (`--keys`).
19. The motion can be stopped, and with reduced motion nothing moves (`--keys`).
20. In the calm moments measured by `--measure` (up to eight places) the motion takes at most 10 % of one processor core, and a press shows within 50 ms (`--measure`).
21. It runs under the app's security rules without an error in the console.

**Both languages, two problems**
22. Korean and English say the same in every moment.
23. With two problems, both titles, their marks and the times the app noticed them can be read at every size from 960×576.

**Known gaps of version 2, not promised**
- At 200 % zoom (640×400) the failing roads lose their arrows and their number, while healthy roads keep their arrows. The answer still gives the number. The piece `home` has to do better.
- The long shared road from the users to Supabase carries no arrow; the arrows begin where it forks.
- Nothing says whether bars above "usual" are bad.
- The title "right after the deploy" sounds more certain than the small line beside it.
- The last hour behind the calm proof is made up for the drawing: "0 failed" is fixed text and "usual" is the average of that same hour.
- At 960×576 and 960×640 `open-table` shows the question for the first of two tables ("1/2") and no way to the second.
- Events that do not fit into the strip of today are left out without a count; `busy-1` has four and shows two.
- When room is short, the answer drops sentences without a way to reach them; lines 3 and 5 name where.
- Processor share was never measured with nine places or in trouble.
- `--check`, `--keys` and `--measure` notice none of these.
- The buttons for an AI, the documentation, the answers to a question and the second problem are drawn but do nothing.
- Never tried: two places of the same kind, long names, a refresh with new numbers while something has the focus.
- Not seen by anyone: the real app window, a real screen reader, a Mac.
