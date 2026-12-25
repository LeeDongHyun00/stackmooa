# redact: what will be true

One function that hides what must not be stored or sent, in one line of text (`src-tauri/src/redact/`). Nothing calls it yet. The table in chapter 4 of `docs/stage1/05-security.md` is the definition.

**How it works**

1. Masked text has a type of its own, `Redacted`, that only this function can make. Handing over raw text instead does not compile.
2. Characters that cannot be seen are removed first, then the text is masked, then cut to 2,000 characters. Neither a secret nor a mask is cut in half.
3. Masking twice gives the same text as masking once, and the second time counts nothing.
4. The result says how many places were hidden, by kind. It never says "nothing" when something was.
5. A line that never settles is hidden as a whole.
6. A line of any length and shape ends quickly: of more than 20,000 characters only the beginning is read, and no odd line of that length takes longer than a second in a release build.

**What is hidden**, when storing and when sending

7. Tokens of Supabase and Vercel in every known shape, JWTs, what follows `Bearer`, private keys (also when the end is cut off, and with all its lines when they come in one call), and the keys of the other services named in the code.
8. Values with a name that says they are secret: `password`, `pass`, `token`, `secret`, `apikey`, cookies, one-time codes, `비밀번호`, and their usual spellings, also in JSON, in JSON inside JSON and encoded for an address.
9. Passwords in connection strings, whatever stands before them in the line, also an address with a port.
10. The secret part of webhook and deploy hook addresses: Discord, Slack, Vercel, Teams, Zapier, Telegram.
11. Everything after the `?` of an address.
12. Email addresses. Phone numbers that show by their form or by the name in front of them.
13. IP addresses down to /24 (IPv6 /48), also before a path.
14. UUIDs and long numbers in paths.
15. The project ids of the providers. When sending, a known project becomes its alias; an unknown one never shows.
16. Random texts with made-up secrets of all these token shapes, with ports, paths and other addresses around them, let none through.

**What stays**

17. Names of functions, tables, files and errors, ordinary Korean and English sentences, times, versions, durations and status codes stay as they are. The texts that have to stay are listed in `src-tauri/src/redact/tests.rs`, in the tests `ordinary_sentences_stay`, `names_and_error_words_stay` and `numbers_that_are_no_phone_numbers_stay`.

**Not promised**

- Patterns do not find every secret. A key with nothing in front that says so can pass for a name: fewer than 1 in 200 random keys of 24 letters with digits, about 1 in 50 without. A test holds both limits.
- The lines of a private key that come one by one, each in a call of its own: the first is hidden, every later one is judged like any key with nothing in front, so a short last line can stay. Whoever stores log lines has to hand over what belongs together in one call.
- An ordinary word after `token:` or `secret:` without quotes stays, because `token: expired` is an error message.
- Rare spellings around a short or word-like secret, for example `ALTER DATABASE … SET "app.jwt_secret" TO '…'`, can let it through.
- It can hide too much: values in `params: […]` and in a failing row go as a whole, a version of four numbers can be taken for an IP address, and some long names in code for a key.
- Phone numbers count as tokens in the result, because the contract has no kind for them.
- A phone number written as bare digits with no name in front is hidden only in the Korean mobile form.
- Real log lines of the providers were not tried.
