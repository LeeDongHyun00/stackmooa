// 업데이트 시험에 쓰는 로컬 서버. 이 PC에서만 열린다.
// 쓰기: node scripts/update-test/serve.ts <build.ts가 만든 폴더>
// 폴더의 offer.txt에 적힌 판(예: 0.0.2-wrong, 0.0.2, 0.0.3, 0.0.4-stuck)을 내준다. 요청은 requests.log에 남긴다.
import { appendFileSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { HOST, platform, PORT } from "./platform.ts";

const { ending, target } = platform();
const OFFERS = ["0.0.2-wrong", "0.0.2", "0.0.3", "0.0.4-stuck"];
const folder = resolve(process.argv[2] ?? "");

function manifest(offer: string): string {
  const signature = readFileSync(join(folder, `${offer}${ending}.sig`), "utf8");
  const url = `http://${HOST}:${PORT}/${offer}${ending}`;
  return JSON.stringify({ version: offer.replace(/-.*/, ""), platforms: { [target]: { signature, url } } });
}

createServer((request, response) => {
  const offer = readFileSync(join(folder, "offer.txt"), "utf8").trim();
  const wanted = OFFERS.find((one) => request.url === `/${one}${ending}`);
  appendFileSync(join(folder, "requests.log"), `${new Date().toISOString()} ${request.url ?? ""} (${offer})\n`);
  if (request.url === "/latest.json" && OFFERS.includes(offer)) {
    response.setHeader("content-type", "application/json").end(manifest(offer));
  } else if (wanted) {
    response.end(readFileSync(join(folder, `${wanted}${ending}`)));
  } else {
    response.writeHead(204).end();
  }
}).listen(PORT, HOST);
