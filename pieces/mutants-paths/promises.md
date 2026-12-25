# mutants-paths: promises

Branch `ci/mutants-paths`. Builder: window. How each line is checked stands in brackets.

1. The breaks on purpose start only when something they break, or a test that should notice, has changed. Every file that `mutants.ts` breaks and every test it runs is in the list. [compare the list with `mutants.ts`]
2. Pushes to `main` and pull requests follow the same list. [read the file]
3. No break is lost: all parts together are all 249, each exactly once. [the counts at the end of the eight logs]
4. A part takes at most half an hour. [the times of the run]
5. Only `.github/workflows/mutants.yml` changes. [`git diff`]
