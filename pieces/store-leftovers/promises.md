# store-leftovers: what will be true

Repairs to how the app opens its database, reads its settings and starts at login (`src-tauri/src/store/`, `settings.rs`, `autostart/`, `errors.rs`, `logs.rs`). Built on `records`.

**Start at login**

1. Switching it off is answered with an error, and a line in the app log, if afterwards the state in the system cannot be read. "Switched off" is only answered if it is missing or turned off there. The wish to have it off is stored all the same.
2. If the state cannot be read when the settings are shown, the app log says so. The switch shows "off", as before.

**Settings**

3. A stored setting the app cannot understand is told apart from one that was never stored. The app log names the setting, never its value.
4. If the stored setting for starting at login cannot be understood, the app does not register itself.
5. If one setting cannot be understood, the others keep what the user chose, and this one shows its default (starting at login: the real state of the system).
6. If the mark "names of secrets may have been lost" cannot be understood, it counts as set, so no token is deleted because of it.

**Database file**

7. A database file of 0 bytes is refused as damaged, with a backup beside it and without. It stays 0 bytes, and the backup is not touched.
8. The app can start over from such a file as from any other damaged one.
9. A start without a database file still makes a new one. If the app dies at any step of making it, the next start does not call the data damaged.

**Errors**

10. When a command answers with a storage error, the app log has a line with the cause. The line holds no path of the PC and no stored value; the window gets neither, as before.

**Not promised**

- The switch cannot show "unknown": the contract with the window has only on and off.
- A database cut to another length than 0 is found only as far as SQLite's own check finds it.
- That a refused file keeps every byte is promise 17 of `records`.
