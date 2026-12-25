// Runs in any checkout what CI runs on Windows for this change, and what only shows on a PC.
//
//   node check.mjs [checkout] [--against <result.json>] [--only a,b]   all checks; says what is worse than the other result
//   node check.mjs pair <checkout before> <checkout after>             start time and processor share, in turn
//
// "--only" is for trying things out: its result says that it is not complete. Node 24, no packages.
// Results: .worktrees/.check/results/<commit>/result.json, logs next to it.
// Exit code 0: everything ran and nothing is worse than main. 1: something fails or is worse. 2: not everything ran, or there was nothing to compare with.
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { look, treeOf } from "./lib/checkout.mjs";
import { worse, worsePair } from "./lib/compare.mjs";
import { lookAtWindow, measurePair, sideOf, waitForQuiet } from "./lib/measure.mjs";
import { whileNotQuiet, withLock } from "./lib/run.mjs";
import { steps } from "./lib/steps.mjs";

const { values, positionals } = parseArgs({ allowPositionals: true, options: { against: { type: "string" }, only: { type: "string" } } });
const say = (text) => console.log(text);
const seconds = (from) => Math.round((Date.now() - from) / 100) / 10;

/** Starts every step as soon as what it waits for has passed. A step whose ground is missing is reported, never left out. */
async function runAll(all, quiet) {
  const results = {};
  const going = {};
  const begin = (name) => (going[name] ??= (async () => {
    const { after = [], lock, run } = all[name];
    await Promise.all(after.filter((one) => one in all).map(begin));
    const missing = after.filter((one) => one in all && !results[one].ok);
    if (missing.length) results[name] = { ok: false, why: `not run, because this failed: ${missing.join(", ")}`, seconds: 0 };
    else {
      await whileNotQuiet(quiet, say);
      let from = Date.now();
      const work = () => ((from = Date.now()), run());
      const result = await (lock ? withLock(lock, work, say) : work()).catch((error) => ({ ok: false, why: error.message }));
      results[name] = { ...result, seconds: seconds(from) };
    }
    const { ok, note, tests } = results[name];
    say(`${ok ? "ok  " : "FAIL"} ${name}${tests ? `, ${Object.keys(tests).length} tests` : ""}, ${results[name].seconds} s${note ? ` (${note})` : ""}`);
  })());
  await Promise.all(Object.keys(all).map(begin));
  return Object.fromEntries(Object.keys(all).map((name) => [name, results[name]]));
}

/** For the verifier alone: tells everybody to start nothing, waits until what runs has ended, and measures. */
const quietly = (file, work) => withLock("cargo", () => withLock("window", async () => {
  const end = () => rmSync(file, { force: true });
  await whileNotQuiet(file, say);
  writeFileSync(file, "measuring\n");
  process.once("exit", end);
  try {
    await waitForQuiet(say);
    return await work();
  } finally {
    end();
  }
}, say), say);
const side = (at) => sideOf(at.root, at.place, at.identifier, at.product);
const report = (title, list) => list.length && say(`\n${title}\n${list.map((one) => `  - ${one}`).join("\n")}`);

/** The names asked for and everything they need. A name that does not exist is an error, not an empty run. */
function withNeeds(names, all) {
  const wrong = names.filter((name) => !(name in all));
  if (wrong.length) throw new Error(`no such check: ${wrong.join(", ")}. There are: ${Object.keys(all).join(", ")}`);
  const needs = (name) => [name, ...(all[name].after ?? []).flatMap(needs)];
  return [...new Set(names.flatMap(needs))];
}

/** The result to compare with. One that is broken itself would let everything pass, so it is refused before anything runs. */
function readMain(at) {
  const file = values.against ?? join(at.kept, "results", at.base.slice(0, 12), "result.json");
  if (!existsSync(file)) {
    if (values.against) throw new Error(`${file} is not there`);
    return null;
  }
  const main = JSON.parse(readFileSync(file, "utf8"));
  const failed = Object.entries(main.steps).filter(([, step]) => !step.ok).map(([name]) => name);
  const why = !main.isComplete ? "not every check was run" : main.hasUncommitted ? "it has changes that are not committed" : main.commit !== at.base ? `it is not about ${at.base.slice(0, 12)}` : failed.length ? `these failed there: ${failed.join(", ")}` : null;
  if (why) throw new Error(`nothing can be compared with ${file}: ${why}. Run the checks on main again`);
  return main;
}

