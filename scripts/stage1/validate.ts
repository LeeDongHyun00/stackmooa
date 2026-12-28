// 1단계 설계 자료의 형식 검사. 틀린 것이 하나라도 있으면 종료 코드 1로 끝난다.
//   node validate.ts           검사만 한다
//   node validate.ts --write   09-traceability.md의 표를 다시 쓴 뒤 검사한다

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { CHECK_IDS, ITEM_IDS } from "../../docs/stage1/contracts/common.ts";
import type { DemoScenario } from "../../docs/stage1/contracts/demo.ts";
import { checkCollectors, checkCommands, checkMessage, checkRegistry, checkRules, checkTexts } from "./lib/cross.ts";
import { demoMessages } from "./lib/demo-messages.ts";
import { formatMessage } from "./lib/format.ts";
import { check, type Schemas } from "./lib/json-schema.ts";
import { jsonFiles, loadDemos, loadDesign, readJson, STAGE1, type Design } from "./lib/load.ts";
import { checkPromises } from "./lib/promises.ts";
import { checkRoads } from "./lib/road-check.ts";
import { compareWithEngine } from "./lib/replay.ts";
import { falselyFine, miscountedUnread, oldCardValues, oldFlows, quietGroups, silentCards, unsaidSlow } from "./lib/state-check.ts";
import { checkTrace, traceRows, traceTable } from "./lib/trace.ts";

/** README의 "보지 않는 것"은 앱이 보여 줄 목록과 글이 같아야 한다(10-2, C-10). */
function readmeErrors({ registry, texts: { ko } }: Design): string[] {
  const readme = readFileSync(join(STAGE1, "../../README.md"), "utf8");
  return ["connect.one_service", ...registry.blindSpots.map((one) => `blind.${one.id}`)]
    .filter((key) => typeof ko[key] !== "string" || !readme.includes(ko[key])).map((key) => `README.md: ${key}의 문구가 없거나 다르다`);
}

const RECORDING_LIMIT_MS = 10_000;

function schemaErrors(): string[] {
  const schemas: Schemas = Object.fromEntries(jsonFiles("contracts/schema").map((path) => [path.split("/").at(-1)!, readJson(path)]));
  const files: [string, string, string][] = [
    ...jsonFiles("rules").map((path): [string, string, string] => [path, "rules.schema.json", "RuleFile"]),
    ...jsonFiles("collectors").map((path): [string, string, string] => [path, "collectors.schema.json", "CollectorFile"]),
    ...jsonFiles("demo").map((path): [string, string, string] => [path, "demo.schema.json", "DemoScenario"]),
    ["registry/vocabulary.json", "registry.schema.json", "Vocabulary"],
    ["registry/budgets.json", "registry.schema.json", "Budgets"],
    ["registry/items.json", "registry.schema.json", "ItemRegistry"],
    ["registry/promises.json", "registry.schema.json", "PromiseRegistry"],
    ["registry/roads.json", "registry.schema.json", "RoadRegistry"],
    ...jsonFiles("fixtures/map").map((path): [string, string, string] => [path, "demo.schema.json", "DemoScenario"]),
  ];
  return files.flatMap(([path, schema, name]) => check(schema, name, readJson(path), schemas).map((error) => `${path} ${error}`));
}

function p0Items(): string[] {
  const prd = readFileSync(join(STAGE1, "../PRD.md"), "utf8");
  return [...prd.matchAll(/^\| ([A-Z]+-\d+[a-c]?) \|.*\| P0 \|\s*$/gm)].map((match) => match[1]!);
}

/** PRD의 P0 표와 이 설계의 목록이 같은지 본다. */
function prdErrors(): string[] {
  const ids = p0Items().filter((id) => /^(IN|AP|DB|SB|HO|SE|OP|PC)-/.test(id));
  const wanted = [...ITEM_IDS, ...CHECK_IDS] as string[];
  return [...ids.filter((id) => !wanted.includes(id)).map((id) => `PRD의 P0인 ${id}이(가) 설계에 없다`), ...wanted.filter((id) => !ids.includes(id)).map((id) => `${id}은(는) PRD에서 P0가 아니다`)];
}

