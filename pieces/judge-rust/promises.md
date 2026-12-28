# judge-rust: promises

Branch `feat/judge-rust`. Builder: judge. The app judges the records with the rules, once a minute.

1. It says the same as the model at every step: which problems are open, since when, how bad, in which words and with which numbers.
2. What could not be read closes no problem and is never called fine. It ends in "cannot be judged" with its reason.
3. After a restart, and after a full disk, every problem is still there with its beginning, its answer and its time.
4. A judgement is written as a whole or not at all.
5. A judgement over 30 days of records takes under 50 ms.
