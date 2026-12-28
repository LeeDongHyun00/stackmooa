# site-look: verdict 1

**FAIL** for commit `2275edf`. Two points stop it. Both say "fine" about something that isn't, or that nobody looked at (must-keep point 4).

Judged by AI (Claude Opus 5.6): two reviewers who read the code, and the verifier, who tried their findings against made-up servers. GitHub: complete run [52280080101](https://github.com/LeeDongHyun00/stackmooa/actions/runs/52280080101), green for this commit.

## What stops it

**1. A file that anybody can download is called "not open".** `files` answers "none open, all judged" (`open: [], but: None`) for each of these. All tried:

| What the server hands out | Why it isn't seen |
|---|---|
| `/backup.sql` with a schema without comment lines: `SET`, `CREATE EXTENSION`, `CREATE TYPE`, then 30 functions before the first table | none of the four phrases in the first 4 KB |
| `/backup.sql` with data as `COPY … FROM stdin` | the phrase isn't known |
| `/.env` written with `>` in Windows PowerShell 5.1 | that is UTF-16 |
| `/.env` answered with 403 and `cf-mitigated: challenge` | only Vercel's riddle is known, so this one counts as a no |

The command of Supabase for dumps has a switch to keep the comments, so without it they are most likely gone. That makes the first row the usual dump of our users.

Needed: an answer with 2xx that is neither a page, nor the same as the answer for nothing, nor known, sets `but`. A riddle of a firewall does so too. Then "none open" is said only if each file was really told apart. More phrases and UTF-16 are welcome, but the first rule is what counts. Tests: these four rows.

**2. A redirect to a foreign domain counts as open.** Tried: `/` sends to `https://team.login.example/x`, and the answer is `Up`. Nobody looked at that page. It can be a login wall, a parking page or somebody else's. Promise 2 says "cannot be judged", and the test `a_redirect_out_of_the_own_domains_is_not_followed` asks for the opposite. Chapter 9 of the rules has "3xx" as open; there it needs a word about this case, and the model with it.

Needed: "cannot be judged" with a reason, and the test turned round.

## To do before `own-site` uses it

Best repaired together with the two above. They don't stop it, for they are never falsely fine.

1. **Promise 1 doesn't hold for a silent site.** Tried: a server that answers after 12 seconds is "down" after two requests and 21 seconds. If the gate gives no place for the second try, or the PC slept in the first, one is enough (read). Fewer than three failures should be "cannot be judged", or the time has to fit three.
2. **One refusal blinds the look at all domains.** Tried: `/.env` of one domain answers 429 with `Retry-After: 540`; after that the main domain, which was down, wasn't asked at all. A header may ask for up to an hour. Domains need places of their own, and the files should not slow down the front page.
3. **A bot check can be "down" or "open".** Tried: 405 with `x-amzn-waf-action` is "down", 202 with it is "open".
4. **The PC's own trouble can be blamed on the site** (read): the net fails for two seconds, all three tries fail at once, then the control finds the net back. One more look after the control says "there is internet" would settle it. A failed lookup of the name is also told as "leads nowhere" without that doubt.
5. **"No internet" rests on two pages that may be one service** (read; that both run at the same provider was not looked up). If one silent page were enough for "no internet", no test would notice: tried as a break. An answer with a bad certificate or in a strange form should not count as silence.
6. **The certificate that is shown is the first host's,** also if the second one after a redirect has run out (read).
7. **The question whether a certificate was revoked blocks inside the time limit** (read). If it takes more than ten seconds, a good site ends as "down". You named that it waits, not this result.

## Can wait

- An empty text to look for makes every page "down"; `is_healthy` asks once only; a path with a space gives "can't connect". The caller has to know these.
- 404 at `/` is "down". The rules say so, but a service with only an API would be told that its site is down.
- A list of domains with a time in the future never grows old.
- "Wiped after use" holds for one copy of the bytes, not for the buffers of the libraries.
- How many addresses of a name are tried has no limit but the time.

## What holds

- **Nothing about the user goes along,** and only GET is sent (read, with a test for the exact lines).
- **Only public addresses,** the one that was checked, and anew after each redirect. Both reviewers went through the ranges and odd names by hand and found no way in.
- Five of six breaks on purpose were noticed: one try only, a login wall as open, one public address among private ones, a redirect followed anywhere, files that weren't judged and not mentioned. The sixth is point 5.
- No way was found by which an open file's contents reach a log, an error or the result.

## Looked at again

The two points that stop it and their tests, and whatever of the list is repaired with them.

## Not checked

A real site, a real firewall, a PC behind a proxy, what Windows asks on the net for a certificate.
