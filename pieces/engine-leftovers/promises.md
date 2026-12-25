# engine-leftovers: promises

Branch `fix/engine-leftovers`, on top of `records-condensing` and `home-data` (both not in `main` yet). Builder: engine. Small points from the verdicts on `records` and `player`, and what `home-data` changed for the engine.

**Requests**
1. A read asks at most as often as `tries` of its collector says, for every collector the clients can send. The waits stay 2 and 8 seconds. No file may want more tries than there are waits.

**Secrets**
2. The name of the key of the chosen AI counts among the names in use. The row survives starting over; if it is lost, the names count as not known.

**A lost or broken file**
3. If the database file is gone and its `-wal` or `-journal` still holds something, that goes aside under a `.broken-…` name and is never deleted. The names of the secrets then count as not known, for good, also if the app dies at any point in between. `started_over` tells it. Leftovers of zero bytes are nothing lost.
4. Whatever byte in the head of the first page is damaged: the file opens, was written by a newer version, or is called broken and can be started over. It never ends in a general error.
5. A part of the disk that can't be read makes the file "broken" only if the operating system names a damaged disk. A file that is held for a moment is not called broken.

**What was on**
6. Minutes in which the app ran but could not write do not count as "app was off", neither while writing fails nor afterwards. A real pause still does.
7. A reading may promise to be good for three days at most (three times the longest pause between two regular reads). A batch with more is refused.

**Start at login (Windows)**
8. The two places, for this user and for all users, are judged each by itself. If one of them starts this app, the answer is "on", also if the other is switched off. What the person switched off is never switched on again.

**Recording the demo**
9. A window that already has the size of the recording is moved to the middle, once, and returns to its place afterwards.

**With `home-data`**
10. An event keeps the source it was given. A place nobody has tried to read has no "since when". The store still answers like the model.
