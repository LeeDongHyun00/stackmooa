// 자동 업데이트를 시험할 판 세 개를 만든다. 배포판의 설정은 건드리지 않고 --config로 덮어쓴다.
//   0.0.1 (키 1을 믿음) → 0.0.2 (키 1로 서명, 키 2를 믿음) → 0.0.3 (키 2로 서명)
// 쓰기: node scripts/update-test/build.ts <저장소 밖의 빈 폴더>
// 키는 그 폴더에만 만들고 값을 출력하지 않는다. 시험이 끝나면 폴더를 지운다.
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { HOST, IDENTIFIER, platform, PORT, PRODUCT } from "./platform.ts";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const CLI = join(ROOT, "node_modules/@tauri-apps/cli/tauri.js");
const BUILDS = [
  { version: "0.0.1", trusts: "key1", signedBy: "key1" },
  { version: "0.0.2", trusts: "key2", signedBy: "key1" },
  { version: "0.0.3", trusts: "key2", signedBy: "key2" },
] as const;

const os = platform();
const out = resolve(process.argv[2] ?? "");
const fromRoot = relative(ROOT, out);
if (!process.argv[2] || !(fromRoot.startsWith("..") || isAbsolute(fromRoot))) throw new Error("저장소 밖의 폴더를 적어야 한다.");
mkdirSync(out, { recursive: true });
/** 시험판을 저장소의 target에 두면 진짜 앱인 줄 알고 켤 수 있다. */
const target = join(out, "target");

function tauri(args: string[], env: Record<string, string> = {}, quiet = false): void {
  const result = spawnSync(process.execPath, [CLI, ...args], { cwd: ROOT, env: { ...process.env, ...env }, stdio: quiet ? "ignore" : "inherit" });
  if (result.status !== 0) throw new Error(`tauri ${args.slice(0, 2).join(" ")} 실패`);
}

const signing = (key: string): Record<string, string> => ({ TAURI_SIGNING_PRIVATE_KEY: readFileSync(join(out, key), "utf8"), TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "" });

for (const key of ["key1", "key2"]) tauri(["signer", "generate", "--ci", "--force", "--password", "", "--write-keys", join(out, key)], {}, true);

for (const { version, trusts, signedBy } of BUILDS) {
  const config = {
    productName: PRODUCT,
    identifier: IDENTIFIER,
    version,
    // 절대 경로("C:/…")는 Tauri가 주소로 읽는다. src-tauri에서 본 상대 경로로 적는다.
    build: { beforeBuildCommand: "", frontendDist: "../scripts/update-test/ui" },
    bundle: { createUpdaterArtifacts: true, targets: [os.bundle] },
    plugins: { updater: { pubkey: readFileSync(join(out, `${trusts}.pub`), "utf8"), endpoints: [`http://${HOST}:${PORT}/latest.json`], dangerousInsecureTransportProtocol: true } },
  };
  const file = join(out, `config-${version}.json`);
  writeFileSync(file, JSON.stringify(config));
  // 시험판이라 링크 최적화를 꺼 빨리 만든다.
  tauri(["build", "--config", file], { ...signing(signedBy), CARGO_TARGET_DIR: target, CARGO_PROFILE_RELEASE_LTO: "off", CARGO_PROFILE_RELEASE_CODEGEN_UNITS: "16" });
  const made = join(target, "release/bundle", os.folder, os.artifact(version));
  for (const ending of ["", ".sig"]) copyFileSync(made + ending, join(out, `${version}${os.ending}${ending}`));
}

// 틀린 키로 서명한 0.0.2. 설치되면 안 된다.
const wrong = join(out, `0.0.2-wrong${os.ending}`);
copyFileSync(join(out, `0.0.2${os.ending}`), wrong);
tauri(["signer", "sign", "--app-version", "0.0.2", wrong], signing("key2"), true);

// 0.0.4라고 하지만 속은 0.0.1이다. 설치해도 옛 판 그대로일 때 되풀이하지 않는지 본다.
const stuck = join(out, `0.0.4-stuck${os.ending}`);
copyFileSync(join(out, `0.0.1${os.ending}`), stuck);
tauri(["signer", "sign", "--app-version", "0.0.4", stuck], signing("key1"), true);
