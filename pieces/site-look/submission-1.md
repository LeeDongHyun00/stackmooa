# site-look: submission 1

Branch `feat/site-look`, commit `2275edf`, [PR 37](https://github.com/LeeDongHyun00/stackmooa/pull/37). Risk: high.

GitHub: complete run [52280080101](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52280080101), green.

## What is different

The first half of `own-site`: one look at the user's site and what its answer means. It stands on `main` alone and has its newest state merged in, without a conflict. About 1,100 lines of program in `src-tauri/src/probe/`, and nothing calls them yet: `mod.rs` says so with one `expect(dead_code)`, which `feat/own-site` takes away. A good order to read:

1. `public.rs`, `wire.rs`, `certificate.rs`: which addresses, how it is asked, whose certificate. This is where harm could be done.
2. `prober.rs`, `site.rs`, `control.rs`, `domains.rs`: tries, redirects, what an answer means, and whether there is internet.
3. `files.rs`: files that should not be public.

In `net/only_get.rs`, which belongs to connect, the files that open connections are exempt by name. connect agreed to it on condition that no key gets there, that they only ask with GET, and that private addresses are refused. `the_source_only_asks` in `probe/tests.rs` reads their source instead. `Cargo.toml` names libraries for certificates and names.

An automatic review on GitHub found that the site's own wish how long to be left alone (`Retry-After`) was lost, so it was asked again after a minute. Repaired in `wire.rs`: `a_site_that_says_how_long_to_wait_is_left_alone_for_so_long`.

## Promises

`cargo test --lib probe:: net::only_get`. The tests open servers of their own, with certificates of their own.

| Promise | Test |
|---|---|
| 1 | `a_failure_is_tried_three_times…`, `two_pages_decide_whether_there_is_internet` |
| 2 | `a_wall_is_neither_open_nor_broken` in `site.rs`, `an_answer_nobody_understands_is_not_called_down`, `a_redirect_is_not_called_open_if_nobody_can_tell…` |
| 3 | `a_request_carries_nothing_about_the_user`, `the_source_only_asks`, and the scan in `net/only_get.rs` |
| 4 | `a_name_that_leads_into_a_private_network_is_never_connected_to`, `every_step_of_a_redirect_is_checked_anew`, `a_redirect_out_of_the_own_domains_is_not_followed`, and the table in `public.rs` |
| 5 | `of_a_file_only_the_beginning_is_read`, `an_open_file_is_found_and_a_page_for_everything_is_not` |

## Not checked

- Nothing was tried with a real site, a real proxy or a real login wall. What shows a wall or a proxy comes from documents.
- An AI of the same model read the code once for security. Its eleven points are repaired; it did not look again.
- Only on Windows.

## Known weaknesses

- Windows may ask on the net whether a certificate was revoked, and that one question isn't cut off by our time limit.
- On a PC that reaches the internet only through a proxy, the site can't be looked at.
