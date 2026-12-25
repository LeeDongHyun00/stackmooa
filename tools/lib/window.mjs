// Starts a built app and looks at its real window through the debugging port: errors, time to the first screen, processor share, drawn frames.
import { spawn, spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdtempSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { sleep } from "./run.mjs";

const START_LIMIT_MS = 30_000;
/** Ends the app also when this script is killed: then the pipe closes. Only the process started here is touched. */
const GUARD = `process.stdin.resume();process.stdin.on("end",()=>{require("node:child_process").spawnSync("taskkill",["/F","/T","/PID",process.argv[1]],{windowsHide:true});process.exit()})`;

/** The first screen stands when the start animation is gone and a screen with a <main> can be used. */
const STANDS = `(() => { const s = document.querySelector(".screen"); return !!s && !s.inert && !document.querySelector(".splash") && !!s.querySelector("main"); })()`;
const WATCH_START = `(() => {
  const stands = () => ${STANDS};
  if (stands()) return { at: performance.timeOrigin + performance.now(), late: true };
  return new Promise((done) => {
    const look = () => stands() ? requestAnimationFrame(() => done({ at: performance.timeOrigin + performance.now(), late: false })) : requestAnimationFrame(look);
    look();
  });
})()`;

const freePort = () => new Promise((done, fail) => {
  const server = createServer();
  server.on("error", fail);
  server.listen(0, "127.0.0.1", () => {
    const { port } = server.address();
    server.close(() => done(port));
  });
});

/** The folder the app makes for itself. Only names made by this tool are ever deleted. */
export function dataFolder(identifier) {
  if (!identifier.startsWith("io.github.stackmooa.check.")) throw new Error(`${identifier} is not a name of the check command`);
  return join(process.env.LOCALAPPDATA, identifier);
}

export async function clearData(identifier) {
  await removeFolder(dataFolder(identifier));
}

/** Only from the temporary folder: from anywhere else the app enters itself in the login programs. One copy for all starts, because Windows looks through every new program once. */
export function copyToTemporary(exe) {
  const folder = mkdtempSync(join(tmpdir(), "stackmooa-check-app-"));
  const copy = join(folder, "stackmooa.exe");
  copyFileSync(exe, copy);
  return { copy, remove: () => removeFolder(folder) };
}

/** Windows holds on to files for a moment after a program has ended. */
async function removeFolder(folder) {
  for (let left = 20; existsSync(folder); left--) {
    try {
      rmSync(folder, { recursive: true, force: true });
    } catch (error) {
      if (left === 0) throw error;
    }
    if (existsSync(folder)) await sleep(250);
  }
}

class Page {
  #socket;
  #next = 1;
  #waiting = new Map();
  events = [];

  static async open(url) {
    const page = new Page();
    page.#socket = new WebSocket(url);
    await new Promise((done, fail) => {
      page.#socket.onopen = done;
      page.#socket.onerror = () => fail(new Error("the debugging port refused"));
    });
    page.#socket.onmessage = ({ data }) => page.#take(JSON.parse(data));
    page.#socket.onclose = () => {
      for (const { fail } of page.#waiting.values()) fail(new Error("the window is gone"));
    };
    return page;
  }

  #take(message) {
    if (!message.id) return void this.events.push(message);
    const waiting = this.#waiting.get(message.id);
    this.#waiting.delete(message.id);
    if (message.error) waiting?.fail(new Error(message.error.message));
    else waiting?.done(message.result);
  }

  send(method, params = {}) {
    const id = this.#next++;
    this.#socket.send(JSON.stringify({ id, method, params }));
    return new Promise((done, fail) => this.#waiting.set(id, { done, fail }));
  }

  async eval(expression) {
    const { result, exceptionDetails } = await this.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  }

  /** A real press of the first button that shows one of these labels. False if there is none. */
  async press(labels) {
    const spot = await this.eval(`(() => { const b = [...document.querySelectorAll("button")].find((one) => ${JSON.stringify(labels)}.includes(one.textContent.trim())); if (!b) return null; const r = b.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
    if (!spot) return false;
    for (const type of ["mousePressed", "mouseReleased"]) await this.send("Input.dispatchMouseEvent", { type, ...spot, button: "left", clickCount: 1 });
    return true;
  }

  close() {
    this.#socket.close();
  }
}

/** Starts the app once, calls `look(page, facts)` when the first screen stands, and always ends the app. */
export async function openApp(exe, look) {
  const port = await freePort();
  const started = Date.now();
  const app = spawn(exe, [], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` }, stdio: "ignore", windowsHide: false });
  let failure = null;
  app.on("error", (error) => (failure = error));
  const guard = spawn(process.execPath, ["-e", GUARD, String(app.pid)], { stdio: ["pipe", "ignore", "ignore"], detached: true, windowsHide: true });
  const guardEnded = new Promise((done) => guard.on("exit", done));
  try {
    const page = await connect(port, started, () => failure ?? (app.exitCode === null ? null : new Error(`the app ended by itself with ${app.exitCode}`)));
    const watching = watchStart(page);
    for (const domain of ["Runtime", "Log", "Page"]) await page.send(`${domain}.enable`);
    const first = await Promise.race([watching, sleep(START_LIMIT_MS).then(() => null)]);
    if (!first) throw new Error(`no first screen within ${START_LIMIT_MS / 1000} s`);
    const result = await look(page, { startMs: Math.round(first.at - started), isLate: first.late, pid: app.pid });
    const messages = consoleMessages(page.events);
    page.close();
    return { ...result, startMs: Math.round(first.at - started), isLate: first.late, ...messages };
  } finally {
    guard.stdin.end();
    await guardEnded;
  }
}

