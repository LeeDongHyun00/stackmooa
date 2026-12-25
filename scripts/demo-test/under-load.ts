// Runs one Rust test again and again while a second program keeps every processor core busy.
// Usage: node scripts/demo-test/under-load.ts [test] [times]
// Everything runs below normal priority, so the PC stays usable, but the test gets no more than its busy neighbours.
import { spawn, spawnSync } from "node:child_process";
import { availableParallelism, constants, setPriority } from "node:os";
import { fileURLToPath } from "node:url";

const [test = "app::tests::what_the_window_presses_reaches_the_scene_that_plays", times = "200"] = process.argv.slice(2);
const cwd = fileURLToPath(new URL("../../src-tauri/", import.meta.url));
setPriority(constants.priority.PRIORITY_BELOW_NORMAL);

const built = spawnSync("cargo", ["test", "-j", "4", "--lib", "--no-run", "--message-format=json"], { cwd, encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "inherit"] });
const programs = built.stdout.split("\n").filter((line) => line.startsWith("{")).map((line) => JSON.parse(line) as { executable?: string | null; profile?: { test: boolean } });
const program = programs.findLast((one) => one.profile?.test && one.executable)?.executable;
if (built.status !== 0 || !program) throw new Error("The tests were not built.");

const busy = Array.from({ length: availableParallelism() }, () => spawn(process.execPath, ["-e", "for (;;);"], { stdio: "ignore" }));
for (const one of busy) if (one.pid) setPriority(one.pid, constants.priority.PRIORITY_BELOW_NORMAL);
let failed = 0;
let slowest = 0;
try {
  for (let run = 1; run <= Number(times); run += 1) {
    const from = performance.now();
    const { status, stdout } = spawnSync(program, ["--exact", test], { cwd, encoding: "utf8" });
    slowest = Math.max(slowest, performance.now() - from);
    if (status === 0 && stdout.includes("1 passed")) continue;
    failed += 1;
    console.log(`run ${run}:\n${stdout}`);
  }
} finally {
  for (const one of busy) one.kill();
}
console.log(`${test}: ${times} runs beside ${busy.length} busy programs, ${failed} failed, the slowest took ${Math.round(slowest)} ms`);
process.exitCode = failed ? 1 : 0;
