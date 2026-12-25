// Every step CI takes on Windows for a pull request, by name, with what it waits for.
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync, copyFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { gzipSync } from "node:zlib";
import { git, needsMutants } from "./checkout.mjs";
import { run } from "./run.mjs";
import { fromCargo, fromJunit, fromVitest } from "./tests.mjs";

const JOBS = "4";
const node = process.execPath;
const TOOL = { npm: "node_modules/npm/bin/npm-cli.js", tsc: "node_modules/typescript/bin/tsc", oxlint: "node_modules/oxlint/bin/oxlint", vitest: "node_modules/vitest/vitest.mjs", vite: "node_modules/vite/bin/vite.js", tauri: "node_modules/@tauri-apps/cli/tauri.js" };

/** What ci.yml runs on Windows. A line there that is not here would be a check nobody runs on this PC. */
const KNOWN = ["npm ci", "npm run typecheck", "npm run lint", "npm run coverage", "npm run build", "rustup toolchain install", "cargo fmt --check", "cargo clippy --all-targets --locked -- -D warnings", "cargo test --locked", "npm run tauri -- build --bundles nsis",
  "node validate.ts && node --test selftest.ts", "node --test scenes.test.ts scenes-review.test.ts", 'node --test "timing-*.test.ts"', 'node --test "random-*.test.ts"', "${{ matrix.part.run }}",
  "git config --global core.autocrlf false", "node build-logo.ts", "node build-design.ts", "node scripts/build-icons.ts", "node --test scripts/release/release.test.ts", "npm audit --audit-level=moderate",
  "git status --short -- docs scripts src-tauri src", 'test -z "$(git status --porcelain -- docs scripts src-tauri src)"'];
const ONLY_MAC = ["rustup target add x86_64-apple-darwin", "npm run tauri -- build --target universal-apple-darwin --bundles app,dmg", "codesign --verify --deep --strict --verbose=2 src-tauri/target/universal-apple-darwin/release/bundle/macos/StackMooa.app"];

/** What CI does without a command of its own. cargo-deny runs only there: the verifier reads that job on GitHub. */
const KNOWN_ACTIONS = ["actions/checkout", "actions/setup-node", "Swatinem/rust-cache", "EmbarkStudios/cargo-deny-action"];

