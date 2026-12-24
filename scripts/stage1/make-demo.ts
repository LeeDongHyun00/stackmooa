// docs/stage1/demo/*.json을 만든다. 장면은 아래 표로 정하고, 화면에 보일 답(expected)은 규칙 엔진이 낸다.
// 표에 적은 wanted(기대한 규칙과 분위기)와 엔진의 답이 다르면 파일을 쓰지 않고 멈춘다.
//   node make-demo.ts

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { ITEM_IDS, type CheckId, type ItemId } from "../../docs/stage1/contracts/common.ts";
import type { DemoScenario } from "../../docs/stage1/contracts/demo.ts";
import type { IngestItem, InventoryObject, MetricSeries } from "../../docs/stage1/contracts/ingest.ts";
import type { Headline } from "../../docs/stage1/contracts/screen.ts";
import { advisor, at, backupReads, baseline, byMinute, connections, coverage, daily, DemoData, deployed, fact, gaugeNow, growth, iso, keepsReading, minutes, NODE, SUPABASE, unread, type Level, type Mood } from "./lib/demo-data.ts";
import { loadDesign, STAGE1 } from "./lib/load.ts";
import { replay, type Expected, type GivenStep } from "./lib/replay.ts";
import { carriedDifferences } from "./lib/touched.ts";

interface Scene {
  /** 재생 시각(ms) */
  atMs: number;
  /** 앞 장면에서 가상 시간이 몇 분 흘렀는가 */
  after: number;
  mood?: Mood;
  /** 이 장면에서 새로 들어오는 자료. from은 앞 장면의 시각, now는 이 장면의 시각이다. */
  extra?: (from: number, now: number) => IngestItem[];
  /** 이 장면까지 읽지 못한 것. 다시 읽으면 로그는 밀린 것까지 받고, 그때그때 재는 값은 빈 채로 남는다. */
  lost?: Lost;
  /** message는 첫 문장이 이 장면의 목적일 때만 적는다. */
  wanted: { tone: Headline["tone"]; rules: string[]; message?: string };
}

interface Lost { items: ItemId[]; reason: "timeout" | "network_down" }

interface Plan {
  id: string;
  checkId: CheckId | null;
  seed: number;
  durationMs: number;
  startAt: string;
  free?: boolean;
  scale?: number;
  /** 재생이 시작되기 몇 분 전에 연결됐던 배포. 뒤에 다시 연결되면 되돌리기다. */
  deployedBefore?: { id: string; minutes: number };
  recording?: { width: number; height: number };
  /** This scene shows another service than the demo shop. Its name is demo.<id>.service. */
  otherService?: boolean;
  scenes: Scene[];
}

const AFTERNOON = "2026-12-15T06:00:00Z"; // 한국 시각 오후 3시
const DAWN = "2026-12-14T19:00:00Z"; // 한국 시각 새벽 4시. 요청이 가장 뜸하다
const EVENING = "2026-12-16T10:00:00Z";

function finding(lint: string, level: InventoryObject["level"], schema: string, name: string, args: string | null = null): InventoryObject {
  const label = `${schema}.${name}${args === null ? "" : `(${args})`}`;
  return { key: `${lint}:${label}`, groupKey: lint, level, label, attrs: { schema, name, ...(args === null ? {} : { arguments: args }) } };
}

const DEFINER = "authenticated_security_definer_function_executable";
const OPEN_TABLES: InventoryObject[] = ["coupons", "order_memos"].map((name) => finding("rls_disabled_in_public", "ERROR", "public", name));
const OPEN_FUNCTIONS: InventoryObject[] = ["approve_refund", "close_month", "export_orders", "merge_accounts", "recount_stock", "set_role"].map((name) => finding(DEFINER, "WARN", "public", name, ""));

const REGRESSION: Mood = { functionErrorRatio: 0.24 };
/** The database blocks the first duplicate only after people have waited and pressed again. */
const FIRST_DUPLICATES: Level = [[0, 0], [1, 0], [2, 0.8]];
// 기다리다 다시 누른 만큼 요청이 늘어난다.
const DUPLICATE: Mood = { volume: 1.2, timeoutsPerMin: 1.4, duplicatesPerMin: 0.8, repeatsPerMin: 0.6 };
/** 다음 단계에서 새 배포가 연결되면 시간 초과와 중복이 멈춘다. */
const FIXED_AFTER = 3;
const until = (level: number, minute: number, after = 0): Level => [[0, level], [minute, level], [minute + 1, after]];
const FIXED_BY_DEPLOY: Mood = { volume: until(1.2, FIXED_AFTER, 1), timeoutsPerMin: until(1.4, FIXED_AFTER), duplicatesPerMin: until(0.8, FIXED_AFTER), repeatsPerMin: until(0.6, FIXED_AFTER), noRareErrors: true };

