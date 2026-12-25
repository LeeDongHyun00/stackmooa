# redact: what will be true

One function that hides what must not be stored or sent, in one line of text (`src-tauri/src/redact/`). Nothing calls it yet. The table in chapter 4 of `docs/stage1/05-security.md` is the definition.

**How it works**

1. Masked text has a type of its own, `Redacted`, that only this function can make. Handing over raw text instead does not compile.
2. Characters that cannot be seen are removed first, then the text is masked, then cut to 2,000 characters. Neither a secret nor a mask is cut in half.
3. Masking twice gives the same text as masking once, and the second time counts nothing.
4. The result says how many places were hidden, by kind. It never says "nothing" when something was. `is_cut` says that the end of the line is missing.
5. A line that never settles is hidden as a whole.
6. A line of any length and shape ends quickly: of more than 20,000 characters only the beginning is read, and no odd line of that length takes longer than a second in a release build.

**What is hidden**, when storing and when sending

7. Tokens of Supabase and Vercel in every known shape, JWTs, what follows `Bearer` (after a space or `:`, also between quotes or `<…>`), private keys (also when the end is cut off, and with all its lines when they come in one call, with or without a name and quotes in front), and the keys of the other services named in the code.
8. Values with a name that says they are secret, in the spellings that the tests list: passwords (also `비밀번호`, `비번`), `token`, `secret`, `credentials` and API keys, one or many, as `name=…`, `name: …`, `name[…]=…`, between quotes, in lists and objects, in JSON inside JSON and encoded for an address; a name and its value in two fields of one object; secrets made of words behind settings and headers (`JWT_SECRET: my-secret-key`); a password of several words behind `password:`; all cookies of a header or a list; one-time codes behind or in front of their name. The tests are `masks_named_secrets_whatever_they_look_like`, `masks_a_nested_secret_as_a_whole`, `masks_a_secret_to_its_end`, `masks_secrets_behind_less_usual_names`, `hides_every_cookie_of_a_list`, `hides_one_time_codes_under_their_usual_names`, `hides_a_secret_made_of_words` and `hides_secrets_whose_name_stands_in_brackets_or_for_many`.
9. Passwords in connection strings, whatever stands before them in the line, also with a port, with odd signs in the password, encoded, or as Go writes them (`app:…@tcp(db:3306)/main`). The tests are `masks_passwords_in_addresses`, `an_address_in_front_hides_no_password` and `hides_a_password_with_odd_signs_in_an_address`.
10. The secret part of webhook and deploy hook addresses: Discord, Slack, Vercel, Teams, Zapier, Telegram.
11. Everything after the `?` of an address.
12. Email addresses. Phone numbers that show by their form or by the name in front of them.
13. IP addresses down to /24 (IPv6 /48), also before a path.
14. UUIDs and long numbers in paths.
15. The project ids of the providers. When sending, a known project becomes its alias. An unknown one is hidden in the places that `an_unknown_project_never_shows` and `hides_an_unknown_project_behind_other_names` list: in the hosts of Supabase, in paths and behind names such as `ref`, `project_id`, `tenant_id`, `external_id`, `identifier` and `"id":`.
16. Random texts with made-up secrets of all these token shapes, with ports, paths and other addresses around them, let none through.

**What stays**

17. Names of functions, tables, files and errors, ordinary Korean and English sentences, times, versions, durations and status codes stay as they are. The texts that have to stay are listed in `src-tauri/src/redact/tests.rs`, in the tests `ordinary_sentences_stay`, `names_and_error_words_stay` and `numbers_that_are_no_phone_numbers_stay`.

**Not promised**

- Patterns do not find every secret, and a spelling that no test lists can let one through. Known ones: `{"code":"482913"}`, `Enter code 482913`, `secrets: hunter`, `Authorization: hunter`, a cookie without `:` or `=` behind the word, an encoded address that was cut off before its `@`, a value behind a field that is an object itself, and twenty letters of a project with nothing in front that says so. A key with nothing in front that says so can pass for a name: fewer than 1 in 200 random keys of 24 letters with digits, about 1 in 50 without. A test holds both limits.
- The lines of a private key that come one by one, each in a call of its own: the first is hidden, every later one is judged like any key with nothing in front, so a short last line can stay. Whoever stores log lines has to hand over what belongs together in one call.
- An ordinary word after `token:` or `secret:` without quotes stays, because `token: expired` is an error message.
- Rare spellings around a short or word-like secret, for example `ALTER DATABASE … SET "app.jwt_secret" TO '…'`, can let it through.
- It can hide too much: values in `params: […]` and in a failing row go as a whole, a version of four numbers can be taken for an IP address, and some long names in code for a key.
- Phone numbers count as tokens in the result, because the contract has no kind for them.
- A phone number written as bare digits with no name in front is hidden only in the Korean mobile form.
- Real log lines of the providers were not tried.
