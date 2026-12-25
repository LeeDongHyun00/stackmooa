// What is being checked: the commit, what differs from main, and where results are kept.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

export function git(cwd, ...args) {
  const { status, stdout, stderr } = spawnSync("git", args, { cwd, encoding: "utf8", windowsHide: true, maxBuffer: 1 << 28 });
  if (status !== 0) throw new Error(`git ${args.join(" ")}: ${stderr.trim()}`);
  return stdout.trimEnd();
}

const lines = (text) => (text ? text.split("\n") : []);

/** Changes with every change in the checkout, also with one that is not committed. */
export function treeOf(root) {
  const commit = git(root, "rev-parse", "HEAD");
  if (git(root, "status", "--porcelain") === "") return commit;
  const print = createHash("sha256").update(git(root, "diff", "--binary", "HEAD"));
  for (const file of lines(git(root, "-c", "core.quotepath=off", "ls-files", "--others", "--exclude-standard"))) {
    const at = join(root, file);
    print.update(file).update(existsSync(at) && statSync(at).isFile() ? readFileSync(at) : "");
  }
  return `${commit}+${print.digest("hex").slice(0, 16)}`;
}

export function look(folder) {
  const root = resolve(git(folder, "rev-parse", "--show-toplevel"));
  const commit = git(root, "rev-parse", "HEAD");
  const main = git(root, "rev-parse", "origin/main");
  const base = git(root, "merge-base", "HEAD", "origin/main");
  const tree = treeOf(root);
  const isDirty = tree !== commit;
  const changed = [...new Set([...lines(git(root, "-c", "core.quotepath=off", "diff", "--name-only", base)), ...lines(git(root, "-c", "core.quotepath=off", "ls-files", "--others", "--exclude-standard"))])];
  const key = isDirty ? `uncommitted-${createHash("sha256").update(root.toLowerCase()).digest("hex").slice(0, 10)}` : commit.slice(0, 12);
  // Everything this tool keeps lies in the ignored folder .worktrees of the first checkout, shared by all of them.
  const worktrees = join(dirname(resolve(root, git(root, "rev-parse", "--git-common-dir"))), ".worktrees");
  const kept = join(worktrees, ".check");
  const place = join(kept, "results", key);
  const logs = join(place, "logs");
  mkdirSync(logs, { recursive: true });
  return { root, commit, tree, main, base, isDirty, changed, key, kept, place, logs, quiet: join(worktrees, "quiet"), identifier: `io.github.stackmooa.check.c${key.replace(/\W/g, "")}`, product: `StackMooa check ${key}` };
}

const toPattern = (glob) => new RegExp(`^${glob.split("**").map((part) => part.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replaceAll("*", "[^/]*")).join(".*")}$`);

/** The same decision GitHub makes with `paths` of mutants.yml: the last pattern that matches a file wins. */
export function needsMutants({ root, changed }) {
  const text = readFileSync(join(root, ".github/workflows/mutants.yml"), "utf8");
  const patterns = [...(/paths:\n((?:\s+(?:- |#).*\n)+)/.exec(text)?.[1] ?? "").matchAll(/- "(.+)"/g)].map(([, one]) => one);
  if (patterns.length === 0) throw new Error("mutants.yml: no paths found");
  return changed.some((file) => patterns.reduce((is, one) => (toPattern(one.replace(/^!/, "")).test(file) ? !one.startsWith("!") : is), false));
}
