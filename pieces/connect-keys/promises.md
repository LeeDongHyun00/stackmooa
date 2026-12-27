# connect-keys: promises

1. A key goes from the window to Rust once and is kept only in the vault of Windows. It is in no file of the app, no answer to the window, no log and no error.
2. A key that opens everything or belongs to something else (a service role key, a password, a key of the other provider) is refused before anything is sent. One exception: a password of exactly 24 letters and digits looks like an older Vercel token and is sent to Vercel.
3. If a key can't be kept or its row can't be written, nothing half-done stays behind.
4. Taking a key away removes it from the vault first. The records stay, and the same project goes on under its old name when a new key comes.
5. Removing a service leaves no key, setting or record of it on the PC.
6. A new key takes the place of the old one without losing the service. An answer that comes late never overwrites a newer key.
7. "The permission is missing" and "it could not be checked" are two different answers, and each is said only of the key and the organization it was tried with.
8. No internet, no answer from the provider and a refused key are told apart. Only the last one blames the key.
9. Nothing is called read or fine before it was read.
10. Vercel and Supabase are only read.
