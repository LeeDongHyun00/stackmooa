# redact: verdict 1

**FAIL** for commit `29f69056299e9fb2c310599ea9234edb2c06d9fa`, which contains `main` at `e2d590eadea4b0307cdaab2af84d1e9d21529482`.

The frame holds: a type only this function can make, masking before cutting, settling, counting. But several ordinary spellings let a secret or a project id through that the promises name, sometimes behind a mask that makes the line look clean.

Nothing calls the function yet, so nothing has got out.

## GitHub

All jobs passed for exactly this commit.

## Code review

Two reviewers, each alone: "secrets and personal data in logs" and "security and failures". The reviewers are AI, Claude Opus 5.6, and so is the verifier. Both found points 1 to 5 on their own, and the main case of 6. The verifier ran every example below through the submitted code; all values are made up. 92 more lines were chosen by the verifier: 78 were hidden, the other 14 are rare spellings or kinds nobody promised.

Five breaks of promises 2, 4, 5, 7 and 15, one at a time: the tests noticed all five.

## What stopped the piece, the largest first

1. **Cookies after a flag or an odd sign stay (promise 8).** `named.rs`, `COOKIE`: it only goes on over `name=value`.
   - `set-cookie: a=1; Path=/; HttpOnly, session=zz11; Path=/` becomes `set-cookie: [토큰]; HttpOnly, session=zz11; Path=/`. The same with `Secure`, and in a list `[ 'a=1; HttpOnly', 'session=…' ]`.
   - `Cookie: prefs={"theme":"dark"}; session=abc123def`, `Cookie: a=1; flag; session=…` and `Cookie: theme=dark mode; session=…` keep the session.
   - Unchanged as a whole: `rawHeaders: [ 'Cookie', 'session=…' ]`, `{"cookies":{"session":"…"}}`, `{ name: 'cookie', value: 'session=…' }`.
   - Why: this is how several cookies of a login are written. The count says that something was hidden.
2. **`PRIVATE_KEY=-----BEGIN PRIVATE KEY-----` without quotes breaks the key open (promise 7).** `named` takes `-----BEGIN` away before `shapes` looks for it. A short last line of the key stays. With quotes it works.
3. **A password in an address is half hidden (promise 9).** `address.rs`, `PASSWORD` and `HALF`: `postgres://app:Qw3<rty9!@db/main` becomes `postgres://app:[토큰]<rty9!@db/main`; the same with a quote before a sign. An encoded address (`postgres%3A%2F%2Fapp%3Ahunter%40db…`) and `app:hunter@tcp(db:3306)/main` stay as they are.
4. **One-time codes under their usual names stay (promise 8).** `OTP is 482913`, `OTP 482913`, `{"verification_code":"482913"}`, `{"otp_code":"482913"}`, `482913 is your verification code`.
5. **An unknown project shows (promise 15: "never").** Twenty letters behind `tenant_id=`, `"external_id":`, `"identifier":`, `SUPABASE_REF=`, `tenant … not found` and `db-…`.
6. **Values whose name says they are secret stay (promise 8).**
   - Made of words, behind a colon: `JWT_SECRET: my-super-secret-key`, `x-api-key: my-internal-key`, `Authorization: my-cron-secret`. With `=` the first is hidden.
   - Other usual names: `{"tokens":["…"]}`, `{"passwords":["…"]}`, `secrets=…`, `user[password]=…`, `비번: …`, and `{"key":"DB_PASSWORD","type":"plain","value":"…"}`, where another field stands between.
   - `password: correct horse battery` becomes `password: [토큰] horse battery`.
   - `Bearer: …` and `Bearer <…>` (promise 7).

**What will be looked at next time:** these spellings, their tests, and that ordinary sentences still stay. No list of patterns is ever complete. So promises 7, 8, 9 and 15 should name the spellings they stand for, as the tests list them, instead of "their usual spellings" and "never". A spelling outside that list that turns up later goes on the list below and does not stop the piece.

## Can wait

Made to happen:

- **Text that is left out leaves no sign.** `start ` and then 30,000 letters without a space gives `start` with an empty count, and with one space in front the text is empty. Whoever shows the line takes it for the whole. `Masked` should say that something was cut. The comment at `Masked` says cut parts are counted, which holds only for the cut at 2,000. It is a small change and best made now, before anything calls the function.
- `weak_password:['a` repeated to 20,000 characters takes 1.1 to 1.4 seconds in a release build, and promise 6 says one. The test allows 20 seconds for all pieces together.
- Rarer spellings: `<password>…</password>`, `&quot;password&quot;:…`, `password=&…`, `password=Zebra(Moss)`, `INSERT INTO t VALUES (…)` without names, `vault.create_secret('…')`, `SET app.password TO '…'`, `GET /cb?/secret`.
- Numbers of payment cards and Korean resident numbers stay. The table in `05-security.md` does not name them; the owner of that file should decide.

Named by line, not tried:

- The whole line is copied and cleaned before it is limited. 100 MB took half a second here, so this matters little.
- Phone numbers count as tokens; the submission says so.
- `::ffff:cb00:714d` holds an IPv4 address in hex.
- Teams and Zapier have no test. The random texts of promise 16 hold fewer shapes than it says: no private keys and no keys of other services.

For the pieces that will call it:

- A line that was stored counts nothing when it is sent, because it is masked already. A preview has to count the masks in the text.
- A project stored as `[프로젝트]` cannot become its alias any more.
- "No projects" and "the projects could not be read" look the same to this function. In the second case nothing may be sent.

## Not checked

- Real log lines of Supabase and Vercel: which of these spellings they use is experience, not something that was seen.
- macOS.
- The start of the app: nothing calls this yet. It is measured once, for `home`.
