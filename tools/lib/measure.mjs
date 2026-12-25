// The two looks at the real window: once for a checkout, and in turn for two of them.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { cpus } from "node:os";
import { join } from "node:path";
import { sleep } from "./run.mjs";
import { clearData, copyToTemporary, frames, tookLoginEntry, movements, openApp, processorShare } from "./window.mjs";

const STARTS_IN_PAIR = 5;
const SHARE_SECONDS = 5;
const SETTLE_MS = 1500;
const MOTION_MS = 700;
const BUSY_PERCENT = 20;
const QUIET_WAIT_MS = 15 * 60_000;
/** Load that is no build does not end soon, for example a game. Waiting longer would only keep everybody from building. */
const FOREIGN_LOAD_MS = 2 * 60_000;
const QUIET_FOR = 3;

export const median = (values) => {
  const sorted = [...values].sort((a, b) => a - b);
  const half = sorted.length >> 1;
  return sorted.length % 2 ? sorted[half] : (sorted[half - 1] + sorted[half]) / 2;
};

async function busyPercent() {
  const read = () => cpus().reduce((sum, { times }) => ({ idle: sum.idle + times.idle, all: sum.all + Object.values(times).reduce((a, b) => a + b, 0) }), { idle: 0, all: 0 });
  const before = read();
  await sleep(1000);
  const after = read();
  return 100 * (1 - (after.idle - before.idle) / (after.all - before.all));
}

function builders() {
  const script = "Get-CimInstance Win32_Process | Where-Object { $_.Name -in 'cargo.exe','rustc.exe','link.exe' -or ($_.Name -eq 'node.exe' -and $_.CommandLine -match 'mutants\\.ts|--test|vitest') } | ForEach-Object { $_.Name }";
  const { status, stdout } = spawnSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], { encoding: "utf8", windowsHide: true });
  if (status !== 0) throw new Error("could not see which programs run");
  return stdout.split(/\r?\n/).filter(Boolean);
}

/** Numbers taken while something else builds are worth nothing: waits, and gives up instead of measuring anyway. */
export async function waitForQuiet(say) {
  const until = Date.now() + QUIET_WAIT_MS;
  let lastBuild = Date.now();
  for (let quiet = 0, told = false; quiet < QUIET_FOR; ) {
    const running = quiet === 0 ? builders() : [];
    const busy = await busyPercent();
    quiet = running.length === 0 && busy < BUSY_PERCENT ? quiet + 1 : 0;
    if (running.length) lastBuild = Date.now();
    if (Date.now() > until || (quiet === 0 && Date.now() - lastBuild > FOREIGN_LOAD_MS)) throw new Error(`the PC did not get quiet: ${[...new Set(running)].join(", ") || "no build, but something else is going on"}, ${Math.round(busy)} % busy. Nothing was measured`);
    if (quiet === 0) {
      if (!told) say(`waiting until the PC is quiet (${[...new Set(running)].join(", ") || `${Math.round(busy)} % busy`})`);
      told = true;
      await sleep(5000);
    }
  }
}

const labels = (root, key) => ["ko", "en"].map((language) => JSON.parse(readFileSync(join(root, `docs/stage1/locales/${language}.json`), "utf8"))[key]).filter(Boolean);

async function openDemo(page, side) {
  if (!(await page.press(side.demo))) throw new Error("the button that opens the demo is not there");
  await sleep(SETTLE_MS);
  if (!(await page.eval(`document.querySelectorAll("main").length > 0 && ![...document.querySelectorAll("button")].some((b) => ${JSON.stringify(side.demo)}.includes(b.textContent.trim()))`))) throw new Error("the demo did not open");
}

/** One start: the first screen, then the demo. The share is taken without anything else asking the page. */
const oneStart = (side) => openApp(side.exe, async (page, { pid }) => {
  await sleep(SETTLE_MS);
  const atRest = await processorShare(pid, SHARE_SECONDS);
  await openDemo(page, side);
  return { atRest, inDemo: await processorShare(pid, SHARE_SECONDS) };
});

export const sideOf = (root, place, identifier, product) => ({ exe: join(place, "app.exe"), identifier, product, demo: labels(root, "action.try_demo"), settings: labels(root, "action.settings"), inSettings: labels(root, "settings.language") });

async function lookAtMotion(page, side) {
  const steady = { moving: await movements(page), frames: await frames(page, 2000) };
  if (!(await page.press(side.settings))) throw new Error("the settings button is not there");
  const opening = await frames(page, MOTION_MS);
  if (!(await page.eval(`${JSON.stringify(side.inSettings)}.some((label) => document.body.innerText.includes(label))`))) throw new Error("the settings did not open");
  return { steady, opening };
}

/** Always leaves nothing: the data folder goes, and an entry in the login programs is a fault. */
async function withCleanSides(sides, work) {
  const copies = [];
  try {
    for (const side of sides) {
      await clearData(side.identifier);
      copies.push(copyToTemporary(side.exe));
    }
    return await work(sides.map((side, index) => ({ ...side, exe: copies[index].copy })));
  } finally {
    // Each by itself: one that fails must not keep the others from being done.
    const entries = sides.filter((side) => tookLoginEntry(side.product)).map((side) => side.product);
    const ends = await Promise.allSettled([...copies.map((copy) => copy.remove()), ...sides.map((side) => clearData(side.identifier))]);
    const stuck = ends.filter((one) => one.status === "rejected").map((one) => one.reason.message);
    if (entries.length || stuck.length) throw new Error([...entries.map((one) => `${one} left an entry in the login programs`), ...stuck].join(" | "));
  }
}

/** Two starts: the very first one, and one that opens the demo and the settings. No time counts here: something else may be building. */
export async function lookAtWindow(built) {
  return withCleanSides([built], async ([side]) => {
    const first = await openApp(side.exe, async () => ({}));
    const second = await openApp(side.exe, async (page) => {
      await openDemo(page, side);
      return lookAtMotion(page, side);
    });
    const errors = [...new Set([first, second].flatMap((one) => one.errors))];
    return {
      ok: errors.length === 0,
      why: errors.length ? `the console shows: ${errors.join(" | ")}` : undefined,
      warnings: [...new Set([first, second].flatMap((one) => one.warnings))],
      motion: { steady: second.steady, opening: second.opening },
    };
  });
}

/** In turn, and the side that goes first changes every time. */
export async function measurePair(before, after) {
  return withCleanSides([before, after], async ([first, second]) => {
    const found = { before: [], after: [] };
    const sides = { before: first, after: second };
    for (const name of ["before", "after"]) await openApp(sides[name].exe, async () => ({}));
    for (let n = 0; n < STARTS_IN_PAIR; n++) for (const name of n % 2 ? ["after", "before"] : ["before", "after"]) found[name].push(await oneStart(sides[name]));
    const values = (name, key) => found[name].map((one) => one[key]);
    return Object.fromEntries([["start (ms)", "startMs"], ["processor share, first screen (%)", "atRest"], ["processor share, demo (%)", "inDemo"]].map(([title, key]) => [title, { before: values("before", key), after: values("after", key) }]));
  });
}
