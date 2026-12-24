// 업데이트 시험이 운영체제마다 다르게 하는 일. 시험의 차례는 run.ts에 하나뿐이다.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const PRODUCT = "StackMooaUpdateTest";
export const IDENTIFIER = "io.github.stackmooa.updatetest";
export const HOST = "127.0.0.1";
export const PORT = 47615;

export interface Usage {
  cpuMs: number;
  memoryMb: number;
}

export interface Platform {
  /** tauri build가 만들 것과 그 폴더 */
  bundle: "nsis" | "app";
  folder: string;
  /** 업데이트 파일의 끝. 서명은 여기에 .sig를 붙인다 */
  ending: string;
  /** 만든 폴더에서 이 판의 업데이트 파일의 이름 */
  artifact(version: string): string;
  /** latest.json에 적는 이름 */
  target: string;
  data: string;
  log: string;
  install(folder: string): void;
  version(): string;
  /** 설치 프로그램이 마지막으로 돈 때(ms). 같은 판을 다시 설치해도 바뀐다 */
  installedAt(): number;
  pids(): string[];
  /** 이미 켜져 있어도 하나 더 켜 본다. hidden이면 로그인할 때처럼 창 없이 켠다 */
  launch(hidden?: boolean): void;
  closeWindow(): void;
  quit(): void;
  /** 로그인할 때 켜는 명령. 없으면 빈 글 */
  autostart(): string;
  forgetAutostart(): void;
  /** 운영체제의 설정에서 끈 것처럼 적는다. 흉내 낼 수 없으면 없다 */
  turnOffAutostart?(): void;
  usage(pid: string): Usage;
  uninstall(): void;
  /** 시험이 남길 수 있는 폴더와 파일 */
  traces: string[];
  registryTraces(): string[];
  /** 제거 프로그램이 남기는 레지스트리 키를 지운다 */
  forgetInstaller(): void;
}

const run = (command: string, args: string[]): string => spawnSync(command, args, { encoding: "utf8" }).stdout?.trim() ?? "";
const kill = (pids: string[]): void => { for (const pid of pids) process.kill(Number(pid), "SIGKILL"); };

function windows(): Platform {
  const local = process.env["LOCALAPPDATA"] ?? "";
  if (!local) throw new Error("LOCALAPPDATA가 없다.");
  const installed = join(local, PRODUCT);
  const exe = join(installed, "stackmooa.exe");
  const data = join(local, IDENTIFIER);
  const base = String.raw`HKCU\Software\Microsoft\Windows\CurrentVersion`;
  const RUN = String.raw`${base}\Run`;
  const APPROVED = String.raw`${base}\Explorer\StartupApproved\Run`;
  const UNINSTALL = String.raw`${base}\Uninstall` + `\\${PRODUCT}`;
  /** tauri.conf.json의 bundle.publisher. 설치 프로그램이 이 아래에 설치한 자리와 언어를 적고, 조용히 제거하면 남긴다. */
  const MAKER = String.raw`HKCU\Software\StackMooa`;
  const INSTALLER = `${MAKER}\\${PRODUCT}`;
  const shell = (command: string): string => run("powershell", ["-NoProfile", "-Command", command]);
  const query = (key: string): string => run("reg", ["query", key, "/v", PRODUCT]);
  const remove = (key: string): void => { if (query(key)) spawnSync("reg", ["delete", key, "/v", PRODUCT, "/f"]); };
  const pids = (): string[] => shell(`Get-Process stackmooa -ErrorAction SilentlyContinue | Where-Object Path -eq '${exe}' | ForEach-Object Id`).split(/\s+/).filter(Boolean);
  return {
    bundle: "nsis",
    folder: "nsis",
    ending: ".exe",
    artifact: (version) => `${PRODUCT}_${version}_x64-setup.exe`,
    target: "windows-x86_64",
    data,
    log: join(data, "logs", "stackmooa.log"),
    install: (folder) => { spawnSync(join(folder, "0.0.1.exe"), ["/S"]); },
    installedAt: () => statSync(join(installed, "uninstall.exe")).mtimeMs,
    version: () => shell(`(Get-Item '${exe}').VersionInfo.ProductVersion`),
    pids,
    launch: (hidden = false) => { spawn(exe, hidden ? ["--hidden"] : [], { detached: true, stdio: "ignore" }).unref(); },
    closeWindow: () => { for (const pid of pids()) spawnSync("taskkill", ["/PID", pid]); },
    quit: () => {
      const script = fileURLToPath(new URL("tray-quit.ps1", import.meta.url));
      for (const pid of pids()) spawnSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, pid], { stdio: "inherit" });
    },
    autostart: () => query(RUN),
    forgetAutostart: () => remove(RUN),
    turnOffAutostart: () => { spawnSync("reg", ["add", APPROVED, "/v", PRODUCT, "/t", "REG_BINARY", "/d", "030000000102030405060708", "/f"]); },
    usage: (pid) => {
      const [cpuMs = 0, memoryMb = 0] = shell(`$p = Get-Process -Id ${pid}; $p.TotalProcessorTime.TotalMilliseconds; $p.WorkingSet64 / 1MB`).split(/\s+/).map(Number);
      return { cpuMs, memoryMb };
    },
    uninstall: () => {
      for (const pid of pids()) spawnSync("taskkill", ["/F", "/T", "/PID", pid]);
      const uninstaller = join(installed, "uninstall.exe");
      if (existsSync(uninstaller)) spawnSync(uninstaller, ["/S"]);
      remove(APPROVED);
    },
    traces: [installed, data],
    registryTraces: () => [RUN, APPROVED].filter((key) => query(key)).concat([UNINSTALL, INSTALLER].filter((key) => run("reg", ["query", key]))),
    forgetInstaller: () => {
      spawnSync("reg", ["delete", INSTALLER, "/f"]);
      // 진짜 앱도 설치했으면 그 키가 옆에 있다. 비었을 때만 지운다.
      const maker = spawnSync("reg", ["query", MAKER], { encoding: "utf8" });
      if (maker.status === 0 && !maker.stdout.trim()) spawnSync("reg", ["delete", MAKER, "/f"]);
    },
  };
}

