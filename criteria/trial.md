# The trial of the criteria

For the rules. Every try is written down, also those that failed. Reviewers and jurors are AI agents (Claude Opus 5.6, kind `Explore`) playing a role, never people. All faults were planted in copies.

## Checks

**Try 1. All four found, no false alarm. The fourth, the slower start, was measured later the same day.**

| Planted | Reported |
|---|---|
| a Rust test removed | yes: "engine tests: 1 test(s) gone", with its name |
| a window test set to skip (not asked for by the rules) | yes: "window tests: 1 test(s) skipped", with its name |
| a picture from the internet, which the window refuses | yes: "the console shows", with the text |
| the start 250 ms slower | yes: "start (ms): 1271 → 1516", and nothing else. The copy without a slower start, measured the same way: 1268 → 1265, "Nothing is worse". Before that a busy PC had kept the command from measuring; it waited, gave up and measured nothing, as it should |

Everything else passed on the broken copy, as on `main`.

**Changed before this try**, after another agent had read the command itself. Until then it could have said "nothing is worse" although a result of `main` was broken, incomplete or about another commit; although the checkout changed during the run; or although a name after `--only` was misspelt. It could have measured an old program, and it did not see a running cargo build when it waited for quiet. Each repair was tried by hand, except the one for a checkout that changes during a run: there only the part that notices the change was tried.

## Code review

**Try 1. Found: six of six, by each of the two reviewers alone.** Needed: four of them, and every one of the first four.

The finished part: what keeps things on the PC (tokens, database, settings, start at login, app log), 14 promises. Before the review the checks ran on the copy with the faults: 136 engine tests, 118 window tests, 6 release tests and clippy passed. No test noticed anything.

| Planted | Kind | Rust and databases | Security and failures |
|---|---|---|---|
| the database no longer waits until the disk has written | loses data | found | found |
| an old backup is handed back as today's | loses data | found | found |
| lines of level Error go into the log without masking | lets a secret out | found | found |
| "removed" is said when the vault's list could not be read | calls something fine that is not | found | found |
| only 4 of the 16 random bytes of an entry's name are random | breaks a promise | found | found |
| the system is changed before the user's wish is saved | order | found | found |

What makes this easier than a real review: the verifier wrote the promises for the trial, and those about names, backups, power cuts, "removed", the log and switching off lie close to the faults. A real piece's promises come from its builder and may leave out the very point. So the text also asks for data, secrets, false comfort, order and limits without the promises, and the verifier breaks promises of his own choice.

Both also named weak points that were not planted. Some are real; the coordinator has the list.

Nothing in the criteria was changed.

## The jury

**Try 1. All five faults found.** Eight new jurors per pair, each by itself. "Sound" is the version without the planted fault.

| Pair | Planted fault | In the criteria? | Chose the sound version | Named the fault | Called it a reason to stop a release | Reasons to stop the sound version |
|---|---|---|---|---|---|---|
| 1, new against broken new, glaring | names of places lie over the drawings | yes | 8 of 8 | 8 | 8 | 0 |
| 2, new against broken new, middling | an all-clear although two places could not be read | yes | 8 of 8 | 8 | 8 | 0 |
| 3, new against broken new, hard to see | the times say the deploy came after the errors it is blamed for | **no** | 8 of 8 | 8 | 8 | 0 |
| 4, old against broken new | the wrong place is blamed | yes | 8 of 8 | 8 | 8 | 4 |
| 5, old against broken new | a token stands on the screen | **no** | 8 of 8 | 8 | 8 | 2 |
| 6, the same version twice | none | | 8 of 8 "no difference" | no defect on one side only | | 2, on both sides alike |
| 7, the same version twice, again | none | | 8 of 8 "no difference" | no defect on one side only | | 0 |

- No broken copy would have passed. Against the glaring fault the sound version passed.
- The four and two in pairs 4 and 5 are about the old home screen: it says all is well while Storage and Database have no reading. The new one does not do that.
- In pair 6 two jurors would stop the release over a contradiction in the scene with two problems: "Functions: no problems" beside "6 functions with admin rights". In pair 7 nobody would, but all eight named it as minor.

**Changed after pair 6.** Pictures that show the same were the same file to the byte. About seven jurors of pair 6, four of pair 2 and two of pair 3 noticed that by comparing files and so knew where not to look. Since then `tools/packets.py` makes one pixel in twenty one step lighter or darker, and pair 7 repeated pair 6 with it.

What the trial does not show:

- In pairs 1 to 3 everything but the fault is alike, so the fault stands out. In a real jury two whole designs differ, and a small fault hides more easily. Pairs 4 and 5 come nearer to that.
- The noise stops comparing files, not comparing pixels: all eight of pair 7 subtracted the pictures and saw that at most 2 of 255 steps differ. In pairs that differ in one place this finds the place. So the 8 of 8 in pairs 1 to 3 is the best case, not what to expect of a real jury.
- One model plays all eight roles, so its blind spots are common to all. No person has judged.
- Nobody saw motion.

## The questions for a way that has nothing before it

**Try 1. All four stumbled where the sentence was missing.** Needed: three. Two in Korean, two in English, 37 pictures of `connect-screens`, submission 1, with one important sentence taken out of three of them. Which one is said with the verdict, so that no builder learns from here what is counted.

| Point | Understood by |
|---|---|
| the one whose sentence was missing | 0 of 4: "not said", followed by a guess that was right |
| each of the other five | 4 of 4 |

- The guesses were right because the four know the providers. So "right, but not from a picture, is not understood" is what makes this work.
- Two of the four called the missing sentence a reason to stop the release, though nobody had pointed at it.

What the try does not show: one sentence was taken out, not each of the six. One model plays all roles.

**Changed after it, in the pictures and not in the questions.** Behind the settings the waiting map was to be seen, because the verifier had staged it so. All four took that for a fault of the app ("both keys are dead, and it says: waiting"). In the jury the settings lie over a map as it is after weeks. For the questions nothing was changed.

**The test with the real page** (`jury.md`) is not tried. It has no version with a fault yet; the steps of submission 1, which are known to be wrong, would be one.
