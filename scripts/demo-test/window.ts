// Tries the demo in a real window of the app: the recording size, every way out of it, minimizing, and a page that loads again.
// Usage: node scripts/demo-test/window.ts <folder outside the repository for the build> [--scenes] [--hidden] [--here]
//   --scenes  also plays every scene to its end and looks for errors in the console (about 5 minutes, the window stands outside the screen)
//   --here    shows the window on the screen in use; without it nobody sees it, because it stands on a desktop of its own
//   --hidden  also closes the window during a recording and waits until the app throws it away (about 10 minutes)
// The build has a name and an identifier of its own. The app is closed at the end, and its data folder and its entry for the login are deleted.
import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { isAbsolute, join, relative, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const PRODUCT = "StackMooaDemoTest";
const IDENTIFIER = "io.github.stackmooa.demotest";
const PORT = 47616;
/** Set to the built program where this file already runs on the desktop of its own. */
const APART = "STACKMOOA_DEMO_TEST_APART";
const PAGE = { width: 1280, height: 800 };
/** The app looks for the size ten times a second, for at most six seconds. */
const FITS_WITHIN = 8000;
/** Ten minutes until a hidden window is thrown away, and some time to do it. */
const THROWN_AWAY_AFTER = 10 * 60_000 + 15_000;

type Box = [left: number, top: number, right: number, bottom: number];
interface Look { gone: boolean; rect: Box; work: Box; maximized: boolean; minimized: boolean; visible: boolean }
interface Answer { result?: { result?: { value?: unknown }; exceptionDetails?: { exception?: { description?: string } } } }

const root = fileURLToPath(new URL("../../", import.meta.url));
const [given, ...options] = process.argv.slice(2);
const out = resolve(given ?? "");
const fromRoot = relative(root, out);
if (process.platform !== "win32") throw new Error("This works on Windows only.");
if (!given || !(fromRoot.startsWith("..") || isAbsolute(fromRoot))) throw new Error("Name a folder outside the repository.");
const local = process.env["LOCALAPPDATA"];
if (!local) throw new Error("There is no LOCALAPPDATA.");
const data = join(local, IDENTIFIER);

const texts = ["ko", "en"].map((locale) => JSON.parse(readFileSync(join(root, `docs/stage1/locales/${locale}.json`), "utf8")) as Record<string, string>);
const said = (key: string): string => JSON.stringify(texts.map((all) => all[key]));

function build(): string {
  mkdirSync(out, { recursive: true });
  const target = join(out, "target");
  const config = join(out, "config.json");
  writeFileSync(config, JSON.stringify({ productName: PRODUCT, identifier: IDENTIFIER }));
  const env = { ...process.env, CARGO_TARGET_DIR: target, CARGO_BUILD_JOBS: "4", CARGO_PROFILE_RELEASE_LTO: "off", CARGO_PROFILE_RELEASE_CODEGEN_UNITS: "16" };
  const built = spawnSync(process.execPath, [join(root, "node_modules/@tauri-apps/cli/tauri.js"), "build", "--no-bundle", "--config", config], { cwd: root, env, stdio: "inherit" });
  if (built.status !== 0) throw new Error("The app was not built.");
  return join(target, "release/stackmooa.exe");
}

const problems: string[] = [];
function check(what: string, isRight: boolean, seen: unknown): void {
  console.log(`${isRight ? "ok  " : "FAIL"} ${what}${isRight ? "" : `: ${JSON.stringify(seen)}`}`);
  if (!isRight) problems.push(what);
}

/** The page of the app, driven through the debugging port of the web view. */
class Page {
  static readonly errors: string[] = [];
  #socket: WebSocket;
  #waiting = new Map<number, (answer: Answer) => void>();
  #last = 0;

  private constructor(socket: WebSocket) {
    this.#socket = socket;
    socket.onmessage = ({ data: text }) => this.#hear(JSON.parse(String(text)));
  }

  static async open(): Promise<Page> {
    for (let tried = 0; tried < 120; tried += 1) {
      const pages = await fetch(`http://127.0.0.1:${PORT}/json`).then((answer) => answer.json(), () => []) as { type: string; url: string; webSocketDebuggerUrl: string }[];
      const found = pages.find((one) => one.type === "page" && one.url.includes("tauri.localhost"));
      if (found) {
        const socket = new WebSocket(found.webSocketDebuggerUrl);
        await new Promise((done, fail) => { socket.onopen = done; socket.onerror = fail; });
        const page = new Page(socket);
        await page.#send("Runtime.enable");
        await page.#send("Log.enable");
        return page;
      }
      await sleep(250);
    }
    throw new Error("The window of the app did not open.");
  }

  close(): void { this.#socket.close(); }

  #hear(message: Answer & { id?: number; method?: string; params?: { type?: string; entry?: { level: string } } }): void {
    if (message.id !== undefined) this.#waiting.get(message.id)?.(message);
    const { method, params } = message;
    const isError = method === "Runtime.exceptionThrown" || method === "Runtime.consoleAPICalled" && ["error", "warning", "assert"].includes(params?.type ?? "")
      || method === "Log.entryAdded" && params?.entry?.level === "error";
    if (isError) Page.errors.push(JSON.stringify(params).slice(0, 400));
  }

  #send(method: string, params: object = {}): Promise<Answer> {
    this.#last += 1;
    const id = this.#last;
    return new Promise((done) => { this.#waiting.set(id, done); this.#socket.send(JSON.stringify({ id, method, params })); });
  }

  async read<T>(expression: string): Promise<T> {
    const { result } = await this.#send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (result?.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? "The page refused.");
    return result?.result?.value as T;
  }

  /** Waits until the expression is true. Answers whether it became so. */
  async until(expression: string, within = 5000): Promise<boolean> {
    for (const end = Date.now() + within; Date.now() < end; await sleep(50)) {
      if (await this.read<boolean>(`!!(${expression})`).catch(() => false)) return true;
    }
    return false;
  }

  has = (key: string): string => `[...document.querySelectorAll("button")].some((one) => ${said(key)}.includes(one.textContent))`;

  async press(key: string): Promise<void> {
    if (!await this.until(this.has(key))) throw new Error(`There is no button ${key}.`);
    await this.read(`[...document.querySelectorAll("button")].find((one) => ${said(key)}.includes(one.textContent)).click()`);
  }

  /** The scenes in the order of the list; the one for recording comes last. */
  async pick(index: number): Promise<void> {
    await this.press("play.scenes");
    await this.until(`document.querySelectorAll(".scene").length > 1`);
    await this.read(`[...document.querySelectorAll(".scene")].at(${index}).click()`);
  }

  async start(): Promise<void> {
    await this.press("action.try_demo");
    if (!await this.until(`document.querySelector(".play-bar")`, 9000)) throw new Error("The demo did not open.");
  }

  size = (): Promise<{ width: number; height: number }> => this.read("({ width: innerWidth, height: innerHeight })");
}

const app: { program: string; main: ChildProcess | null } = { program: "", main: null };
const launch = (): ChildProcess => spawn(app.program, [], { stdio: "ignore", env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` } });

function look(...args: (string | number)[]): Look {
  const script = fileURLToPath(new URL("window.ps1", import.meta.url));
  const { stdout, stderr } = spawnSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, String(app.main?.pid), ...args.map(String)], { encoding: "utf8" });
  if (!stdout.trim()) throw new Error(stderr);
  return JSON.parse(stdout) as Look;
}

const isSame = (one: Look, other: Look): boolean => one.maximized === other.maximized && one.rect.every((edge, index) => edge === other.rect[index]);

async function record(page: Page, name: string): Promise<Look> {
  await page.pick(-1);
  const fits = await page.until(`innerWidth === ${PAGE.width} && innerHeight === ${PAGE.height}`, FITS_WITHIN);
  await sleep(300);
  const now = look();
  const middle = (box: Box): [number, number] => [(box[0] + box[2]) / 2, (box[1] + box[3]) / 2];
  const [at, wanted] = [middle(now.rect), middle(now.work)];
  check(`${name}: the page is exactly ${PAGE.width}x${PAGE.height}`, fits && !now.maximized, await page.size());
  // The frame nobody sees is wider below than above.
  check(`${name}: the window stands in the middle`, at.every((one, index) => Math.abs(one - wanted[index]!) <= 8), now);
  return now;
}

const WAYS_OUT: Record<string, (page: Page) => Promise<void>> = {
  "another scene": (page) => page.pick(0),
  "the end of the demo": (page) => page.press("play.stop"),
  "a page that loads again": async (page) => {
    const before = Page.errors.length;
    await page.read("setTimeout(() => location.reload())");
    await sleep(500);
    await page.until(page.has("action.try_demo"));
    // Tauri warns about requests of the page that is gone. Everything else counts.
    const isOfOldPage = (one: string): boolean => /IPC custom protocol failed|Couldn't find callback id/.test(one);
    Page.errors.splice(before, Infinity, ...Page.errors.slice(before).filter((one) => !isOfOldPage(one)));
  },
};

async function recordings(page: Page): Promise<void> {
  for (const before of ["normal", "maximized"]) {
    for (const [name, leave] of Object.entries(WAYS_OUT)) {
      look("restore");
      look("place", 150, 80, 1100, 760);
      const own = look(before === "maximized" ? "maximize" : "look");
      await record(page, `recording from a ${before} window`);
      await leave(page);
      await sleep(1200);
      const after = look();
      check(`${name} gives the ${before} window back`, isSame(own, after), { own, after });
      if (await page.until(page.has("action.try_demo"), 500)) await page.start();
      else check(`${name} keeps the demo open`, name === "another scene", "the first screen is not there");
    }
  }
  look("restore");
  const own = look("place", 150, 80, 1100, 760);
  await record(page, "recording once more");
  const moved = look("place", 200, 100, 1150, 700);
  await sleep(1500);
  check("a window moved during a recording stays there", isSame(moved, look()), { moved, now: look() });
  await page.pick(0);
  await sleep(1200);
  check("and gets its own place back afterwards", isSame(own, look()), { own, now: look() });
}

async function pauses(page: Page): Promise<void> {
  await page.press("play.restart");
  check("the scene plays", await page.until(page.has("play.pause")), null);
  look("minimize");
  check("minimizing pauses the scene", await page.until(page.has("play.play"), 2000), null);
  look("restore");
  await page.press("play.play");
  check("and it plays on when pressed", await page.until(page.has("play.pause"), 2000), null);
}

async function scenes(page: Page): Promise<void> {
  look("place", 10_000, 100, 1100, 760);
  await page.press("play.scenes");
  await page.until(`document.querySelectorAll(".scene").length > 1`);
  const count = await page.read<number>(`document.querySelectorAll(".scene").length`);
  await page.read(`document.querySelector("dialog")?.close()`);
  for (let index = 0; index < count; index += 1) {
    const before = Page.errors.length;
    await page.pick(index);
    await sleep(1000);
    const ended = await page.until(`${said("play.over")}.some((text) => document.querySelector(".play-bar").textContent.includes(text))`, 60_000);
    check(`scene ${index + 1} plays to its end without an error in the console`, ended && Page.errors.length === before, Page.errors.slice(before));
  }
}

async function thrownAway(page: Page): Promise<void> {
  look("restore");
  await page.pick(0);
  await sleep(1200);
  const own = look("place", 150, 80, 1100, 760);
  await record(page, "recording before the window is closed");
  look("close");
  await sleep(THROWN_AWAY_AFTER);
  check("a window hidden for ten minutes is thrown away", look().gone, look());
  page.close();
  launch();
  const again = await Page.open();
  check("the app opens at the first screen again", await again.until(again.has("action.try_demo"), 8000), null);
  check("in the place the person had chosen", isSame(own, look()), { own, now: look() });
}

function cleanUp(): void {
  if (app.main?.pid) spawnSync("taskkill", ["/F", "/T", "/PID", String(app.main.pid)], { stdio: "ignore" });
  const run = String.raw`HKCU\Software\Microsoft\Windows\CurrentVersion`;
  for (const key of [String.raw`${run}\Run`, String.raw`${run}\Explorer\StartupApproved\Run`]) spawnSync("reg", ["delete", key, "/v", PRODUCT, "/f"], { stdio: "ignore" });
  rmSync(data, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  check("nothing is left of the app", !existsSync(data), data);
}

/** Runs this file once more on a desktop of its own, so that no window shows on the screen of whoever uses this PC. */
function runApart(): number {
  const words = (args: string[]): string => args.map((one) => `"${one}"`).join(" ");
  const output = join(out, "trial.txt");
  const line = words([process.execPath, fileURLToPath(import.meta.url), out, ...options]);
  const script = fileURLToPath(new URL("apart.ps1", import.meta.url));
  const { status } = spawnSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, line, output], { env: { ...process.env, [APART]: app.program }, stdio: "inherit" });
  console.log(readFileSync(output, "utf8"));
  return status ?? 1;
}

app.program = process.env[APART] ?? build();
if (!options.includes("--here") && !process.env[APART]) process.exit(runApart());
if (existsSync(data)) throw new Error(`${data} is there already. Is another trial running?`);
try {
  app.main = launch();
  const page = await Page.open();
  await page.start();
  await recordings(page);
  await pauses(page);
  if (options.includes("--scenes")) await scenes(page);
  if (options.includes("--hidden")) await thrownAway(page);
  check("the console shows no error", Page.errors.length === 0, Page.errors);
} catch (error) {
  check("the trial ran to its end", false, String(error));
} finally {
  cleanUp();
}
console.log(problems.length ? `${problems.length} problems` : `Everything is as promised. The build is left in ${out}`);
process.exit(problems.length ? 1 : 0);