/** The page can still change once while it loads. Then the question went to the old one and is asked again. */
async function watchStart(page) {
  for (;;) {
    try {
      return await page.eval(WATCH_START);
    } catch (error) {
      if (!/context was destroyed|navigated|Cannot find (default execution )?context/i.test(error.message)) throw error;
    }
  }
}

async function connect(port, started, problem) {
  while (Date.now() - started < START_LIMIT_MS) {
    if (problem()) throw problem();
    try {
      const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      const page = pages.find((one) => one.type === "page" && one.url.startsWith("http://tauri.localhost"));
      if (page) return await Page.open(page.webSocketDebuggerUrl);
    } catch {
      // The port opens a little after the start.
    }
    await sleep(15);
  }
  throw new Error("the window did not open");
}

function consoleMessages(events) {
  const errors = [];
  const warnings = [];
  for (const { method, params } of events) {
    if (method === "Runtime.exceptionThrown") errors.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
    if (method === "Runtime.consoleAPICalled") {
      const text = params.args.map((one) => one.value ?? one.description ?? "").join(" ");
      if (["error", "assert"].includes(params.type)) errors.push(text);
      if (params.type === "warning") warnings.push(text);
    }
    if (method === "Log.entryAdded") {
      const text = `${params.entry.source}: ${params.entry.text}`;
      if (params.entry.level === "error") errors.push(text);
      if (params.entry.level === "warning") warnings.push(text);
    }
  }
  return { errors: [...new Set(errors)], warnings: [...new Set(warnings)] };
}

const CPU = `
$root = [int]$env:CHECK_PID; $seconds = [int]$env:CHECK_SECONDS
function Read-Tree {
  $all = Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,KernelModeTime,UserModeTime,CreationDate
  $ids = @{ $root = $true }; do { $n = $ids.Count; foreach ($p in $all) { if ($ids[[int]$p.ParentProcessId]) { $ids[[int]$p.ProcessId] = $true } } } while ($ids.Count -gt $n)
  $times = @{}; foreach ($p in $all) { if ($ids[[int]$p.ProcessId]) { $times[[int]$p.ProcessId] = [double]$p.KernelModeTime + [double]$p.UserModeTime } }; $times
}
$a = Read-Tree; $t = Get-Date; Start-Sleep -Seconds $seconds; $b = Read-Tree; $wall = ((Get-Date) - $t).TotalSeconds
$used = 0; foreach ($id in $b.Keys) { $before = 0; if ($a.ContainsKey($id)) { $before = $a[$id] }; $used += $b[$id] - $before }
[string]::Format([Globalization.CultureInfo]::InvariantCulture, "{0:F2} {1}", ($used / 1e7 / $wall * 100), $b.Count)`;

/** Percent of ONE processor core that the app and all its web view processes take. */
export async function processorShare(pid, seconds) {
  const child = spawn("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", CPU], { env: { ...process.env, CHECK_PID: String(pid), CHECK_SECONDS: String(seconds) }, windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
  let out = "";
  let trouble = "";
  child.stdout.on("data", (data) => (out += data));
  child.stderr.on("data", (data) => (trouble += data));
  await new Promise((done) => child.on("close", done));
  const [share, count] = out.trim().split(" ").map(Number);
  if (!Number.isFinite(share) || !(count > 1)) throw new Error(`processor share not measured: ${trouble || out}`);
  return share;
}

/** Frames the main thread gets while something moves. Not run together with the processor share: it costs time itself. */
export const frames = (page, ms) => page.eval(`new Promise((done) => {
  const at = []; const from = performance.now();
  const step = (now) => { at.push(now); if (now - from < ${ms}) return requestAnimationFrame(step); const gaps = at.slice(1).map((t, i) => t - at[i]); done({ perSecond: Math.round((at.length - 1) / ((at.at(-1) - at[0]) / 1000)), longestGapMs: Math.round(Math.max(...gaps)) }); };
  requestAnimationFrame(step);
})`);

/** Names of what still moves, without end, and of everything that is moving now. */
export const movements = (page) => page.eval(`document.getAnimations().filter((a) => a.playState === "running").map((a) => ({ name: a.animationName ?? a.transitionProperty ?? "script", on: a.effect?.target?.className?.baseVal ?? a.effect?.target?.className ?? "", isEndless: a.effect?.getComputedTiming().endTime === Infinity }))`);

const LOGIN = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/** True if the app put itself into the login programs. The entry is taken out again; its name is one of ours. */
export function tookLoginEntry(product) {
  const run = (...args) => spawnSync("reg", args, { encoding: "utf8", windowsHide: true });
  if (!product.startsWith("StackMooa check ")) throw new Error(`${product} is not a name of the check command`);
  if (run("query", LOGIN, "/v", product).status !== 0) return false;
  run("delete", LOGIN, "/v", product, "/f");
  return true;
}
