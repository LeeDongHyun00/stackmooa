import assert from "node:assert/strict";
import { createHash, generateKeyPairSync, sign } from "node:crypto";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { manifest, problems } from "./lib.ts";
import { wrongSignature } from "./signature.ts";

const SAME = { tag: "v0.1.0", tauri: "0.1.0", npm: "0.1.0", cargo: "0.1.0" };
const READY = { pubkey: "공개 키", endpoints: ["https://example.com/latest.json"], requireSignedVersion: true };

test("키와 주소가 있고 판이 모두 같을 때만 배포한다", () => {
  assert.deepEqual(problems(SAME, READY), []);
  assert.equal(problems({ ...SAME, cargo: "0.0.9" }, READY).length, 1);
  assert.equal(problems(SAME, { ...READY, pubkey: "", endpoints: [] }).length, 2);
  assert.equal(problems(SAME, { ...READY, requireSignedVersion: false }).length, 1);
  assert.equal(problems(SAME, { ...READY, dangerousInsecureTransportProtocol: true, allowDowngrades: true }).length, 2);
  assert.equal(problems(SAME, { ...READY, endpoints: ["http://example.com/latest.json"] }).length, 1);
});

test("업데이트 주소는 배포하는 저장소의 것이어야 한다", () => {
  const at = (repository: string) => ({ ...READY, endpoints: [`https://github.com/${repository}/releases/latest/download/latest.json`] });
  assert.deepEqual(problems(SAME, at("Someone/StackMooa"), "someone/stackmooa"), []);
  for (const wrong of ["other/stackmooa", "<소유자>/<저장소>"]) assert.equal(problems(SAME, at(wrong), "someone/stackmooa").length, 1);
  assert.equal(problems(SAME, READY, "someone/stackmooa").length, 1);
  assert.equal(problems(SAME, { ...READY, endpoints: [...at("someone/stackmooa").endpoints, ...READY.endpoints] }, "someone/stackmooa").length, 1);
});

test("맥의 두 칩이 같은 파일을 받는다", () => {
  const made = manifest("0.1.0", "https://example.com/v0.1.0", new Date(0), new Map([["StackMooa_0.1.0_x64-setup.exe", "win\n"], ["StackMooa.app.tar.gz", "mac\n"]]));
  assert.deepEqual(made.platforms["windows-x86_64"], { signature: "win", url: "https://example.com/v0.1.0/StackMooa_0.1.0_x64-setup.exe" });
  assert.deepEqual(made.platforms["darwin-aarch64"], made.platforms["darwin-x86_64"]);
  assert.equal(made.pub_date, "1970-01-01T00:00:00.000Z");
});

test("한 운영체제의 서명이라도 없거나 비었거나 둘이면 만들지 않는다", () => {
  const make = (files: [string, string][]): unknown => manifest("0.1.0", "https://example.com", new Date(0), new Map(files));
  assert.throws(() => make([["a_x64-setup.exe", "win"]]), /darwin/);
  assert.throws(() => make([["a_x64-setup.exe", " "], ["a.app.tar.gz", "mac"]]), /windows/);
  assert.throws(() => make([["a_x64-setup.exe", "1"], ["b_x64-setup.exe", "2"], ["a.app.tar.gz", "mac"]]), /2개/);
});

/** 시험할 때만 쓰는 키로 minisign 모양의 공개 키와 서명을 만든다. */
function signer(id: string): { pubkey: string; sign: (file: Buffer, version: string) => string } {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const pack = (text: string): string => Buffer.from(text).toString("base64");
  const raw = publicKey.export({ format: "der", type: "spki" }).subarray(12);
  return {
    pubkey: pack(`untrusted comment: x\n${Buffer.concat([Buffer.from(`Ed${id}`), raw]).toString("base64")}\n`),
    sign: (file, version) => {
      const body = sign(null, createHash("blake2b512").update(file).digest(), privateKey);
      const comment = `timestamp:1\tfile:a.exe\tversion:${version}`;
      const outer = sign(null, Buffer.concat([body, Buffer.from(comment)]), privateKey);
      return pack(`untrusted comment: x\n${Buffer.concat([Buffer.from(`ED${id}`), body]).toString("base64")}\ntrusted comment: ${comment}\n${outer.toString("base64")}\n`);
    },
  };
}

test("앱이 거절할 서명은 올리기 전에 걸린다", () => {
  const file = Buffer.from("설치 파일");
  const [ours, other, sameId] = [signer("12345678"), signer("87654321"), signer("12345678")];
  const good = ours.sign(file, "0.1.0");
  assert.equal(wrongSignature(file, good, ours.pubkey, "0.1.0"), null);
  assert.match(wrongSignature(file, other.sign(file, "0.1.0"), ours.pubkey, "0.1.0") ?? "", /짝이 아닌/);
  assert.match(wrongSignature(file, sameId.sign(file, "0.1.0"), ours.pubkey, "0.1.0") ?? "", /파일이/);
  assert.match(wrongSignature(Buffer.from("바뀐 파일"), good, ours.pubkey, "0.1.0") ?? "", /파일이/);
  assert.match(wrongSignature(file, good, ours.pubkey, "0.2.0") ?? "", /0\.2\.0/);
  const changed = Buffer.from(Buffer.from(good, "base64").toString().replace("version:0.1.0", "version:0.2.0")).toString("base64");
  assert.match(wrongSignature(file, changed, ours.pubkey, "0.2.0") ?? "", /바뀌었다/);
  assert.match(wrongSignature(file, "", ours.pubkey, "0.1.0") ?? "", /형식/);
});

test("다리 판은 설치된 앱이 믿는 옛 공개 키로 확인한다", () => {
  const folder = mkdtempSync(join(tmpdir(), "stackmooa-release-"));
  try {
    const old = signer("12345678");
    const file = Buffer.from("설치 파일");
    for (const name of ["StackMooa_0.2.0_x64-setup.exe", "StackMooa.app.tar.gz"]) {
      writeFileSync(join(folder, name), file);
      writeFileSync(join(folder, `${name}.sig`), old.sign(file, "0.2.0"));
    }
    writeFileSync(join(folder, "old.pub"), old.pubkey);
    const script = fileURLToPath(new URL("manifest.ts", import.meta.url));
    const make = (...key: string[]): number | null => spawnSync(process.execPath, [script, folder, "v0.2.0", "https://example.com/v0.2.0", ...key]).status;
    assert.notEqual(make(), 0, "앱에 넣은 새 키로는 거절한다");
    assert.equal(existsSync(join(folder, "latest.json")), false);
    assert.equal(make(join(folder, "old.pub")), 0);
    assert.equal(existsSync(join(folder, "latest.json")), true);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
