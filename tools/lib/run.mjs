// Runs commands, keeps their output in files, and lets only one session at a time do heavy work.
import { spawn } from "node:child_process";
import { closeSync, existsSync, mkdirSync, openSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { constants, setPriority, tmpdir } from "node:os";
import { join } from "node:path";

export const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Low: takes only what nobody else needs. What it starts inherits that. */
const PRIORITY = { low: constants.priority.PRIORITY_LOW, below: constants.priority.PRIORITY_BELOW_NORMAL };

/** Starts a program without a shell. The output goes to `log`. Never throws: the exit code says how it went. */
export function run(command, args, { cwd, env = {}, log, priority }) {
  const started = Date.now();
  return new Promise((done) => {
    const out = openSync(log, "w");
    const child = spawn(command, args, { cwd, env: { ...process.env, ...env }, stdio: ["ignore", out, out], windowsHide: true });
    if (priority && child.pid) setPriority(child.pid, PRIORITY[priority]);
    const end = (code, why = "") => {
      closeSync(out);
      if (why) writeFileSync(log, why, { flag: "a" });
      done({ code, seconds: (Date.now() - started) / 1000, output: readFileSync(log, "utf8") });
    };
    child.on("error", (error) => end(-1, String(error)));
    child.on("close", (code) => end(code ?? -1));
  });
}

const isAlive = (pid) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code === "EPERM";
  }
};

/** A lock for the whole PC: a folder in the temporary folder. A lock whose owner is gone is taken over. */
export async function withLock(name, work, say) {
  const folder = join(tmpdir(), `stackmooa-check-${name}.lock`);
  const owner = join(folder, "pid");
  for (let told = false; ; await sleep(1000)) {
    try {
      mkdirSync(folder);
      writeFileSync(owner, String(process.pid));
      break;
    } catch (error) {
      if (error.code !== "EEXIST") throw error;
    }
    const pid = readOwner(owner);
    if (pid !== null && !isAlive(pid)) rmSync(folder, { recursive: true, force: true });
    else if (!told) say(`waiting for "${name}": process ${pid ?? "?"} holds it`), (told = true);
  }
  const release = () => rmSync(folder, { recursive: true, force: true });
  process.once("exit", release);
  try {
    return await work();
  } finally {
    process.off("exit", release);
    release();
  }
}

function readOwner(file) {
  try {
    return Number(readFileSync(file, "utf8")) || null;
  } catch {
    return null;
  }
}

const LEFT_BEHIND_MS = 30 * 60_000;

/** While the verifier measures, the file .worktrees/quiet is there and nobody starts a build or a long test run. */
export async function whileNotQuiet(file, say) {
  for (let told = false; existsSync(file) && Date.now() - statSync(file).mtimeMs < LEFT_BEHIND_MS; await sleep(5000)) {
    if (!told) say("waiting: the verifier is measuring");
    told = true;
  }
}
