# redact: submission 1

- Branch `feat/redact`, commit `29f6905`, contains `main` at `e2d590e`
- Pull request: https://github.com/LeeDongHyun00/stackmooa/pull/13
- GitHub: all jobs passed, https://github.com/LeeDongHyun00/stackmooa/actions/runs/51766794105

## What is different

New: `src-tauri/src/redact/`, one function that hides secrets and personal data in a line of text before it is stored or sent. It uses the crate `regex`. Nothing calls it yet, so the app looks and behaves as before.

Whichever of `redact` and `records` is merged second brings the function that stores `&Redacted` lines in `log_sample`. **This submission does not contain it**, because `records` is not in `main`. It comes with `records-condensing`, which waits for both.

## Promises

| | tests in `src-tauri/src/redact/tests.rs` |
|---|---|
| 1 | the `compile_fail` example at `Redacted` in `mod.rs` |
| 2 | `removes_what_cannot_be_seen_before_masking`, `cuts_only_after_masking`, `does_not_cut_a_mask_in_two` |
| 3 | `masking_twice_is_masking_once` (6,000 made-up lines, seed `0xd1ce`) |
| 4, 5 | `counts_every_kind`, `counts_only_what_was_not_masked_yet`, `an_endless_word_counts_as_hidden`, `a_line_that_never_settles_is_hidden` |
| 6 | `long_and_odd_lines_take_no_time`, `leaves_out_the_end_of_an_endless_line_without_halving_a_word` |
| 7 | `masks_tokens_of_every_shape`, `hides_a_private_key_whose_end_was_cut_off`, `masks_long_keys_with_slashes_or_without_digits` |
| 8 | `masks_named_secrets_whatever_they_look_like`, `masks_a_nested_secret_as_a_whole`, `masks_a_secret_to_its_end`, `masks_secrets_behind_less_usual_names`, `masks_values_without_their_names` |
| 9, 10 | `masks_passwords_in_addresses`, `an_address_in_front_hides_no_password`, `masks_webhook_addresses_behind_their_host` |
| 11 to 14 | `removes_what_follows_the_question_mark`, `removes_an_odd_query_too`, `masks_emails`, `masks_phone_numbers`, `masks_whatever_is_called_a_phone_number`, `shortens_ips`, `an_ip_shows_neither_before_a_path_nor_in_a_name`, `masks_ids_in_paths` |
| 15 | `a_known_project_gets_its_alias_only_when_sending`, `an_unknown_project_never_shows`, `a_known_id_inside_a_longer_word_is_not_that_project` |
| 16 | `no_secret_survives_in_random_text` (3,000 texts, 24 shapes, seed `0x5eed`), `keys_alone_are_nearly_always_found` |
| 17 | `ordinary_sentences_stay`, `names_and_error_words_stay`, `numbers_that_are_no_phone_numbers_stay` |

On this PC: all tests of `redact` and its unit tests, clippy, fmt. A longer run with other seeds (60,000 lines, `0x1226`; 60,000 texts, `0x1225`) found nothing either.

## Could not be checked

- **A private key whose lines come one by one.** This piece alone cannot keep a short last line out. The pieces that will read the logs of Supabase and Vercel have to hand over what belongs together in one call. None of them exists yet, so nobody does it today.
- Real log lines of the providers: only made-up ones and ones written by helpers were tried.
- macOS.

## Known weaknesses

What "Not promised" says. The largest: a key with nothing in front that says so can pass for a name, and nobody can list every spelling around a short secret. It can also hide too much. `docs/stage1/05-security.md` does not name the rows for phone numbers and named secrets yet; the pull request has the wording for whoever owns that file.
