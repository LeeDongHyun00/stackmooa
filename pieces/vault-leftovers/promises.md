# vault-leftovers: what will be true

Repairs to the storage of tokens in the vault of the operating system (`src-tauri/src/secrets/`). No command uses it yet, so nothing changes for a user.

1. A save that reports an error leaves no entry in the vault once the vault works again and the next save or cleaning has run.
2. If the caller goes away before a save has begun, nothing is saved.
3. If the caller goes away while a save runs, its entry is removed again.
4. If the caller goes away after the vault has answered but before the answer was read, the entry is removed again.
5. Promises 2 to 4 hold for an AI key as well, and against the real vault of Windows with at least 600 saves given up at random moments. Each of the three moments is hit at least 20 times; the submission names the counts.
6. An entry whose name the caller has received is never taken back.
7. If removing such an entry fails, the app log says so with the kind and the start of the entry's id, and it is tried again with the next save or cleaning. The line holds neither the whole id nor the full name of the entry.
8. A removal, and the cleaning of leftovers, is done even when nobody waits for the answer. A read nobody waits for is skipped.
9. Cleaning goes on after an entry that could not be removed, and counts it.
10. Without the complete list of names in use, cleaning removes only entries whose name nobody ever got. It never removes an entry written since this start or an AI key, if somebody got its name.
11. A clock up to 5 seconds behind does not end a token that was just pasted.
12. "Is being saved", "has been saved", "expired" and "unknown" are four different answers for a checked token.
13. A store that refuses is asked once for each save, not again and again, and its reason is kept. If only reading the value back is refused, removing it is tried once.
14. "Saved" is only said when the same value was read back, and "removed" only when the entry is gone, also when the store loses a change within 150 ms after it.
15. A value that begins with 30,000 times `Bearer ` does not end the app.
16. No value of a token appears in the app log, in an error or in anything printed for debugging.
17. The tests touch only entries they made themselves and leave none; one that stays makes a test fail.

**Not promised**

- A change that the store loses later than 150 ms after it is not noticed.
- If a save fails, the removal fails too, and the app ends before the next attempt, an AI key can stay. Only the app log names it, because the database has no place for its name yet. If the app is killed between the write and the answer, not even the log names it.
- A locked vault and a refused dialog of the real system: tried with a stand-in only.