export function unknownCommands(ci) {
  const found = [...ci.matchAll(/^[^#\n]*\buses: *["']?([^@\s"']+)/gm)].map(([, action]) => action).filter((action) => !KNOWN_ACTIONS.includes(action));
  const rows = ci.split(/\r?\n/);
  rows.forEach((row, index) => {
    const [, command] = /(?:^\s*(?:- )?|, )run: (.+?)(?: })?$/.exec(row) ?? [];
    if (command === undefined || command.startsWith("{")) return;
    if (!["|", ">", "|-", ">-"].includes(command)) return void found.push(command);
    const deep = row.search(/\S/) + (row.trimStart().startsWith("- ") ? 2 : 0);
    for (let next = index + 1; next < rows.length && (rows[next].trim() === "" || rows[next].search(/\S/) > deep); next++) if (rows[next].trim()) found.push(rows[next].trim());
  });
  return found.filter((one) => !KNOWN.includes(one) && !ONLY_MAC.includes(one));
}

const hash = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");
const filesIn = (folder) => readdirSync(folder, { recursive: true, withFileTypes: true }).filter((one) => one.isFile()).map((one) => join(one.parentPath, one.name));
const size = (files, zip) => files.reduce((sum, file) => sum + (zip ? gzipSync(readFileSync(file)).length : statSync(file).size), 0);

export function steps(at) {
  const { root, logs, place, kept } = at;
  const rust = join(root, "src-tauri");
  const design = join(root, "scripts/stage1");
  // One build folder for all checkouts: libraries are compiled once, and a checkout leaves nothing behind.
  // Cargo takes the app of two checkouts for the same package and would run the program of the other one (tried).
  // So every step first throws away what was built of the app itself. The lock keeps others out until the step ends.
  const target = join(kept, "target");
  const cargo = { CARGO_TARGET_DIR: target, CARGO_BUILD_JOBS: JOBS, CARGO_TERM_COLOR: "never" };
  const start = (name, command, args, options = {}) => run(command, args, { cwd: root, ...options, log: join(logs, `${name}.log`) });
  const cargoStep = (work) => async () => {
    for (const extra of [[], ["--release"]]) {
      const { code, output } = await start("clean", "cargo", ["clean", "--package", "stackmooa", ...extra], { cwd: rust, env: cargo });
      if (code !== 0) return { ok: false, why: lastLines(output) };
    }
    return work();
  };
  const plain = (name, command, args, options) => async () => {
    const { code, output } = await start(name, command, args, options);
    return { ok: code === 0, why: code === 0 ? undefined : lastLines(output) };
  };
  const nodeTests = (name, files, priority) => async () => {
    const report = join(logs, `${name}.xml`);
    rmSync(report, { force: true });
    const { code, output } = await start(name, node, ["--test", "--test-reporter=junit", `--test-reporter-destination=${report}`, "--test-reporter=spec", "--test-reporter-destination=stdout", ...files], { cwd: design, priority });
    return withTests(code, output, () => fromJunit(report, root));
  };

  return {
    install: { run: async () => {
      const mark = join(root, "node_modules/.check-lock");
      // The last of the three changes when anybody installs something else by hand.
      const state = () => ["package.json", "package-lock.json", "node_modules/.package-lock.json"].map((file) => hash(join(root, file))).join(" ");
      if (existsSync(mark) && existsSync(join(root, "node_modules/.package-lock.json")) && readFileSync(mark, "utf8") === state()) return { ok: true, note: "already installed from this lock file" };
      const { code, output } = await start("install", node, [join(dirname(node), TOOL.npm), "ci"]);
      if (code === 0) writeFileSync(mark, state());
      return { ok: code === 0, why: code === 0 ? undefined : lastLines(output) };
    } },
    "ci commands": { run: async () => {
      const unknown = unknownCommands(readFileSync(join(root, ".github/workflows/ci.yml"), "utf8"));
      return { ok: unknown.length === 0, why: unknown.length ? `ci.yml runs what this command does not know: ${unknown.join(" | ")}` : undefined, note: at.changed.includes(".github/workflows/ci.yml") ? "ci.yml changed: only its commands and actions are compared, the rest has to be read" : undefined };
    } },
    typecheck: { after: ["install"], run: plain("typecheck", node, [TOOL.tsc]) },
    lint: { after: ["install"], run: plain("lint", node, [TOOL.oxlint, "--deny-warnings"]) },
    audit: { after: ["install"], run: plain("audit", node, [join(dirname(node), TOOL.npm), "audit", "--audit-level=moderate"]) },
    "window tests": { after: ["install"], run: async () => {
      const report = join(logs, "window-tests.json");
      const covered = join(place, "coverage");
      rmSync(report, { force: true });
      const { code, output } = await start("window-tests", node, [TOOL.vitest, "run", "--coverage", `--coverage.reportsDirectory=${covered}`, "--coverage.reporter=text", "--coverage.reporter=json-summary", "--reporter=default", "--reporter=json", `--outputFile.json=${report}`]);
      return { ...withTests(code, output, () => fromVitest(report, root)), coverage: readCoverage(join(covered, "coverage-summary.json")) };
    } },
    build: { after: ["install", "typecheck"], run: async () => {
      const { code, output } = await start("build", node, [TOOL.vite, "build"]);
      if (code !== 0) return { ok: false, why: lastLines(output) };
      const files = filesIn(join(root, "dist"));
      const code_ = files.filter((file) => /\.(js|css)$/.test(file));
      return { ok: true, sizes: { "window: scripts and styles, packed (KB)": kb(size(code_, true)), "window: everything (KB)": kb(size(files, false)) } };
    } },
    fmt: { run: plain("fmt", "cargo", ["fmt", "--check"], { cwd: rust }) },
    clippy: { after: ["build"], lock: "cargo", run: cargoStep(plain("clippy", "cargo", ["clippy", "--all-targets", "--locked", "--", "-D", "warnings"], { cwd: rust, env: cargo, priority: "below" })) },
    "engine tests": { after: ["build"], lock: "cargo", run: cargoStep(async () => {
      // Built first with less priority: the tests themselves watch real clocks and must not starve.
      const built = await start("engine-tests-build", "cargo", ["test", "--locked", "--no-run"], { cwd: rust, env: cargo, priority: "below" });
      if (built.code !== 0) return { ok: false, why: lastLines(built.output) };
      const { code, output } = await start("engine-tests", "cargo", ["test", "--locked", "--no-fail-fast"], { cwd: rust, env: cargo });
      return withTests(code, output, () => fromCargo(output));
    }) },
    installer: { after: ["build"], lock: "cargo", run: cargoStep(async () => {
      // The real settings with another name and identifier: started under its own name it would disturb the app the owner uses.
      const config = join(place, "config.json");
      writeFileSync(config, JSON.stringify({ productName: at.product, identifier: at.identifier, build: { beforeBuildCommand: "" } }));
      const { code, output } = await start("installer", node, [TOOL.tauri, "build", "--bundles", "nsis", "--config", config, "--", "--locked"], { env: cargo, priority: "below" });
      if (code !== 0) return { ok: false, why: lastLines(output) };
      const setup = join(target, "release/bundle/nsis");
      const [made] = readdirSync(setup).filter((name) => name.startsWith(at.product));
      copyFileSync(join(target, "release/stackmooa.exe"), join(place, "app.exe"));
      writeFileSync(join(place, "app.json"), JSON.stringify({ tree: at.tree }));
      const sizes = { "program (KB)": kb(statSync(join(place, "app.exe")).size), "installer (KB)": kb(statSync(join(setup, made)).size) };
      rmSync(join(setup, made));
      return { ok: true, sizes };
    }) },
    validate: { run: plain("validate", node, ["validate.ts"], { cwd: design }) },
    selftest: { run: nodeTests("selftest", ["selftest.ts"]) },
    scenes: { run: nodeTests("scenes", ["scenes.test.ts", "scenes-review.test.ts"], "low") },
    timing: { run: nodeTests("timing", ["timing-*.test.ts"], "low") },
    random: { run: nodeTests("random", ["random-*.test.ts"], "low") },
    "release scripts": { run: nodeTests("release", [join(root, "scripts/release/release.test.ts")]) },
    "generated files": { after: ["install"], run: () => generated(at, start) },
    mutants: { run: needsMutants(at) ? plain("mutants", node, ["mutants.ts"], { cwd: design, priority: "low" }) : async () => ({ ok: true, note: "not needed: no file of mutants.yml changed" }) },
  };
}

const kb = (bytes) => Math.round(bytes / 1024);
export const lastLines = (text) => text.replace(/\u001b\[[\d;]*m/g, "").trim().split(/\r?\n/).slice(-15).join("\n");

function withTests(code, output, read) {
  let tests;
  try {
    tests = read();
  } catch (error) {
    return { ok: false, why: `${error.message}\n${lastLines(output)}` };
  }
  const failed = Object.keys(tests).filter((name) => tests[name] === "failed");
  if (Object.keys(tests).length === 0) return { ok: false, why: "no test ran", tests };
  return { ok: code === 0 && failed.length === 0, why: code === 0 ? undefined : failed.length ? `failed: ${failed.join(" | ")}` : lastLines(output), tests };
}

function readCoverage(file) {
  if (!existsSync(file)) return undefined;
  const { total } = JSON.parse(readFileSync(file, "utf8"));
  return Object.fromEntries(["statements", "branches", "functions", "lines"].map((one) => [one, total[one].pct]));
}

/** Makes the logo, the design pages and the icons again in a copy, and looks whether they are the ones in the repository. */
async function generated({ root }, start) {
  const copy = mkdtempSync(join(tmpdir(), "stackmooa-check-made-"));
  try {
    const parts = ["docs", "scripts", "src-tauri", "src"];
    const files = git(root, "-c", "core.quotepath=off", "ls-files", "--cached", "--others", "--exclude-standard", "--", ...parts, "package.json").split("\n").filter((file) => existsSync(join(root, file)));
    for (const file of files) {
      mkdirSync(dirname(join(copy, file)), { recursive: true });
      cpSync(join(root, file), join(copy, file));
    }
    symlinkSync(join(root, "node_modules"), join(copy, "node_modules"), "junction");
    for (const [name, script, cwd] of [["logo", "build-logo.ts", "scripts/stage1"], ["design", "build-design.ts", "scripts/stage1"], ["icons", "scripts/build-icons.ts", "."]]) {
      const { code, output } = await start(`made-${name}`, node, [script], { cwd: join(copy, cwd) });
      if (code !== 0) return { ok: false, why: lastLines(output) };
    }
    const now = parts.flatMap((part) => filesIn(join(copy, part))).map((file) => file.slice(copy.length + 1).replaceAll("\\", "/"));
    const other = now.filter((file) => !files.includes(file) || hash(join(copy, file)) !== hash(join(root, file)));
    return { ok: other.length === 0, why: other.length ? `made again they differ: ${other.join(", ")}` : undefined };
  } finally {
    // The junction goes first, so that nothing can reach the real node_modules through it.
    rmSync(join(copy, "node_modules"), { force: true, recursive: false });
    rmSync(copy, { recursive: true, force: true });
  }
}