function demoErrors(demo: DemoScenario, design: Design, folder = "demo"): string[] {
  const at = `${folder}/${demo.id}.json`;
  const errors: string[] = [];
  const times = demo.steps.map((step) => step.atMs);
  if (times[0] !== 0 || times.some((time, i) => i > 0 && time <= times[i - 1]!) || times.at(-1)! >= demo.durationMs) errors.push(`${at}: 단계의 시각이 순서대로가 아니다`);
  if (demo.steps[0]!.asOf !== demo.startAt) errors.push(`${at}: 첫 단계의 asOf가 startAt과 다르다`);
  if (demo.recording && demo.durationMs > RECORDING_LIMIT_MS) errors.push(`${at}: 녹화용은 10초를 넘을 수 없다(DM-3)`);
  if (demo.checkId && !demo.steps.some((step) => step.expected.findings.some((finding) => finding.source === demo.checkId))) errors.push(`${at}: ${demo.checkId}의 문제가 나오지 않는다`);
  const names = new Set([...design.vocabulary.metrics, ...design.vocabulary.facts, ...design.vocabulary.objectSets].map((entry) => entry.name));
  const used = demo.steps.flatMap((step) => step.ingest.flatMap((item) => (item.type === "metric" ? [item.metric] : item.type === "fact" ? [item.fact] : item.type === "objects" ? [item.set] : [])));
  errors.push(...[...new Set(used)].filter((name) => !names.has(name)).map((name) => `${at}: 등록되지 않은 이름 ${name}`));
  errors.push(...demo.steps.flatMap((step, i) => [step.expected, ...step.expected.touched].flatMap(({ states }) => falselyFine(states)).map((error) => `${at} 단계 ${i + 1}: ${error}`)));
  errors.push(...demo.steps.flatMap(({ expected: { headline, flows, states, details, findings, groups, nodes } }, i) =>
    [...miscountedUnread(headline, states, { nodes }), ...oldFlows(flows, states), ...details.flatMap((one) => oldCardValues(one, design.registry)), ...silentCards(states, details), ...unsaidSlow(flows, findings), ...quietGroups(states, findings, { groups, nodes })].map((error) => `${at} 단계 ${i + 1}: ${error}`)));
  const messages = demoMessages(demo);
  errors.push(...messages.flatMap((message) => checkMessage(message, design, at)));
  if (!errors.length) for (const locale of ["ko", "en"] as const) messages.forEach((message) => formatMessage(message, { locale, texts: design.texts[locale], nodeName: (id) => id }));
  return errors.concat(compareWithEngine(demo, design));
}

function sqlErrors(): string[] {
  const database = new DatabaseSync(":memory:");
  try {
    database.exec(readFileSync(join(STAGE1, "contracts/schema.sql"), "utf8"));
    return [];
  } catch (error: unknown) {
    return [`schema.sql: ${error instanceof Error ? error.message : "실행할 수 없음"}`];
  } finally {
    database.close();
  }
}

function traceFile(design: Design, write: boolean): string[] {
  const path = join(STAGE1, "09-traceability.md");
  if (!existsSync(path)) return ["09-traceability.md가 없다"];
  const { items, checks } = traceRows(design);
  const before = readFileSync(path, "utf8").replaceAll("\r\n", "\n");
  const put = (text: string, name: string, table: string) =>
    text.replace(new RegExp(`(<!-- ${name}:start -->\\n)[\\s\\S]*?(\\n<!-- ${name}:end -->)`), (_, head: string, tail: string) => head + table + tail);
  const after = put(put(before, "items", traceTable(items)), "checks", traceTable(checks));
  if (write) writeFileSync(path, after);
  return write || before === after ? [] : ["09-traceability.md의 표가 지금 자료와 다르다. node validate.ts --write로 다시 쓴다"];
}

const design = loadDesign();
const demos = loadDemos();
const groups: [string, () => string[]][] = [
  ["JSON 형식(스키마)", schemaErrors],
  ["PRD의 P0 목록", prdErrors],
  ["번역 키", () => checkTexts(design)],
  ["수집 정의와 요청 한도", () => checkCollectors(design)],
  ["규칙", () => checkRules(design)],
  ["항목 등록", () => checkRegistry(design)],
  ["곳과 길", () => checkRoads(design)],
  ["추적(수집→저장→규칙→화면)", () => [...checkTrace(design), ...traceFile(design, process.argv.includes("--write"))]],
  ["P0 약속과 장면", () => checkPromises(design, p0Items())],
  ["README의 보지 않는 것", () => readmeErrors(design)],
  ["명령의 서비스 칸", () => checkCommands(readFileSync(join(STAGE1, "contracts/ipc.ts"), "utf8"))],
  ["SQLite 테이블", sqlErrors],
  ["데모 시나리오", () => demos.flatMap((demo) => demoErrors(demo, design))],
  ["흐름도 확인용 자료", () => jsonFiles("fixtures/map").flatMap((path) => demoErrors(readJson<DemoScenario>(path), design, "fixtures/map"))],
];

let failed = 0;
for (const [name, run] of groups) {
  const errors = run();
  failed += errors.length;
  console.log(`${errors.length ? "✗" : "✓"} ${name}${errors.length ? ` — ${errors.length}건` : ""}`);
  for (const error of errors.slice(0, 40)) console.log(`    ${error}`);
}
console.log(`\n감시 항목 ${design.registry.items.length}, 점검 ${design.registry.checks.length}, 수집 정의 ${design.collectors.length}, 규칙 ${design.rules.length}, 문구 ${Object.keys(design.texts.ko).length}×2, 데모 ${demos.length}, 약속 ${design.promises.promises.length}(비어 있음 ${design.promises.promises.filter((one) => one.empty).length})`);
console.log(failed ? `오류 ${failed}건` : "모두 통과");
process.exitCode = failed ? 1 : 0;
