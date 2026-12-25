# redact: submission 2

- Branch `feat/redact`, commit `0fadf8618530d6cb847722300960c11212729695`, contains `main` at `67f571c`. The repair is commit `ab3df44`.
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/13
- GitHub: https://github.com/LeeDongHyun00/stackmooa/actions/runs/51774243554 (still running when this was written)

## The points of the verdict

Every example of the verdict is in a test. All of these tests failed before the repair.

| Point | Now | Test in `src-tauri/src/redact/tests.rs` |
|---|---|---|
| 1. Cookies | A part of its own, `cookies.rs`: all of a header or a list goes, whatever stands between the cookies, up to the next header, the closing quote or the first word that is no cookie | `hides_every_cookie_of_a_list` |
| 2. Private key behind a name | Private keys go before everything else, also those of PGP | `hides_a_private_key_behind_a_name` |
| 3. Password in an address | Odd signs, encoded addresses (also twice) and the way Go writes them | `hides_a_password_with_odd_signs_in_an_address` |
| 4. One-time codes | More names, and the code in front of its name | `hides_one_time_codes_under_their_usual_names` |
| 5. Unknown project | More names in front of it. Promise 15 names the places and no longer says "never" | `hides_an_unknown_project_behind_other_names` |
| 6. Secrets made of words, other names | Settings and headers with a `:`, several words behind `password:`, plurals, names in brackets, `비번`, two fields of one object in either order, `Bearer:` and `Bearer <…>` | `hides_a_secret_made_of_words`, `hides_secrets_whose_name_stands_in_brackets_or_for_many` |

Each of these tests except the one for private keys also lists ordinary texts that stay, for example `JWT_SECRET: missing`, `token: refresh_token_not_found`, `max_tokens=4096` and `"tokens":{"input":1500}`. The older lists of texts that stay are unchanged.

Promises 7, 8, 9 and 15 now name the spellings and the tests that list them.

## Also repaired, from "Can wait"

- **`Masked` has `is_cut`**: the end of the line is missing. Test: `says_when_something_was_left_out`.
- **No odd line takes a second any more** (promise 6). `weak_password:['a…` took 1.16 seconds here; now the slowest of 47 such lines takes less than 0.13 seconds in a release build. Command: `cargo test --release --lib no_line_takes -- --ignored --nocapture`.
- The random texts of promise 16 hold private keys and seven of the new spellings. They found three faults in the repair itself, which are repaired.

Changed expectations in older tests: three lines about `Set-Cookie`, where more is hidden than before.

**Not in the verdict:** `main` came in, and with it two changes outside this piece. A test in `net/only_get.rs` took the word "include" in a text for the instruction; it still finds a real `include!`. Two tests of the update no longer depend on time.

## Could not be checked

- Real log lines of Supabase and Vercel.
- macOS.

## Known weaknesses

- No list of spellings is complete. "Not promised" names those that were tried and still get through.
- It hides more than before: behind `Cookie:` a sentence with `;` and `=` in it, and behind `password:` up to 24 ordinary words that no message begins with.
- The other rare spellings of the verdict, payment cards and resident numbers were left as they are.
