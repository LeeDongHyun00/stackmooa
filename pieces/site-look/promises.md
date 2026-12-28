# site-look: promises

Branch `feat/site-look`. Builder: judge. One look at the user's own site from outside, without a key, and what its answer means. Nothing calls it yet: when it looks and what is stored comes with `own-site`.

1. A failure is tried three times before it counts. Whether this PC has internet is asked in the same way, at two pages.
2. A login wall, a bot check, a redirect elsewhere, an answer nobody understands: neither open nor down, but "cannot be judged" with the reason.
3. Requests carry no token, no cookie and nothing about the user. Only GET.
4. Only public addresses are connected to: the one that was checked, and anew after every redirect. Only domains Vercel named are followed.
5. Of a file that should not be public only the first 4 KB are read and only its path is passed on. If one file couldn't be judged, it is not said that none is open.
