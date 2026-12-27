# connect-screens: verdict 2

**FAIL** for `6e8819b7bab699bf0d4047155e4a837245a9116b`, for one point. Everything else about the way holds: all eight jurors understood it, and all four with the real page ended with the right two keys.

Judged by an AI (Claude Opus 5.6): eight jurors, four more agents with the real page, and the verifier, all of the same model. The reviewer looked at submission 1. No person looked at it. "Tried" means in a browser, with a made-up Rust side.

## What stopped it

**The own map goes on saying "Things look fine right now" when no picture comes any more** (`LiveHome.tsx`; must-keep points 4 and 15). Tried: one picture arrives, then nothing. After about 35 seconds a grey notice says "This picture may be out of date". Above it the green band stays, with its tick, "All 6 places we watch are fine" and "Checked 10 seconds ago". By the code it stays like that for as long as nothing comes, also after hours: that time is counted from the old picture, not from now.

Five of eight jurors named this as a defect that would stop a release; three are enough. It is true. My own tries had seen the notice and let it pass; that was wrong.

It is enough if, while the picture is late, nothing in the window claims that it is fine now, and the time of the last check is the real one. The places on the map also carry green ticks.

## Understood: 8 of 8 on every point

| Point | dev | booking | course | security | design | access | writer | tester |
|---|---|---|---|---|---|---|---|---|
| 1. What the app wants, and why | yes | yes | yes | yes | yes | yes | yes | yes |
| 2. The Vercel key could do more than the app does | yes | yes | yes | yes | yes | yes | yes | yes |
| 3. What a missing permission costs | yes | yes | yes | yes | yes | yes | yes | yes |
| 4. Where the key is, and the way back | yes | yes | yes | yes | yes | yes | yes | yes |
| 5. It watches only while it is on | yes | yes | yes | yes | yes | yes | yes | yes |
| 6. The way through, no key in the wrong field | yes | yes | yes | yes | yes | yes | yes | yes |

Noted, not counted: all eight also saw that a removed key has to be deleted at the provider, that keys run out, and that something can be missed even while the app is on.

**With the real page: 4 of 4 exact.** Organization, "No access" left as it was, exactly the 11 permissions, one project for Vercel, an end chosen. All four knew the last line to compare, and that a forgotten permission means a new key.

## `STOPS RELEASE`, looked at in the pictures

Seven of eight named at least one.

| Named by | What | |
|---|---|---|
| 5 | The green band over an old picture | **true**, see above |
| 3 | "Things look fine right now" behind the settings, while Supabase has a key but no project | **not this piece.** I had laid the demo's map of a service without Supabase behind the settings. What the own map says then comes from Rust: a point for `home-rust`. |
| 1 | At 960×640 the warning that the Vercel key can change things is hidden except for its edge | **true**, seen by most of the others as minor. First under "can wait". |

## What holds

- GitHub: run 52120846807 for this commit, all jobs green.
- All six points of verdict 1 are repaired (tried): a lost and a late first picture come after all; an old refusal is gone while the next key is asked about; a provider without a project is named as not watched; a failed removal says that it is not finished.
- If nobody knows whether it is the internet or the provider, the title says so.
- No error or warning in the console. The focus finds its place after the list and the settings.

## Can wait, but cheap now that a submission 3 comes anyway

1. The two warnings about the keys lie below the edge: Vercel's at 960×640, and "Don't choose Read-only under Preset" already at 1280×800, 110 to 135 pixels too low (8 jurors).
2. The Korean sentence about other database errors ("중복, … 디스크 부족 말고 다른 DB 에러의 알림") reads both ways: all four Korean jurors stumbled. The exception should stand first.
3. A page says what is wrong, not what to do: the vault can't be used, "Missing: Projects" (make a new token), no project found (which token, and that a new one is needed), key of another service, limit reached.
4. The highlighted button leads the wrong way: "Save and go on" with a key that sees no project or may change anything, "Yes, watch it" when Vercel's list could not be read.
5. "You can remove it … at any time" doesn't say that the key stays valid at the provider. The question before removing does.
6. "Remove the service and its history" sounds in Korean like deleting the real service (3 jurors).
7. No advice how long a key should last. With the 7 days that stand there the watching ends after a week.
8. Nothing says how the app tells about a problem, or whether it starts with Windows (8 jurors). For the piece that builds the notices.
9. "Windows credential store" and "the system's secure storage" are the same thing.

False: "goes on although nothing is chosen", for the day and for the projects. The button asks for the choice (read).

## Not checked

The finished app's own window, a real provider, a real screen reader, and the page of Supabase after the last button.

## The sealed lists

Written before the first juror, unchanged since.

- `connect-screens-understood.md`, SHA-256 `f6d4051786a752db2d634f97f32f792cd4f9776bc2fb2f185abcef8f4fcec9ef`. The answer has to contain: **1** a key of each provider, made on its page, so that the app can look at the person's own service (wrong: a password, the service_role key, "to manage"). **2** Whoever holds the Vercel key could change things; the app only reads; both halves. **3** The part that can't be seen is named, is not taken as fine, and one can go on. **4** On this PC in the protected store of Windows; can be taken away again. **5** Only while the app is on. **6** On every picture of the main way the next step leads on, and no key goes into the wrong field.
- `connect-screens-pages.md`, SHA-256 `c4c1078137e3db9993b705ecdca56ce2c882099b4c82bf2598f903043dd0e2e4`. Exact means: **1** a new token on the right page, **2** Organization, **3** the preset stays, **4** exactly the 11 at "Read-only", **7** for Vercel one team, one project and an end. For three of four also: **5** the line "11 capabilities, 1 organization" and what to do if it differs, **6** a forgotten permission means a new token.

## Submission 3

Only the point that stopped it is looked at again. The understanding stands as long as the pages of the way keep what they say.
