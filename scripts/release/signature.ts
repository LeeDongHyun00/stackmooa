// 앱이 할 확인을 올리기 전에 미리 한다: 앱에 넣은 공개 키로 만든 서명인지, 그 판의 것인지 (minisign 형식).
import { createHash, createPublicKey, verify } from "node:crypto";

/** Ed25519 공개 키 32바이트 앞에 붙는 DER 머리 */
const DER_HEAD = Buffer.from("302a300506032b6570032100", "hex");
const KEY_START = 10;

const lines = (base64: string): string[] => Buffer.from(base64.trim(), "base64").toString("utf8").split("\n");

/** 맞으면 null, 아니면 까닭 */
export function wrongSignature(file: Buffer, signature: string, pubkey: string, version: string): string | null {
  const key = Buffer.from(lines(pubkey)[1] ?? "", "base64");
  const [, first = "", comment = "", second = ""] = lines(signature);
  const signed = Buffer.from(first, "base64");
  if (key.length !== 42 || signed.length !== 74 || signed.subarray(0, 2).toString() !== "ED") return "공개 키나 서명의 형식이 다르다";
  if (!key.subarray(2, KEY_START).equals(signed.subarray(2, KEY_START))) return "앱에 넣은 공개 키와 짝이 아닌 키로 서명했다";
  const publicKey = createPublicKey({ key: Buffer.concat([DER_HEAD, key.subarray(KEY_START)]), format: "der", type: "spki" });
  const trusted = comment.replace(/^trusted comment: /, "");
  const hash = createHash("blake2b512").update(file).digest();
  if (!verify(null, hash, publicKey, signed.subarray(KEY_START))) return "파일이 서명과 다르다";
  if (!verify(null, Buffer.concat([signed.subarray(KEY_START), Buffer.from(trusted)]), publicKey, Buffer.from(second, "base64"))) return "서명에 붙은 글이 바뀌었다";
  return trusted.split("\t").includes(`version:${version}`) ? null : `서명한 판이 ${version}이 아니다`;
}
