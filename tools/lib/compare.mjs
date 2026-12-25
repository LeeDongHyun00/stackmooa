// Says what is worse in one result than in another. Pure: no files, no clock.
import { median } from "./measure.mjs";

/** From where a value counts as worse. The reasons are in criteria/checks.md. */
export const LIMITS = {
  sizes: { "window: scripts and styles, packed (KB)": 40, "window: everything (KB)": 1024, "program (KB)": 1024, "installer (KB)": 1024 },
  pair: { "start (ms)": { more: 100, share: 0.1 }, "processor share, first screen (%)": { more: 2, share: 0 }, "processor share, demo (%)": { more: 2, share: 0 } },
};

/** What has to hold whatever main does. A miss of main itself is told, not charged to the piece. */
export const MUST_KEEP = { "start (ms)": 1000, "processor share, first screen (%)": 10, "processor share, demo (%)": 10 };

export function worse(mine, main) {
  const found = [];
  const notes = [];
  for (const [name, step] of Object.entries(mine.steps)) if (!step.ok) found.push(`${name}: ${step.why ?? "failed"}`);
  if (!main) return { found, notes };
  for (const name of Object.keys(main.steps)) if (!(name in mine.steps)) found.push(`${name}: this check was not run`);
  for (const [name, step] of Object.entries(main.steps)) {
    const tests = mine.steps[name]?.tests ?? {};
    const old = step.tests ?? {};
    const gone = Object.keys(old).filter((one) => !(one in tests));
    const skipped = Object.keys(tests).filter((one) => tests[one] === "skipped" && old[one] !== "skipped");
    const added = Object.keys(tests).filter((one) => !(one in old));
    if (gone.length) found.push(`${name}: ${gone.length} test(s) gone: ${gone.join(" | ")}`);
    if (skipped.length) found.push(`${name}: ${skipped.length} test(s) skipped: ${skipped.join(" | ")}`);
    if (added.length) notes.push(`${name}: ${added.length} test(s) new`);
    for (const [what, limit] of Object.entries(LIMITS.sizes)) {
      const [before, after] = [step.sizes?.[what], mine.steps[name]?.sizes?.[what]];
      if (before === undefined) continue;
      if (after === undefined) found.push(`${what}: not measured`);
      else if (after - before > limit) found.push(`${what}: ${before} → ${after}, more than ${limit} more`);
      else if (after !== before) notes.push(`${what}: ${before} → ${after}`);
    }
  }
  for (const warning of (mine.steps.window?.warnings ?? []).filter((one) => !main.steps.window?.warnings?.includes(one))) notes.push(`the console warns: ${warning}`);
  return { found, notes };
}

export function worsePair(pair) {
  const found = [];
  const rows = [];
  const known = [];
  for (const [title, { before, after }] of Object.entries(pair)) {
    const [a, b] = [median(before), median(after)];
    const { more, share } = LIMITS.pair[title];
    const isWorse = b - a > Math.max(more, a * share);
    rows.push(`${title}: ${a} → ${b}   (${before.join(" ")} | ${after.join(" ")})`);
    if (isWorse) found.push(`${title}: ${a} → ${b}`);
    const most = MUST_KEEP[title];
    if (b > most && a > most) known.push(`${title}: ${b}, at most ${most}. The first one misses it too, with ${a}`);
    else if (b > most) found.push(`${title}: ${b}, at most ${most} allowed`);
  }
  return { found, rows, known };
}