/** Supabase에 묻는 항목과, 인터넷이 끊기면 읽지 못하는 것 모두 */
const FROM_SUPABASE: ItemId[] = ITEM_IDS.filter((id) => /^(DB|SB)-/.test(id) || id === "OP-4");
const SLOW_ANSWERS: Lost = { items: FROM_SUPABASE, reason: "timeout" };
const NO_INTERNET: Lost = { items: [...ITEM_IDS], reason: "network_down" };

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
    id: "deploy-regression", checkId: "PC-7", seed: 23, durationMs: 36000, startAt: AFTERNOON, deployedBefore: { id: "demo-101", minutes: 285 },
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "calm", rules: [] } },
      { atMs: 6000, after: 2, extra: (from) => [deployed("demo-102", from + minutes(1))], wanted: { tone: "change", rules: [] } },
      { atMs: 11000, after: 1, mood: REGRESSION, wanted: { tone: "change", rules: [] } },
      { atMs: 17000, after: 10, mood: REGRESSION, wanted: { tone: "critical", rules: ["pc-7.deploy-regression"] } },
      { atMs: 28000, after: 32, extra: (from) => [deployed("demo-101", from + minutes(1))], wanted: { tone: "calm", rules: [] } },
    ],
  },
  {
    id: "duplicate-requests", checkId: "PC-5", seed: 46, durationMs: 42000, startAt: EVENING,
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "calm", rules: [] } },
      { atMs: 7000, after: 4, mood: { timeoutsPerMin: 1.4 }, wanted: { tone: "change", rules: [] } },
      { atMs: 14000, after: 5, mood: { ...DUPLICATE, duplicatesPerMin: FIRST_DUPLICATES }, wanted: { tone: "warning", rules: ["ap-4.timeouts"] } },
      { atMs: 22000, after: 6, mood: DUPLICATE, wanted: { tone: "warning", rules: ["pc-5.duplicate-requests", "ap-4.timeouts"] } },
      { atMs: 32000, after: 55, mood: FIXED_BY_DEPLOY, extra: (from) => [deployed("demo-103", from + minutes(FIXED_AFTER))], wanted: { tone: "calm", rules: [] } },
    ],
  },
  {
    id: "open-table", checkId: "PC-10", seed: 41, durationMs: 28000, startAt: AFTERNOON,
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "calm", rules: [] } },
      { atMs: 7000, after: 2, extra: (_, now) => [advisor(OPEN_TABLES, now)], wanted: { tone: "critical", rules: ["pc-10.open-data"] } },
      { atMs: 17000, after: 3, extra: (_, now) => [advisor([...OPEN_TABLES, ...OPEN_FUNCTIONS], now)], wanted: { tone: "critical", rules: ["pc-10.open-data", "sb-3.review"] } },
    ],
  },
  {
    id: "pause-risk", checkId: "PC-15", seed: 53, durationMs: 20000, startAt: AFTERNOON, free: true, scale: 0.002, otherService: true,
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
      { atMs: 7000, after: 20, mood: { volume: [[0, 1], [8, 3], [20, 4.2]], apiLatencyMs: [[0, 140], [20, 260]], connectionRatio: [[0, 0.22], [20, 0.36]], cpuRatio: [[0, 0.12], [20, 0.36]] }, wanted: { tone: "change", rules: ["sb-4.traffic-up"] } },
      { atMs: 15000, after: 30, mood: { volume: [[0, 4.2], [18, 7.6], [30, 8.2]], apiLatencyMs: [[0, 260], [10, 1050], [30, 1450]], connectionRatio: [[0, 0.36], [30, 0.7]], cpuRatio: [[0, 0.36], [30, 0.76]] }, wanted: { tone: "warning", rules: ["sb-4.slow", "sb-4.traffic-up"] } },
      { atMs: 24000, after: 90, mood: { volume: [[0, 8.2], [22, 1.2], [40, 1]], apiLatencyMs: [[0, 1450], [25, 170], [45, 140]], connectionRatio: [[0, 0.7], [25, 0.23], [45, 0.22]], cpuRatio: [[0, 0.76], [25, 0.14], [45, 0.12]] }, wanted: { tone: "calm", rules: [] } },
    ],
  },
  {
    id: "few-requests", checkId: null, seed: 98, durationMs: 26000, startAt: DAWN, scale: 0.015,
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "unknown", rules: [], message: "headline.site_only" } },
      { atMs: 8000, after: 15, mood: { functionErrorRatio: 1 }, wanted: { tone: "unknown", rules: [], message: "headline.undecided" } },
      { atMs: 17000, after: 10, wanted: { tone: "unknown", rules: [], message: "headline.undecided" } },
    ],
  },
  {
    id: "lost-connection", checkId: null, seed: 83, durationMs: 30000, startAt: EVENING,
    scenes: [
      { atMs: 0, after: 0, wanted: { tone: "calm", rules: [] } },
      { atMs: 7000, after: 5, lost: SLOW_ANSWERS, wanted: { tone: "unknown", rules: [], message: "headline.unknown" } },
      { atMs: 15000, after: 11, lost: NO_INTERNET, wanted: { tone: "unknown", rules: [], message: "headline.offline" } },
      { atMs: 23000, after: 12, wanted: { tone: "calm", rules: [] } },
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

/** 화면을 새로 그리기 몇 초 전에 읽었다. */
const READ_AGO_SEC = 10;
const HOUR_SEC = 3600;
const BY_MINUTE = ["http.requests", "http.server_errors", "http.timeouts", "db.commits"];
/** 지나간 뒤에는 다시 읽을 수 없는 값: 사이트 접속, 헬스, 서버 지표, DB의 값, Vercel 함수 로그 */
const isMomentary = ({ metric, target }: MetricSeries): boolean => /^(probe|host|service|tls|db)\./.test(metric) || target === NODE.functions;
const isFromSupabase = ({ target }: MetricSeries): boolean => target.includes("@r2");

/** 못 읽은 동안의 자료를 뺀다. 인터넷이 끊겼으면 아무것도 오지 않고, 그 사실만 남는다. */
function received(items: MetricSeries[], lost: Lost | undefined, now: number): IngestItem[] {
  if (!lost) return items;
  if (lost.reason === "network_down") return [gaugeNow("probe.control_ok", NODE.client, 0, now, 60)];
  return items.filter((one) => !isFromSupabase(one));
}

/** 밀린 로그. 못 읽은 동안의 것 가운데 다시 읽을 수 있는 것만 온다. */
const caughtUp = (items: MetricSeries[], lost: Lost | undefined): MetricSeries[] => (lost ? items.filter((one) => !isMomentary(one) && (lost.reason === "network_down" || isFromSupabase(one))) : []);

/** 처음 한 번 읽어 둔 것. 감시 범위는 단계마다 다시 넣으므로 뺀다. */
function firstReads(now: number, free: boolean): IngestItem[] {
  const seen = now - HOUR_SEC;
  return [
    ...baseline(design.registry, now, free).filter((item) => item.type !== "coverage"), ...growth(now, free),
    advisor([], seen), fact("probe.has_health_url", NODE.site, false, seen),
  ];
}

function ingestFor(plan: Plan): GivenStep[] {
  const data = new DemoData(plan.seed, plan.scale);
  const free = plan.free ?? false;
  let now = at(plan.startAt);
  let lastRead: Partial<Record<ItemId, number>> = {};
  let missed: MetricSeries[] = [];
  return plan.scenes.map((scene, i) => {
    const from = now;
    now += minutes(scene.after);
    const read = now - READ_AGO_SEC;
    const { lost } = scene;
    const rows = coverage(design.registry, read, free).flatMap((row) => (lost ? unread([row], lost.items, lost.reason, lastRead[row.itemId] ?? read) : [row]));
    lastRead = Object.fromEntries(ITEM_IDS.map((id) => [id, lost?.items.includes(id) ? lastRead[id] : read])) as typeof lastRead;
    const series = i === 0 ? byMinute(data.history(now), BY_MINUTE, now - HOUR_SEC) : data.span(from, now, 60, scene.mood);
    const all = [...series, ...connections(series), ...(i === 0 ? [] : keepsReading(at(plan.startAt), from, now))];
    const late = lost ? [] : missed;
    missed = lost ? [...missed, ...caughtUp(all, lost)] : [];
    const { deployedBefore: earlier } = plan;
    const first = i === 0 ? [...firstReads(now, free), ...(earlier ? [deployed(earlier.id, now - minutes(earlier.minutes))] : [])] : [];
    const items = [...first, ...rows, ...late, ...received(all, lost, now), ...(free || lost ? [] : backupReads(at(plan.startAt), i === 0 ? from - 1 : from, now)), ...(scene.extra?.(from, now) ?? [])];
    return { atMs: scene.atMs, asOf: iso(now), caption: { key: `demo.${plan.id}.step${i + 1}` }, ingest: items };
  });
}

function mismatch(plan: Plan, answers: Expected[]): string[] {
  return plan.scenes.flatMap(({ wanted }, i) => {
    const { headline, findings } = answers[i]!;
    const rules = findings.filter((one) => one.status === "open").map((one) => one.ruleId);
    const { tone, message = headline.message.key } = wanted;
    const same = headline.tone === tone && headline.message.key === message && rules.join() === wanted.rules.join();
    return same ? [] : [`${plan.id} 장면 ${i + 1}: ${tone} ${message} [${wanted.rules}]을 기대했는데 ${headline.tone} ${headline.message.key} ${headline.detail?.key ?? ""} [${rules}]`];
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
  const wrong = [...mismatch(plan, answers), ...carriedDifferences(steps, design).map((one) => `${plan.id} ${one}`)];
  problems.push(...wrong);
  if (wrong.length) continue;
  const { id, checkId, seed, durationMs, startAt, recording, otherService } = plan;
  const scenario: DemoScenario = {
    schemaVersion: 1, id, title: { key: `demo.${id}.title` }, summary: { key: `demo.${id}.summary` }, ...(otherService ? { service: { key: `demo.${id}.service` } } : {}), checkId, seed, durationMs, startAt,
    ...(recording ? { recording } : {}), steps: steps.map((step, i) => ({ ...step, expected: answers[i]! })),
  };
  writeFileSync(join(STAGE1, "demo", `${id}.json`), print(scenario));
}
console.log(problems.length ? problems.join("\n") : `데모 ${PLANS.length}개를 썼다`);
process.exitCode = problems.length ? 1 : 0;
