// docs/stage1/demo/*.json을 만든다. 장면은 아래 표로 정하고, 화면에 보일 답(expected)은 규칙 엔진이 낸다.
// 표에 적은 wanted(기대한 규칙과 분위기)와 엔진의 답이 다르면 파일을 쓰지 않고 멈춘다.
//   node make-demo.ts

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import type { CheckId } from "../../docs/stage1/contracts/common.ts";
import type { DemoScenario, DemoStep } from "../../docs/stage1/contracts/demo.ts";
import type { IngestItem, InventoryObject } from "../../docs/stage1/contracts/ingest.ts";
import type { Headline } from "../../docs/stage1/contracts/screen.ts";
import { advisor, at, baseline, daily, DemoData, deployed, iso, minutes, SUPABASE, type Mood } from "./lib/demo-data.ts";
import { loadDesign, STAGE1 } from "./lib/load.ts";
import { replay, type Expected } from "./lib/replay.ts";

interface Scene {
  /** 재생 시각(ms) */
  atMs: number;
  /** 앞 장면에서 가상 시간이 몇 분 흘렀는가 */
  after: number;
  mood?: Mood;
  /** 이 장면에서 새로 들어오는 자료. from은 앞 장면의 시각, now는 이 장면의 시각이다. */
  extra?: (from: number, now: number) => IngestItem[];
  wanted: { tone: Headline["tone"]; rules: string[] };
}

interface Plan {
  id: string;
  checkId: CheckId | null;
  seed: number;
  durationMs: number;
  startAt: string;
  free?: boolean;
  scale?: number;
  recording?: { width: number; height: number };
  scenes: Scene[];
}

const AFTERNOON = "2026-12-15T06:00:00Z"; // 한국 시각 오후 3시
const EVENING = "2026-12-16T10:00:00Z";

function finding(lint: string, level: InventoryObject["level"], schema: string, name: string, args: string | null = null): InventoryObject {
  const label = `${schema}.${name}${args === null ? "" : `(${args})`}`;
  return { key: `${lint}:${label}`, groupKey: lint, level, label, attrs: { schema, name, ...(args === null ? {} : { arguments: args }) } };
}

const DEFINER = "authenticated_security_definer_function_executable";
const ADVISORIES: InventoryObject[] = [
  finding("rls_disabled_in_public", "ERROR", "public", "coupons"),
  finding("rls_disabled_in_public", "ERROR", "public", "order_memos"),
  ...["approve_refund", "close_month", "export_orders", "merge_accounts", "recount_stock", "set_role"].map((name) => finding(DEFINER, "WARN", "public", name, "")),
];

const REGRESSION: Mood = { functionErrorRatio: 0.24 };
const DUPLICATE: Mood = { timeoutsPerMin: 0.9, duplicatesPerMin: 0.8, repeatsPerMin: 0.6 };

const PLANS: Plan[] = [
  {
    id: "normal", checkId: null, seed: 11, durationMs: 24000, startAt: AFTERNOON,
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "calm", rules: [] } },
      { atMs: 8000, after: 4, extra: (from) => [deployed("demo-101", from + minutes(1))], wanted: { tone: "change", rules: [] } },
      { atMs: 16000, after: 20, wanted: { tone: "calm", rules: [] } },
    ],
  },
  {
    id: "deploy-regression", checkId: "PC-7", seed: 23, durationMs: 36000, startAt: AFTERNOON,
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "calm", rules: [] } },
      { atMs: 6000, after: 2, extra: (from) => [deployed("demo-102", from + minutes(1))], wanted: { tone: "change", rules: [] } },
      { atMs: 11000, after: 1, mood: REGRESSION, wanted: { tone: "change", rules: [] } },
      { atMs: 17000, after: 10, mood: REGRESSION, wanted: { tone: "critical", rules: ["pc-7.deploy-regression"] } },
      { atMs: 28000, after: 32, extra: (from) => [deployed("demo-101", from + minutes(1))], wanted: { tone: "calm", rules: [] } },
    ],
  },
  {
    id: "duplicate-requests", checkId: "PC-5", seed: 37, durationMs: 34000, startAt: EVENING,
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "calm", rules: [] } },
      { atMs: 7000, after: 4, mood: { timeoutsPerMin: 0.9 }, wanted: { tone: "change", rules: [] } },
      { atMs: 14000, after: 5, mood: DUPLICATE, wanted: { tone: "warning", rules: ["ap-4.timeouts"] } },
      { atMs: 22000, after: 6, mood: DUPLICATE, wanted: { tone: "warning", rules: ["pc-5.duplicate-requests", "ap-4.timeouts"] } },
    ],
  },
  {
    id: "open-table", checkId: "PC-10", seed: 41, durationMs: 28000, startAt: AFTERNOON,
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "calm", rules: [] } },
      { atMs: 7000, after: 2, extra: (_, now) => [advisor(ADVISORIES, now)], wanted: { tone: "critical", rules: ["pc-10.open-data", "sb-3.review"] } },
      { atMs: 17000, after: 3, wanted: { tone: "critical", rules: ["pc-10.open-data", "sb-3.review"] } },
    ],
  },
  {
    id: "pause-risk", checkId: "PC-15", seed: 53, durationMs: 20000, startAt: AFTERNOON, free: true, scale: 0.002,
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "unknown", rules: ["pc-14.no-backup"] } },
      {
        atMs: 8000, after: 3,
        extra: (_, now) => [daily("usage.daily_requests", SUPABASE, [9, 4, 0, 0, 6, 0, 3], now)],
        wanted: { tone: "unknown", rules: ["pc-15.pause-risk", "pc-14.no-backup"] },
      },
    ],
  },
  {
    id: "traffic-surge", checkId: null, seed: 67, durationMs: 32000, startAt: EVENING,
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "calm", rules: [] } },
      { atMs: 7000, after: 20, mood: { volume: 3.2, connectionRatio: 0.31 }, wanted: { tone: "change", rules: ["sb-4.traffic-up"] } },
      { atMs: 15000, after: 30, mood: { volume: 7.5, connectionRatio: 0.48 }, wanted: { tone: "warning", rules: ["sb-4.traffic-up"] } },
      { atMs: 24000, after: 15, mood: { volume: 7.5, connectionRatio: 0.52 }, wanted: { tone: "warning", rules: ["sb-4.traffic-up"] } },
    ],
  },
  {
    id: "recording", checkId: "PC-7", seed: 23, durationMs: 10000, startAt: AFTERNOON, recording: { width: 1280, height: 800 },
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "calm", rules: [] } },
      { atMs: 3000, after: 1, mood: REGRESSION, extra: (from) => [deployed("demo-102", from)], wanted: { tone: "change", rules: [] } },
      { atMs: 5500, after: 10, mood: REGRESSION, wanted: { tone: "critical", rules: ["pc-7.deploy-regression"] } },
    ],
  },
];

