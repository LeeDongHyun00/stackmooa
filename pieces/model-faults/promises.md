# model-faults: promises

Branch `feat/model-faults`. Builder: judge. The model decides what the app says; the Rust engine will be compared with it.

1. Failures that can be seen are told, also where a provider gives one value an hour, and also at a place that was first used today or is still being learnt.
2. What nobody could read is "cannot be judged", never "none". That holds for the failures before a deployment, for a sum over functions of which one could not be read, and for a list that was last read long ago.
3. A few values seen live never hide the longer span they are part of. If failures of a longer span are known but can't be placed, the app doesn't say that all was read.
4. The same database error read by two collectors counts once.
5. An item is called unread when a collector that decides about it could not read, and not because of one that does not decide.
6. "This project has no functions" holds until the next deployment, not for ever.
