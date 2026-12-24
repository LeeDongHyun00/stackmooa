// 설치 파일과 .sig가 든 폴더에서 서명을 확인하고 latest.json을 만든다.
// 쓰기: node scripts/release/manifest.ts <폴더> v0.1.0 <파일들이 놓일 주소> [확인할 공개 키 파일]
// 보통은 앱에 넣은 공개 키로 확인한다. 키를 바꾸는 다리 판만 설치된 앱이 믿는 옛 공개 키를 준다(docs/stage2/release.md 3장).
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { manifest, type UpdaterConfig } from "./lib.ts";
import { wrongSignature } from "./signature.ts";

const [folder, tag, base, keyFile] = process.argv.slice(2);
if (!folder || !tag || !base) throw new Error("폴더, 태그, 주소를 적어야 한다.");
const version = tag.replace(/^v/, "");
const trusted = keyFile ? readFileSync(keyFile, "utf8") : keyInApp();
if (keyFile && trusted.trim() === keyInApp().trim()) throw new Error("준 공개 키가 앱에 넣은 것과 같다. 다리 판은 앱에 새 키를 넣고 옛 키로 서명한다.");

function keyInApp(): string {
  const config = JSON.parse(readFileSync(new URL("../../src-tauri/tauri.conf.json", import.meta.url), "utf8")) as { plugins: { updater: UpdaterConfig } };
  return config.plugins.updater.pubkey ?? "";
}

const signatures = new Map(
  readdirSync(folder)
    .filter((name) => name.endsWith(".sig"))
    .map((name) => [name.slice(0, -".sig".length), readFileSync(join(folder, name), "utf8")]),
);
for (const [name, signature] of signatures) {
  const wrong = wrongSignature(readFileSync(join(folder, name)), signature, trusted, version);
  if (wrong) throw new Error(`${name}: ${wrong}`);
}
writeFileSync(join(folder, "latest.json"), `${JSON.stringify(manifest(version, base, new Date(), signatures), null, 2)}\n`);
