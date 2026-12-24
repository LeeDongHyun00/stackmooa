// 배포를 시작해도 되는지 본다. GitHub Actions에서는 업데이트 주소가 그 저장소의 것인지도 본다. 쓰기: node scripts/release/check.ts v0.1.0
import { readFileSync } from "node:fs";
import { problems, type UpdaterConfig } from "./lib.ts";

const read = (path: string): string => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
const tauri = JSON.parse(read("src-tauri/tauri.conf.json")) as { version: string; plugins: { updater: UpdaterConfig } };
const npm = JSON.parse(read("package.json")) as { version: string };
const cargo = /^version = "(.+)"$/m.exec(read("src-tauri/Cargo.toml"))?.[1] ?? "";

const found = problems({ tag: process.argv[2] ?? "", tauri: tauri.version, npm: npm.version, cargo }, tauri.plugins.updater, process.env["GITHUB_REPOSITORY"]);
for (const one of found) process.stderr.write(`${one}\n`);
if (found.length) process.exitCode = 1;
