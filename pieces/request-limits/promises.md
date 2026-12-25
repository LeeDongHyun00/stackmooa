# request-limits: what will be true

Counting requests against the limits (`src-tauri/src/budget/`) and reading from the two providers (`src-tauri/src/net/`). Nothing in the app calls it yet, so nothing changes on the screen. All tests use stand-in servers on `127.0.0.1` and made-up tokens.

**Limits**

1. In no span of 60 seconds do more requests go out than the cap in `budgets.json` allows, counted for every budget and owner; also with many callers at once.
2. A request exactly 60 seconds after an earlier one may use its place again.
3. The log budget keeps its shares: `pulse` and `detail` may borrow from `backfill`, never the other way round.
4. In a budget without shares a backfill goes only when no ordinary request waits, and uses at most half of the cap.
5. A simulated day with every collector, window open and hidden, with a backfill, failures and restarts, stays under every cap, and `pulse` is never late because of the backfill.
6. A 429 rests the whole budget for the time the provider names (`Retry-After` first, then the reset header in either format), at most one hour; 60 seconds if the time is missing, unreadable, zero or past.
7. A second 429 within 10 minutes doubles the reported interval, up to eight times; after an hour without one it goes back one step. Several refusals of requests already on their way count as one.
8. A 402 from the logs reports an hourly interval until a request that was sent later succeeds. An answer to an earlier request, a 429, a 5xx or another refusal does not end it: they say nothing about the quota.
9. A snapshot goes to the caller before the request goes out. Given back at the start, no restart lets a budget go over its cap, however often it happens.
10. The snapshot restores every share, also `look`, together with rests and slowdowns; absurd or future values in it do no harm.
11. If the clock of the PC is moved while the app runs, the caller gets a new snapshot, so that a restart after it still keeps the cap. Sleeping and waking counts as such a move only if one of the two clocks stood still; on Windows both go on, and after a long sleep the budget is free again but never above the cap.
12. Whoever stops waiting leaves the line and holds nobody up.

**Requests**

13. With a token only GET can be sent, and only one file of the app's code uses the HTTP library for the providers.
14. A token goes only to the one host it belongs to, over HTTPS with the certificate checked. No setting or variable changes a host.
15. A redirect is never followed, and the second address never sees the token.
16. Only the paths on an exact list are asked; the list equals the paths in the collector files. A value cannot change the path.
17. A question about a project without the app's own id for that project is refused before anything is sent.
18. An answer of more than 8 MB after unpacking is dropped whole, also a packed one that unfolds to more, and is `format_changed`.
19. An endless, slow, cut or badly packed answer ends within the `timeoutSec` of its collector file (5 to 20 seconds; 5 for the two status pages when they are asked whether the internet works), counted for each try from sending to the last byte. Its reason is `timeout` if it was too slow, `format_changed` if it was too large or badly packed, `provider_error` if it was cut off. It never counts as a success.
20. After a timeout, a 5xx or a broken connection there are at most two more tries, after about 2 and 8 seconds, each taken from the budget, none that would run into the next regular run. The status pages get one. Nothing else is repeated.
    A repeat of which the counts, the rest and the line show that it cannot go before the next regular run is dropped at once, without waiting. If others take its place during the wait, it is dropped as soon as that shows. Either way the caller gets the reason and status of the last try. The first try is different: it waits for its place as long as that takes, also past the next regular run, so the schedule must not start a run while the last one still waits. The caller can ask beforehand how long a rest still lasts.
21. Status and body become the reasons of the contract: 401 is `token_invalid`; a 404 the file does not list is `missing_permission`; other unlisted codes are `provider_error`. A 403 also names the missing permissions. A 403 that is not an error of the provider's API (a page of a firewall, an empty body, one that cannot be read) is `format_changed`, without a repeat: it says nothing about the token and nothing about the provider.
22. Without internet the reason is `network_down`, with all repeats on and whichever collector asks first. If nobody can tell, `network_down` is not claimed, and the result says so (`Online::Unknown`), so that nobody takes the reason for the provider's fault. That the internet works is only said after an answer that came once the last try was over, or that was the answer to it.

**Secrets**

23. No token, header, body or project id of the provider appears in the app log, in an error or in anything printed for debugging.
24. The app log says for every failed try the collector, status, reason and time, and why there was no connection.

**Not promised**

- Anything measured at the real providers. The places of `error.invalidToken` and `missing_permissions` follow the documents only.
- A clock that is moved while the app is closed: a restart right after it can go over the app's own cap.
- That the slower interval is followed. It is reported; the schedule is a later piece.
