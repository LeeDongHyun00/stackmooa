# stage-3-papers: submission 1

- **Branch:** `docs/stage-3`, **commit** `ad24869bd3c2fad1d8afacaf341a0285b7baeef6`, one commit on `feat/home` at `d01ca3d`. Papers only, no pull request. It must not go in before `home`.
- **Changed:** the box at the top of `README.md` (Korean and English), line 3 of `CONTRIBUTING.md`, and two sentences at the head of `docs/gap-plan.md`, which named stage 2 as the present and stage 3 as next.
- **Checked by reading the code:** outside their own modules nothing in the app calls the token vault, the request limits, masking or the network code. The store is in use, but only for settings and update notes, not for records. GitHub has no release.
- **Not checked:** nobody but the builder has read the sentences. The build steps in `CONTRIBUTING.md` were not gone through on a fresh PC.
- **Left as they are:** `docs/PRD.md`, chapter 10, "지금", still ends at stage 2. The picture (GIF) for the README, also part of stage 3 there, does not exist.
