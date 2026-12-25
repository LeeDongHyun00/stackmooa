# records-condensing: what will be true

The second half of the local records (`src-tauri/src/store/`): making longer cells out of old ones, tidying, the usual values, lists of objects. Builds on `records` and `redact` and on the schema of `map-rules`. Nothing is connected to a command or a screen yet.

**Condensing**

1. Minutes become five minutes after 48 hours, and those become hours after 14 days.
2. Condensing changes no sum, no average and no highest value.
3. The finer cells go in the same transaction that writes the longer one. Killed at any moment, nothing is lost or counted twice.
4. Running twice, running after days without the app, or being stopped and started again ends in the same records.
5. A condensed cell remembers how many seconds were really read. Averages are weighted by it, and "was this span read" goes by it.
6. What a condensed cell cannot tell is unknown, not guessed: the lowest value, and the average per cell of a count.
7. Values that arrive late are taken in, and the result does not depend on how they were cut into batches. They wait beside the longer cells until none has come for a day, a week at most. Meanwhile a reading takes for each stretch of time whichever knows more, never both, and counts only the seconds really read, so a time that is not complete does not look complete.
8. Half hours are kept only where at least 80 % was read, are made anew when more arrives, and are never counted on top of an hour or finer cells.

**Tidying**

9. Kept are: hours, days, events and the times the app was on for 90 days, half hours for 35 days, objects for 90 days after they went, log lines for 7 days. An event without an end stays as long as it runs.
10. The daily part runs once per UTC day, however often it is called.
11. After a break of more than two days, and after a clock that went back, only what was already too old at the time before the break is deleted. The new time counts once the clock has run for a full day (24 hours, not until midnight). So a clock that is wrong for less than a day costs no records, also if it is wrong twice in a row. The very first tidying deletes nothing.
12. While the disk is full, tidying deletes nothing and says that it did not run. If a batch begins to wait halfway, it stops there. A single batch of more than 200,000 values never waits: it is given up alone and reported, its cursor is not stored, and nothing else goes for it. This adds to `records` 13.
13. The table of usual values says the same as working them out from the half hours, by the rule of the reference model.
14. Taking in and tidying at the same time lose nothing.
15. A new series does not take over how far a removed one was condensed.

**Lists of objects**

16. "Nothing found", "never read" and "not read for two days" are three different answers. A list counts as complete only if it was read to its end within the last two days.
17. A list goes by its own time; an older one that arrives later replaces nothing that a newer one said. A list from more than 10 minutes in the future is refused, as a fact is.
18. A partial list says nothing about what it does not name, so nothing counts as gone because of it.
19. For every object the first and the last time it was seen are known.

**Log lines**

22. Only text that went through `redact` can be stored as a log line, and only for a service that exists.

**Speed and the first half**

20. With 120 series over 90 days, in a release build on a PC that is not busy, tidying never blocks a reading for longer than 100 ms. The command of `records` 27 measures this too; the submission names size and times.
21. Everything `records` promised still holds, except that lists of objects are now stored. One difference to the model is added to those of `records` 8: for the model a list that was read to its end once stays complete for ever.

**Not promised**

- How soon old records go for someone who opens the app rarely: with breaks of more than two days they go one visit later. After a break of more than 35 days they stay until the app is used again soon after, or for longer than a day.
- A clock that stays wrong for longer than a day.
- If an hour was read only in part and the missing minutes come alone after it was condensed, the one that knows more is kept and the other is lost; the app log says how many. A condensed cell does not say which minutes it holds.
- An object that went and came back has one row; the time in between is not kept.
- The map (places and roads) is still reported as skipped.
