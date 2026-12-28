# new-look: draft 1 beside today's app

**PASS: eight of eight chose the draft.** Draft: local commit `73f6af3`. Today's app: `ee2c522`. This is a draft of a look, not a piece for `main`.

The jurors are AI agents (Claude Opus) playing a role, not people. The verifier is an AI too (Claude Opus 5.6). Everything was Korean, with made-up data. Nobody saw motion. The small sizes at the edge of the screen were not compared, for today's app has none.

## The points, before the jury: all yes

From the eight pictures and the running draft: 63 more pictures, both sizes, light and dark, double text, the three other kinds of service.

| Point | | From |
|---|---|---|
| 1. Four states told apart without reading (13) | yes | green, amber, red and grey ground, also 260 wide |
| 2. All roads alike, arrows for direction (7) | yes | |
| 3. Only the name under a place (8) | yes | |
| 4. What may not exist is see-through and dotted (9) | yes | edge functions, realtime |
| 5. One trouble, one number, one period (11) | yes | 30 of 124, "last 10 minutes", also in the table and the card |
| 6. Nothing unread looks fine (4) | yes | but see defects 5 and 6 |
| 7. Never how to repair (5) | yes | |
| 8. Three equal answers (12) | yes | that is why this screen has no filled button |
| 9. Sizes, one accent, one filled button | yes | measured; words at least 5.2 to 1 |
| 10. No scrollbars; double text | yes | with double text the map gives way to the ring, and the time of the last check goes from the head |
| 11. Three other kinds of service | yes | |
| 12. Light and dark | yes | |
| Shows how the services really work (10) | yes | roads as in the facts; but see defect 4 |

Nothing but the design gave a side away: same sizes, no frame, no metadata.

## The vote

| Draft | Today | No difference | `STOPS RELEASE` for the draft | for today's app |
|---|---|---|---|---|
| 8 | 0 | 0 | 0 | 8 |

No losing votes. The reasons were nearly the same everywhere: the draft says what users notice, since when, what still works and what isn't known, and it says "Supabase isn't answering" where today's app says "What we checked is fine". Nearly all added that they prefer today's app in scene 3 and for its numbers.

**The vote leans on scene 4.** All eight name today's headline there first. How the vote would go without it isn't known.

## Defects of the draft, gravest first

All were called minor. "True" means seen in the picture.

1. **Opened place: "not known whether the deployment is the cause" is gone,** while the ring points at "3:01 deployment" where the red begins. The deployment's name is gone too. True, 6 jurors. That sentence must stand wherever the deployment does.
2. **Open table: the second table has no name,** only "first of 2". True, 8.
3. **Open table: no way to the AI, the official page, the day or the table.** True, 8. That it doesn't say how to close the table is right (point 5).
4. **Open table: the Data API looks healthy.** Today's app marks both. True, 4. Which of the two is right follows from the model, not from the look.
5. **No answer: "고장이라는 뜻은 아니에요" can be heard as "it isn't broken".** The app can't know. True, 2.
6. **No answer: the rings of the four unread places are mostly teal,** because 40 of 60 minutes were read. True, 4.
7. **"주문도 서버 함수를 지나가요" raises the greatest worry and leaves it open:** are orders failing? If that isn't known, it has to say so. True, 4.
8. **Opened place: the ring is hard to read.** "Now" beside "an hour ago", no legend, all red marks alike however many failed. True, 8.
9. Opened place: no link to the deployment or its log, which today's app has. True, 5. "요청도 줄었어요": nothing else was said to fall. True, 2.
10. Rings under the places aren't explained and pass for decoration. True, 8. On the plates their ticks reach only 2.2 to 1 in dark and 2.3 to 1 in light (measured).
11. The `?` between storage and database stands there without a word, also on a calm day. True, 8.
12. Red cross between users and site without a word, while the text says the site opens. True, 3.
13. Calm: nothing says that all six places were checked, and healthy places have no sign. True, 4.
14. Calm: the token runs out in six days, but not what stops then. True, 8. "오늘 있었던 일" says it.
15. "1시간 알림 끄기" doesn't say whether only this trouble or everything is silent. True, 1. That it stands beside the main button: taste, 3.
16. At 960 x 640 the official page is missing. True, 1.
17. Two buttons with only a sign. True, 4. They have a name when pointed at.
- **Taste, or chosen on purpose:** the alarm colour on the whole ground (all 8 say the broken place stands out less), no numbers on the roads (8), "구석에 두기" as the strongest button (6), empty room (2).
- **False:** the names of rows and areas are too pale in dark. Measured at 7.3 to 1 or more.

## What today's app does better

1. **Numbers one can see:** 24 % now and 0 % before, at once and without a press.
2. **Its bar chart.** It shows the jump and how many failed in each minute. The ring shows only when.
3. **Open tables:** both by name, three answers for each, AI and official page beside them.
4. **Requests on the roads.** On a busy evening the draft's map looks like on a calm one; in today's app one sees where it is.
5. **"요청 수 모름" in words** where the draft has only a `?`.
6. **A check mark at each healthy place,** and "all 6 places".
7. **What happened today** stands at the bottom, without a press.
8. **Links to the deployment and the log** in the opened place.
9. The broken place stands out more, because only the band is red.
10. A button that stops the arrows. Whether the draft needs one couldn't be seen.

## What this says about `main`

Not part of the vote, but true and in the app now:

- **"확인한 곳은 괜찮아요" is the largest sentence while four of six places are unread.** All eight call it a release stopper. The rule asks for it (`docs/stage1/02-data-format.md`, headline 5), so moving the judging to Rust would carry it on. It needs a decision whichever look comes (points 4 and 15).
- At 1280 x 800 and larger the map is 16 pixels too wide, so two scrollbars always stand there. Measured.
- Traffic evening: "6.6 times" above and "got worse: 5.1 times" below, without a period; the chart beside "1.3 s" shows requests, not time.
- Opened place: "5 minutes" and "10 minutes" in one line; "0 %" and "rare" for the same hour.
- No answer: one "last check" for everything; ten things here, four places there; no way to read again.