const design = loadDesign();

function ingestFor(plan: Plan): Omit<DemoStep, "expected">[] {
  const data = new DemoData(plan.seed, plan.scale);
  let now = at(plan.startAt);
  return plan.scenes.map((scene, i) => {
    const from = now;
    now += minutes(scene.after);
    const items = i === 0 ? [...baseline(design.registry, now, plan.free ?? false), ...data.history(now)] : data.span(from, now, 60, scene.mood);
    return { atMs: scene.atMs, asOf: iso(now), caption: { key: `demo.${plan.id}.step${i + 1}` }, ingest: [...items, ...(scene.extra?.(from, now) ?? [])] };
  });
}

function mismatch(plan: Plan, answers: Expected[]): string[] {
  return plan.scenes.flatMap(({ wanted }, i) => {
    const { headline, findings } = answers[i]!;
    const rules = findings.filter((one) => one.status === "open").map((one) => one.ruleId);
    const same = headline.tone === wanted.tone && rules.join() === wanted.rules.join();
    return same ? [] : [`${plan.id} 장면 ${i + 1}: ${wanted.tone} [${wanted.rules}]을 기대했는데 ${headline.tone} [${rules}]`];
  });
}

/** 자료 한 건을 한 줄에 적는다. 사람이 비교하기 쉽고 파일도 작다. */
function print(scenario: DemoScenario): string {
  const { steps, ...head } = scenario;
  const line = (value: unknown) => JSON.stringify(value);
  const list = (items: unknown[]) => (items.length ? `[\n${items.map((item) => `        ${line(item)}`).join(",\n")}\n      ]` : "[]");
  // 칸의 이름을 여기에 적지 않는다. 적으면 계약에 칸을 더했을 때 파일에서 조용히 빠진다.
  const answer = (expected: Expected) => Object.entries(expected).map(([name, value]) => `      ${line(name)}: ${Array.isArray(value) ? list(value) : line(value)}`).join(",\n");
  const body = steps.map(({ ingest, expected, ...step }) => [
    "    {", ...Object.entries(step).map(([name, value]) => `      ${line(name)}: ${line(value)},`), `      "ingest": ${list(ingest)},`,
    `      "expected": {`, answer(expected), "      }", "    }",
  ].join("\n"));
  return `{\n${Object.entries(head).map(([name, value]) => `  ${line(name)}: ${line(value)},`).join("\n")}\n  "steps": [\n${body.join(",\n")}\n  ]\n}\n`;
}

const problems: string[] = [];
for (const plan of PLANS) {
  const steps = ingestFor(plan);
  const answers = replay(steps, design);
  const wrong = mismatch(plan, answers);
  problems.push(...wrong);
  if (wrong.length) continue;
  const { id, checkId, seed, durationMs, startAt, recording } = plan;
  const scenario: DemoScenario = {
    schemaVersion: 1, id, title: { key: `demo.${id}.title` }, summary: { key: `demo.${id}.summary` }, checkId, seed, durationMs, startAt,
    ...(recording ? { recording } : {}), steps: steps.map((step, i) => ({ ...step, expected: answers[i]! })),
  };
  writeFileSync(join(STAGE1, "demo", `${id}.json`), print(scenario));
}
console.log(problems.length ? problems.join("\n") : `데모 ${PLANS.length}개를 썼다`);
process.exitCode = problems.length ? 1 : 0;
