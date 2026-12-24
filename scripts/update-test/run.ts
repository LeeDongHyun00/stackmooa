// 시험판을 이 컴퓨터에 설치해 창 없이 켜진 뒤의 저절로 설치, 0.0.1 → 0.0.2(화면이 명령을 부름) → 0.0.3(끝낼 때) 업데이트와 창 닫기, 자동 실행을 확인하고 모두 지운다.
// 쓰기: node scripts/update-test/run.ts <build.ts가 만든 폴더>
import { spawn } from "node:child_process";
import { appendFileSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { platform } from "./platform.ts";

const WAIT_MS = 90_000;
const MEASURE_S = 20;
/** 아무 일도 일어나지 않는 것을 볼 때 기다리는 시간 */
const QUIET_MS = 8000;

const os = platform();
const folder = resolve(process.argv[2] ?? "");
const report = join(folder, "result.log");

function say(line: string): void {
  appendFileSync(report, `${line}\n`);
  process.stdout.write(`${line}\n`);
}

function check(name: string, ok: boolean, detail = ""): void {
  say(`${ok ? "통과" : "실패"}  ${name}${detail ? ` (${detail})` : ""}`);
  if (!ok) process.exitCode = 1;
}

const offer = (name: string): void => writeFileSync(join(folder, "offer.txt"), name);
const read = (file: string): string => (existsSync(file) ? readFileSync(file, "utf8") : "");
const isAsked = (version: string): boolean => read(join(folder, "requests.log")).includes(`/${version}${os.ending}`);
const isRunning = (version: string): boolean => os.version() === version && os.pids().length === 1;

function setting(name: string): unknown {
  const db = new DatabaseSync(join(os.data, "stackmooa.db"), { readOnly: true });
  try {
    return db.prepare("SELECT value_json AS value FROM setting WHERE name = ?").get(name)?.["value"];
  } finally {
    db.close();
  }
}

async function until(test: () => boolean): Promise<boolean> {
  const end = Date.now() + WAIT_MS;
  while (Date.now() < end) {
    try {
      if (test()) return true;
    } catch {
      // 설치하는 동안에는 파일이 잠깐 없거나 잠겨 있다.
    }
    await sleep(1000);
  }
  return false;
}

/** 로그인할 때처럼 창 없이 켜졌을 때. 시험용 화면은 어느 판이든 창이 열리면 locale을 저장하므로, 값이 없으면 창이 없었던 것이다. */
async function unseen(): Promise<void> {
  const downloads = (version: string): number => read(join(folder, "requests.log")).split(`/${version}${os.ending}`).length - 1;
  offer("0.0.4-stuck");
  os.install(folder);
  const first = os.installedAt();
  os.launch(true);
  check("창 없이 켜지면 받은 판을 저절로 설치하고 다시 켜진다", (await until(() => os.installedAt() > first && downloads("0.0.4-stuck") === 2)) && (await until(() => isRunning("0.0.1"))));
  await sleep(QUIET_MS);
  const [still] = os.pids();
  const second = os.installedAt();
  await sleep(QUIET_MS);
  check("설치해도 옛 판이면 또 설치하지 않는다", still !== undefined && os.pids()[0] === still && os.installedAt() === second && downloads("0.0.4-stuck") === 2);
  check("설치해 본 판을 적어 두었다", setting("update_tried_unseen") === '"0.0.4"');

  await kill();
  offer("0.0.2");
  os.launch(true);
  check("다음에 창 없이 켜지면 더 새 판을 설치한다 (0.0.1 → 0.0.2)", await until(() => isRunning("0.0.2")));
  await sleep(QUIET_MS);
  check("그동안 창을 열지 않았다", isRunning("0.0.2") && setting("locale") === undefined);
  await remove();
  rmSync(join(folder, "requests.log"), { force: true });
}

/** 컴퓨터를 끌 때처럼 끝내기를 거치지 않고 끝낸다. */
async function kill(): Promise<void> {
  for (const pid of os.pids()) process.kill(Number(pid), "SIGKILL");
  await until(() => os.pids().length === 0);
}

async function firstVersion(): Promise<void> {
  offer("0.0.2-wrong");
  os.install(folder);
  check("0.0.1이 설치된다", os.version() === "0.0.1");
  os.launch();
  check("틀린 키로 서명한 판을 내려받는다", await until(() => isAsked("0.0.2-wrong")));
  await sleep(QUIET_MS);
  check("틀린 키로 서명한 판은 설치하지 않는다", isRunning("0.0.1"));
  check("처음 켜면 자동 실행이 등록된다", os.autostart().includes("--hidden"));
  check("0.0.1이 값을 저장한다", setting("theme") === '"dark"' && setting("locale") === '"en"');

  const [first] = os.pids();
  os.closeWindow();
  await sleep(3000);
  check("창을 닫아도 살아 있다", os.pids()[0] === first);
  check("창을 닫은 것을 앱이 알았다", await until(() => setting("still_open_told") === "true"));
  os.launch();
  await sleep(3000);
  check("다시 켜도 하나만 돈다", os.pids().length === 1 && os.pids()[0] === first);
}

async function updates(): Promise<void> {
  offer("0.0.2");
  check("0.0.1 → 0.0.2 (화면이 설치를 시키면 설치하고 다시 켜진다)", await until(() => isRunning("0.0.2")));
  offer("0.0.3");
  check("서명 키를 바꾼 0.0.3을 내려받는다", await until(() => isAsked("0.0.3")));
  await sleep(QUIET_MS);
  check("끝내기 전에는 설치하지 않는다", isRunning("0.0.2"));
  os.quit();
  check("0.0.2 → 0.0.3 (끝낼 때 설치하고 꺼진 채로 있다)", await until(() => os.version() === "0.0.3" && os.pids().length === 0));
  await sleep(QUIET_MS);
  check("설치한 뒤 다시 켜지지 않는다", os.pids().length === 0);
}

async function lastVersion(): Promise<void> {
  os.forgetAutostart();
  os.launch();
  check("0.0.3이 0.0.1의 값을 읽는다", await until(() => setting("motion") === '"reduced"') && setting("theme") === '"dark"');
  check("지워진 자동 실행을 다시 등록한다", await until(() => os.autostart().includes("--hidden")));
  await measureHidden();
  const log = read(os.log);
  check("틀린 키를 거절한 까닭이 앱 로그에 남는다", log.includes("업데이트를 받지 못했다") && log.includes("signature"), `${log.split("\n").length - 1}줄`);
  if (!os.turnOffAutostart) return;
  os.quit();
  await until(() => os.pids().length === 0);
  os.turnOffAutostart();
  os.forgetAutostart();
  os.launch();
  await sleep(QUIET_MS);
  check("운영체제에서 끈 자동 실행은 되살리지 않는다", os.pids().length === 1 && !os.autostart());
}

async function measureHidden(): Promise<void> {
  os.closeWindow();
  await sleep(5000);
  const [pid = ""] = os.pids();
  const before = os.usage(pid);
  await sleep(MEASURE_S * 1000);
  const after = os.usage(pid);
  const cpu = (after.cpuMs - before.cpuMs) / (MEASURE_S * 10);
  check("숨긴 동안 Rust 프로세스가 가볍다", cpu <= 1 && after.memoryMb <= 80, `CPU ${cpu.toFixed(2)}%, 메모리 ${after.memoryMb.toFixed(0)}MB`);
}

async function remove(): Promise<void> {
  os.uninstall();
  await until(() => os.version() === "" || process.platform === "darwin");
  await sleep(3000);
  if (os.autostart()) {
    say("참고  제거한 뒤에도 자동 실행 등록이 남아 직접 지웠다");
    os.forgetAutostart();
  }
  os.forgetInstaller();
  // 시작할 때 없던 것을 확인했으므로 모두 이 시험이 만든 것이다.
  // WebView2가 폴더를 늦게 놓으면 지우기가 실패하므로 놓을 때까지 다시 한다.
  await until(() => {
    for (const made of os.traces) rmSync(made, { recursive: true, force: true });
    return true;
  });
}

async function cleanUp(): Promise<void> {
  await remove();
  const left = [...os.traces.filter((one) => existsSync(one)), ...os.registryTraces()];
  check("흔적이 남지 않는다", left.length === 0, left.join(", "));
}

if (!process.argv[2]) throw new Error("build.ts가 만든 폴더를 적어야 한다.");
if (os.traces.some((one) => existsSync(one)) || os.registryTraces().length) throw new Error("앞선 시험의 흔적이 있다. 살펴보고 지운 뒤 다시 돌린다.");
for (const old of ["result.log", "requests.log"]) rmSync(join(folder, old), { force: true });
const server = spawn(process.execPath, [fileURLToPath(new URL("serve.ts", import.meta.url)), folder], { stdio: "inherit" });
try {
  await unseen();
  await firstVersion();
  await updates();
  await lastVersion();
} finally {
  server.kill();
  await cleanUp();
  say("끝");
}
