# old-data-file: promises

Branch `feat/old-data-file`. Builder: judge. Who installed an earlier build of the app has a data file with other tables under the same version number.

1. The app starts with a data file of any earlier build. It never opens such a file as if its tables were the right ones.
2. What the user set up (services, connections, settings) is in the new file. What the app had collected stays in the old file, which is put aside under another name and never deleted.
3. A file of the build of 2026-12-25 is opened as it is, with everything in it.
4. A file whose tables do not match its version for another reason (a missing table, a version set lower) goes aside too, and nothing is lost silently: the store says that it started over.
5. The first migration can't be changed again without a test turning red.
