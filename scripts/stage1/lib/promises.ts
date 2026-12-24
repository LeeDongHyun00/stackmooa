// PRD의 P0 약속마다 지키는 규칙과 그것을 보는 장면이 있는가(7-2). 규칙이나 장면을 지우면 여기서 걸린다.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { PromiseEntry } from "../../../docs/stage1/contracts/registry.ts";
import type { Design } from "./load.ts";
import { RULE_SCENES } from "./rule-scenes.ts";

const HERE = join(dirname(fileURLToPath(import.meta.url)), "..");

/** 시험 파일에 적힌 시험의 이름. 규칙마다 도는 시험은 RULE_SCENES에서 온다. */
export function sceneNames(): string[] {
  const files = readdirSync(HERE).filter((name) => name.endsWith(".test.ts")).concat("selftest.ts");
  const written = files.flatMap((name) => [...readFileSync(join(HERE, name), "utf8").matchAll(/^\s*test\(["`](.+?)["`],/gm)].map((match) => match[1]!));
  return [...written.filter((name) => !name.startsWith("rule:")), ...Object.keys(RULE_SCENES).map((id) => `rule:${id}`)];
}

function checkEntry(entry: PromiseEntry, rules: string[], scenes: string[]): string[] {
  const at = `promises ${entry.item} "${entry.text}"`;
  if (entry.empty) return entry.rules.length || entry.scenes.length ? [`${at}: 비어 있다고 적고 규칙이나 장면을 적었다`] : [];
  const isThere = (scene: string) => scenes.some((name) => name === scene || name.startsWith(`${scene} `));
  return [
    ...(entry.scenes.length ? [] : [`${at}: 장면이 없다`]),
    ...entry.scenes.filter((scene) => !isThere(scene)).map((scene) => `${at}: 없는 장면 ${scene}`),
    ...entry.rules.filter((id) => !rules.includes(id)).map((id) => `${at}: 없는 규칙 ${id}`),
    ...entry.rules.filter((id) => !entry.scenes.includes(`rule:${id}`)).map((id) => `${at}: 규칙 ${id}의 장면을 잇지 않았다`),
  ];
}

/** p0는 PRD에서 P0로 적힌 모든 항목의 번호다. */
export function checkPromises({ promises: { promises, outside }, rules }: Design, p0: string[], scenes: string[] = sceneNames()): string[] {
  const ids = rules.map((rule) => rule.id);
  const listed = [...promises.map((one) => one.item), ...outside.flatMap((one) => one.items)];
  const kept = new Set(promises.flatMap((one) => one.rules));
  return [
    ...promises.flatMap((entry) => checkEntry(entry, ids, scenes)),
    ...ids.filter((id) => !kept.has(id)).map((id) => `promises: 규칙 ${id}이(가) 어느 약속에도 없다`),
    ...ids.filter((id) => !scenes.includes(`rule:${id}`)).map((id) => `promises: 규칙 ${id}이(가) 열리는 장면이 없다`),
    ...p0.filter((id) => !listed.includes(id)).map((id) => `promises: PRD의 P0인 ${id}이(가) 없다`),
    ...[...new Set(listed)].filter((id) => !p0.includes(id)).map((id) => `promises: ${id}은(는) PRD에서 P0가 아니다`),
  ];
}