const check = (folder) => {
  const at = look(folder);
  return withLock(at.key, () => checkAlone(at), say);
};

async function checkAlone(at) {
  const from = Date.now();
  const every = { ...steps(at), window: { after: ["installer"], lock: "window", run: () => lookAtWindow(side(at)) } };
  const only = values.only && withNeeds(values.only.split(",").map((name) => name.trim()), every);
  const isMain = at.tree === at.base;
  const main = only || isMain ? null : readMain(at);
  if (!only) rmSync(join(at.place, "result.json"), { force: true });
  // The window comes last: it waits for every other step, but only the installer has to have passed.
  const { window, ...first } = every;
  const chosen = Object.fromEntries(Object.entries(first).filter(([name]) => !only || only.includes(name)));
  if (chosen.installer) rmSync(join(at.place, "app.exe"), { force: true });
  say(`${at.key}${at.isDirty ? ` on ${at.commit.slice(0, 12)}` : ""}, main is ${at.main.slice(0, 12)}\n`);
  const results = await runAll(chosen, at.quiet);
  if (!only || only.includes("window")) Object.assign(results, existsSync(join(at.place, "app.exe")) ? await runAll({ window: { lock: window.lock, run: window.run } }, at.quiet) : { window: { ok: false, why: "not run, because there is no program", seconds: 0 } });
  if (treeOf(at.root) !== at.tree) throw new Error("the checkout changed while the checks ran. They say nothing about either state: nothing was kept");
  const result = { commit: at.commit, tree: at.tree, hasUncommitted: at.isDirty, main: at.main, base: at.base, isComplete: !only, minutes: Math.round(seconds(from) / 6) / 10, steps: results };
  // A run of some checks never replaces the result of all of them.
  const file = join(at.place, only ? "result-part.json" : "result.json");
  writeFileSync(file, `${JSON.stringify(result, null, 1)}\n`);
  const { found, notes } = worse(result, main);
  report("Notes", notes);
  report(main ? "Worse" : "Failed", found);
  const { motion } = results.window ?? {};
  if (motion) say(`
Window: ${motion.opening.perSecond} frames a second while the settings open, ${motion.steady.frames.perSecond} in the demo, ${motion.steady.moving.length} thing(s) moving there`);
  say(`\n${found.length ? `${found.length} point(s) to repair` : only ? "Passed, but not every check was run" : main ? "Passed, nothing is worse than main" : isMain ? "Passed. This is main itself" : "Nothing failed, but there is no result of main to compare with"}. ${result.minutes} min. ${file}`);
  process.exitCode = found.length ? 1 : only || !(main || isMain) ? 2 : 0;
}

async function pair([before, after]) {
  if (!before || !after) throw new Error("pair needs two checkouts");
  const [a, b] = [look(before), look(after)];
  if (a.key === b.key) throw new Error("both checkouts are the same commit");
  for (const at of [a, b]) {
    const made = join(at.place, "app.json");
    if (!existsSync(join(at.place, "app.exe")) || !existsSync(made) || JSON.parse(readFileSync(made, "utf8")).tree !== at.tree) throw new Error(`there is no program of what ${at.root} holds now: run the checks there first`);
  }
  const measured = await quietly(a.quiet, () => measurePair(side(a), side(b)));
  const { found, rows, known } = worsePair(measured);
  writeFileSync(join(b.place, `pair-${a.key}.json`), `${JSON.stringify(measured, null, 1)}\n`);
  report(`${a.key} → ${b.key}, middle of five`, rows);
  report("Worse", found);
  report("Must-keep points missed by both", known);
  say(found.length ? "" : "\nNothing is worse");
  process.exitCode = found.length ? 1 : 0;
}

if (positionals[0] === "pair") await pair(positionals.slice(1));
else await check(positionals[0] ?? ".");
