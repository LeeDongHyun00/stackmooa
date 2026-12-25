# home-design: promises

A drawing, no code of the app: version 3 against version 1. Builder: window. These lines hold for every drawn moment, in both languages and both themes, unless a line says otherwise. "Normal size" means windows from 960×576 to 2560×1440.

**The answer**
1. The first thing on the screen says in one sentence whether the service is all right, and its background shows how serious it is.
2. On a calm day it says what that rests on: how many places are watched and fine, equal to the ticks on the map, and the requests and failures of one named place.
3. In trouble it says what is wrong and how many of how many requests failed, at every size of `--shown` (640×400 to 1920×1080).
   What visitors may notice and what still works, it says for one problem at every size. With two problems the chart goes first, below 1700 px; at 960 px what still works goes, too, and in English at 960×576 what visitors may notice. Whatever goes, a button "More" stands there and opens the place where every sentence stands in full. Whether people understand it is for the jury.
4. One problem has one number and one period in the answer, on the road and in the opened place. Another period always carries its own label. The road from the users to the site says "some fail" on the map, when opened, in the table and in its name for a screen reader; opened, it says where the requests failed.
5. It says when the app noticed, and that the link with the deploy is not certain, at every size. No exception.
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
16. No text is cut or lies on another one, text contrast is at least 4.5:1 and buttons are at least 40 px high, in the 36 windows of `--check`; in the 310 windows of `--shown` nothing in the answer lies on anything, no name lies on a thing, no number stands far from its road, and no road loses its sign.
17. Places come before roads in the keyboard order; an opened place takes the focus and gives it back; a new headline is announced once and a press announces nothing (`--keys`).
18. At 200 % zoom the page scrolls and is not wider than the window (`--keys`).
19. The motion can be stopped, and with reduced motion nothing moves (`--keys`).
20. In the calm moments (up to eight places) and with nine places in trouble the motion takes at most 10 % of one processor core, and a press shows within 50 ms (`--measure`).
21. It runs under the app's security rules without an error in the console.

**Both languages, two problems**
22. Korean and English say the same in every moment.
23. With two problems, both titles, their marks and the times the app noticed them can be read at every size from 960×576.

**What leads somewhere**
24. The second problem, "More", "+n" in the strip of today, the second table of a question and the answers to a question can be pressed and do what they say (`--keys`).
25. An answer to a question says that it stays on this computer and changes nothing in Supabase.
26. At 200 % zoom (640×400) and with an opened place, a failing road keeps its sign and its number. The map keeps a least width and scrolls.
27. The failures and the "usual" of the calm proof come from the data. Without data, nothing is said about them.

**Known gaps of version 3, not promised**
- With two problems some of the answer moves behind "More"; line 3 says at which sizes.
- In small windows up to five quiet numbers leave the map, so that they lie on nothing. They stay in the table, in the name for a screen reader and in the opened road.
- The long shared road from the users to Supabase carries no arrow; the arrows begin where it forks.
- Nothing says whether bars above "usually" are bad.
- The last hour behind the calm proof is made up for the drawing.
- The buttons for an AI, the copy and the documentation, "connect", "settings" and the window buttons are drawn but do nothing.
- The time zone is fixed to the one of the made-up data.
- Never tried: two places of the same kind, long names, a refresh with new numbers while something has the focus.
- Not seen by anyone: the real app window, a real screen reader, a Mac.
