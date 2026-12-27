// Opens the preview in the browser that Windows brings along, without a window, and talks to it. No package is needed for that.

import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import { createServer } from "vite";

const PORT = 4397;
const START_MS = 30_000;
/** Without the last switch Edge may show its own window for tabs. */
const SWITCHES = ["--headless=new", "--remote-debugging-port=0", "--no-first-run", "--disable-extensions", "--disable-sync", "--disable-background-networking", "--disable-features=msWindowTabManagerPublic"];
const PLACES = [process.env["ProgramFiles(x86)"], process.env["ProgramFiles"]].flatMap((folder) => (folder ? [join(folder, "Microsoft/Edge/Application/msedge.exe")] : []));

type Reply = { id?: number; method?: string; params?: Record<string, unknown>; result?: Record<string, unknown>; error?: { message: string } };

export interface Page {
  size: (width: number, height: number) => Promise<void>;
  /** Holds for what is opened after it */
  zone: (name: string) => Promise<void>;
  open: (query: string) => Promise<void>;
  /** Runs a function of the page. It must not use anything from outside itself. */
  run: <Args extends unknown[], Value>(work: (...args: Args) => Value | Promise<Value>, ...args: Args) => Promise<Value>;
  /** What is seen now, as a PNG in base64 */
  picture: () => Promise<string>;
  key: (key: string, code: string, keyCode: number) => Promise<void>;
  /** Errors since the last call */
  errors: () => string[];
  close: () => Promise<void>;
}

async function until<Value>(find: () => Value | null | undefined, what: string): Promise<Value> {
  const end = Date.now() + START_MS;
  while (Date.now() < end) {
    const found = find();
    if (found) return found;
    await wait(50);
  }
  throw new Error(`Waited too long for ${what}`);
}

async function connect(address: string): Promise<{ send: (method: string, params?: object) => Promise<Record<string, unknown>>; onEvent: (hear: (reply: Reply) => void) => void; end: () => void }> {
  const socket = new WebSocket(address);
  await new Promise((done, fail) => { socket.addEventListener("open", done, { once: true }); socket.addEventListener("error", fail, { once: true }); });
  const waiting = new Map<number, { done: (value: Record<string, unknown>) => void; fail: (error: Error) => void }>();
  const hearing: ((reply: Reply) => void)[] = [];
  let last = 0;
  socket.addEventListener("message", ({ data }) => {
    const reply = JSON.parse(String(data)) as Reply;
    if (reply.id === undefined) { hearing.forEach((hear) => hear(reply)); return; }
    const asked = waiting.get(reply.id);
    waiting.delete(reply.id);
    if (reply.error) asked?.fail(new Error(reply.error.message)); else asked?.done(reply.result ?? {});
  });
  return {
    send: (method, params = {}) => new Promise((done, fail) => { last += 1; waiting.set(last, { done, fail }); socket.send(JSON.stringify({ id: last, method, params })); }),
    onEvent: (hear) => { hearing.push(hear); },
    end: () => socket.close(),
  };
}

export async function openPage(): Promise<Page> {
  const edge = PLACES.find((one) => existsSync(one));
  if (!edge) throw new Error("Microsoft Edge is not where Windows installs it");
  const server = await createServer({ server: { port: PORT, strictPort: true, hmr: false }, logLevel: "error" });
  await server.listen();
  const profile = mkdtempSync(join(tmpdir(), "stackmooa-screen-"));
  const browser = spawn(edge, [...SWITCHES, `--user-data-dir=${profile}`, "about:blank"], { stdio: "ignore" });
  const portFile = join(profile, "DevToolsActivePort");
  const port = await until(() => (existsSync(portFile) ? readFileSync(portFile, "utf8").split("\n")[0] : null), "the browser");
  const [tab] = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json() as { type: string; webSocketDebuggerUrl: string }[]).filter((one) => one.type === "page");
  const { send, onEvent, end } = await connect(tab!.webSocketDebuggerUrl);
  const heard: string[] = [];
  onEvent(({ method, params }) => {
    if (method === "Runtime.exceptionThrown") heard.push(JSON.stringify(params).slice(0, 400));
    if (method === "Runtime.consoleAPICalled" && ["error", "warning", "assert"].includes(String(params?.["type"]))) heard.push(JSON.stringify(params?.["args"]).slice(0, 400));
    // What the browser itself says, for example about a wrong attribute. A missing icon of the preview is none of the screen's business.
    const entry = params?.["entry"] as { level: string; text: string; url?: string } | undefined;
    if (method === "Log.entryAdded" && entry && ["error", "warning"].includes(entry.level) && !entry.url?.endsWith("/favicon.ico")) heard.push(`${entry.text} ${entry.url ?? ""}`.slice(0, 400));
  });
  await Promise.all([send("Page.enable"), send("Runtime.enable"), send("Log.enable")]);
  // A Windows Server has its animations switched off, and then the page rightly stands still.
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "no-preference" }] });
  const run: Page["run"] = async (work, ...args) => {
    const { result, exceptionDetails } = await send("Runtime.evaluate", { expression: `(${work.toString()})(...${JSON.stringify(args)})`, awaitPromise: true, returnByValue: true }) as { result: { value: never }; exceptionDetails?: unknown };
    if (exceptionDetails) throw new Error(JSON.stringify(exceptionDetails).slice(0, 600));
    return result.value;
  };
  return {
    size: async (width, height) => { await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }); },
    zone: async (timezoneId) => { await send("Emulation.setTimezoneOverride", { timezoneId }); },
    open: async (query) => {
      const loaded = new Promise<void>((done) => { const hear = ({ method }: Reply): void => { if (method === "Page.loadEventFired") done(); }; onEvent(hear); });
      await send("Page.navigate", { url: `http://localhost:${PORT}/preview.html?${query}` });
      await loaded;
      await run(async () => {
        while (!document.querySelector("h1")) await new Promise((done) => { setTimeout(done, 20); });
        await document.fonts.ready;
      });
    },
    run,
    picture: async () => String((await send("Page.captureScreenshot", { format: "png" }))["data"]),
    key: async (key, code, keyCode) => {
      const shared = { key, code, windowsVirtualKeyCode: keyCode, ...(key === "Enter" ? { text: "\r" } : {}) };
      await send("Input.dispatchKeyEvent", { type: "keyDown", ...shared });
      await send("Input.dispatchKeyEvent", { type: "keyUp", ...shared });
    },
    errors: () => heard.splice(0),
    close: async () => {
      await send("Browser.close").catch(() => undefined);
      end();
      await new Promise((done) => { if (browser.exitCode === null) browser.once("exit", done); else done(null); });
      await server.close();
      rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
    },
  };
}
