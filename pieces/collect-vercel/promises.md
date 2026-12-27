# collect-vercel: promises

1. Another live deployment is told once, with the time it went live, or the time it was noticed if Vercel doesn't say. An older one that comes back is recognised.
2. A failed production deployment is told, one for a preview is not. Many that wait are one message, and it ends.
3. A site without functions is "does not apply" and looks healthy. If nobody can tell whether there are functions, it is "not known".
4. A site or a domain is never called fine by what Vercel's lists say. Functions are not called fine as long as their log is not read.
5. Of the project's answer only the name, the plan and the live deployment are taken. No id of Vercel, no environment value and no address that triggers a deployment gets into the records.
6. Of Vercel's status page only trouble is told that a visitor of a site could notice, and it ends.
7. What `collect-supabase` promises holds for Vercel too: a refused key is not used again, and what was not read stays unknown.