/** 아직 돌려 보지 못했다. CI의 macOS에서 손으로 돌린다(.github/workflows/update-test.yml). */
function macos(): Platform {
  const library = join(homedir(), "Library");
  const app = join(homedir(), "Applications", `${PRODUCT}.app`);
  const exe = join(app, "Contents/MacOS/stackmooa");
  const data = join(library, "Application Support", IDENTIFIER);
  const plist = join(library, "LaunchAgents", `${PRODUCT}.plist`);
  const pids = (): string[] => run("pgrep", ["-f", exe]).split(/\s+/).filter(Boolean);
  const script = (...lines: string[]): void => { spawnSync("osascript", lines.flatMap((line) => ["-e", line]), { stdio: "inherit" }); };
  return {
    bundle: "app",
    folder: "macos",
    ending: ".app.tar.gz",
    artifact: () => `${PRODUCT}.app.tar.gz`,
    target: process.arch === "arm64" ? "darwin-aarch64" : "darwin-x86_64",
    data,
    log: join(library, "Logs", IDENTIFIER, "stackmooa.log"),
    install: (folder) => {
      mkdirSync(join(homedir(), "Applications"), { recursive: true });
      spawnSync("tar", ["-xzf", join(folder, "0.0.1.app.tar.gz"), "-C", join(homedir(), "Applications")], { stdio: "inherit" });
    },
    installedAt: () => statSync(app).ctimeMs,
    version: () => run("plutil", ["-extract", "CFBundleShortVersionString", "raw", join(app, "Contents/Info.plist")]),
    pids,
    launch: (hidden = false) => { spawnSync("open", ["-n", app, ...(hidden ? ["--args", "--hidden"] : [])], { stdio: "inherit" }); },
    // Cmd+W는 위쪽 메뉴의 "윈도우 닫기"를 거친다.
    closeWindow: () => script(`tell application id "${IDENTIFIER}" to activate`, "delay 1", 'tell application "System Events" to keystroke "w" using command down'),
    quit: () => script(`tell application id "${IDENTIFIER}" to quit`),
    autostart: () => (existsSync(plist) ? readFileSync(plist, "utf8") : ""),
    forgetAutostart: () => rmSync(plist, { force: true }),
    usage: (pid) => {
      const [time = "0", rss = "0"] = run("ps", ["-o", "cputime=,rss=", "-p", pid]).split(/\s+/);
      const seconds = time.split(":").reduce((sum, part) => sum * 60 + Number(part), 0);
      return { cpuMs: seconds * 1000, memoryMb: Number(rss) / 1024 };
    },
    uninstall: () => kill(pids()),
    traces: [app, data, plist, ...["Logs", "Caches", "WebKit"].map((name) => join(library, name, IDENTIFIER))],
    registryTraces: () => [],
    forgetInstaller: () => undefined,
  };
}

export function platform(): Platform {
  if (process.platform === "win32") return windows();
  if (process.platform === "darwin") return macos();
  throw new Error("Windows와 macOS에서만 돈다.");
}
