// 지어낸 요청으로 앱의 하루를 돌려 보는 도구. review-gaps.ts와 scenes.test.ts가 함께 쓴다.
// 시각은 "0분"에서 몇 분 뒤인지로 적는다. 요청은 고르게 오고 자료는 그 분이 끝나자마자 온다고 본다. 실제로는 자료가 늦게 오는 만큼 뒤로 밀린다.

import type { Message } from "../../../docs/stage1/contracts/common.ts";
import type { IngestItem } from "../../../docs/stage1/contracts/ingest.ts";
import type { Rule } from "../../../docs/stage1/contracts/rules.ts";
import type { Finding, TargetState, Headline } from "../../../docs/stage1/contracts/screen.ts";
import { baseline, deployed, NODE, SUPABASE, VERCEL } from "./demo-data.ts";
import { keepAcks, tick, visibleFindings, type Acks, type EngineState } from "./engine.ts";
import { formatMessage } from "./format.ts";
import { headlineOf, statesOf } from "./home.ts";
import { loadDesign } from "./load.ts";
import { notices, type Log, type Notice } from "./notify.ts";
import { falselyFine, fineWithFew, miscountedUnread, quietGroups } from "./state-check.ts";
import { addItems, EMPTY, seconds, type World } from "./world.ts";

export const design = loadDesign();
export const ZERO = seconds("2026-12-15T06:00:00Z");
export const HOUR = 60;
/** 수집기가 staleAfter를 정하는 바닥값(10분). 장면의 수집은 모두 1분 간격이다. */
export const STALE_MINUTES = 10;
export const { functions: FUNCTIONS, api: DATA_API, auth: AUTH, storage: STORAGE, site: SITE, client: CLIENT, database: DATABASE } = NODE;
export const NAMES: Record<string, string> = { [FUNCTIONS]: "서버 함수", [DATA_API]: "Data API", [SITE]: "사이트", [DATABASE]: "데이터베이스", [VERCEL]: "Vercel", [SUPABASE]: "Supabase" };

export const timeOf = (minute: number): number => ZERO + minute * 60;
export const stamp = (minute: number): string => new Date(timeOf(minute) * 1000).toISOString().replace(".000Z", "Z");
export const say = (message: Message): string =>
  formatMessage(message, { locale: "ko", texts: design.texts.ko, nodeName: (id) => NAMES[id] ?? id, timeZone: "Asia/Seoul" });

// ── 지어낸 요청 ────────────────────────────────────────────

export interface Row { requests: number; errors: number; clientErrors?: number }
/** 그 1분의 요청. null은 앱이 보지 못한 1분이다. */
export type Traffic = (minute: number) => Row | null;

export const FAR = 100_000;
/** 시간당 perHour건을 분마다 고르게 나눈다. */
export const evenly = (perHour: number) => (minute: number): number =>
  Math.floor(((minute + FAR + 1) * perHour) / HOUR) - Math.floor(((minute + FAR) * perHour) / HOUR);

export interface Failure { ratio: number; from?: number; until?: number }
/** from부터 until 전까지 요청의 ratio만큼 실패한다. */
export function traffic(perHour: number, failure: Failure = { ratio: 0 }): Traffic {
  const requestsAt = evenly(perHour);
  const { ratio, from = -Infinity, until = Infinity } = failure;
  const origin = Number.isFinite(from) ? from : -FAR;
  const sinceOrigin = (minute: number) => Math.floor(((minute + FAR) * perHour) / HOUR) - Math.floor(((origin + FAR) * perHour) / HOUR);
  const failed = (minute: number) => Math.floor(sinceOrigin(minute) * ratio + 1e-9);
  return (minute) => ({ requests: requestsAt(minute), errors: minute >= from && minute < until ? failed(minute + 1) - failed(minute) : 0 });
}

export const quiet: Traffic = () => ({ requests: 0, errors: 0 });

export function count(metric: string, target: string, from: number, values: (number | null)[], dims?: Record<string, string>): IngestItem {
  return { type: "metric", metric, target, ...(dims ? { dims } : {}), start: stamp(from), stepSec: 60, values, quality: "measured" };
}

/** 등록부에 있지만 장면에서는 일어나지 않는 일. 늘 0건이다. */
export const neverHappens = (target: string): string[] =>
  target === FUNCTIONS ? ["http.timeouts"] : target === DATA_API || target === AUTH ? ["http.rate_limited"] : [];

export function http(target: string, from: number, to: number, load: Traffic): IngestItem[] {
  const rows = Array.from({ length: to - from }, (_, i) => load(from + i));
  const pick = (read: (row: Row) => number) => rows.map((row) => (row ? read(row) : null));
  return [
    count("http.requests", target, from, pick((row) => row.requests)), count("http.server_errors", target, from, pick((row) => row.errors)),
    count("http.client_errors", target, from, pick((row) => row.clientErrors ?? 0)),
    // Browsers ask Supabase. Nobody but the site asks the functions.
    ...(target.endsWith("@r2") ? [count("http.requests", target, from, pick((row) => row.requests), { caller: "browser" }), count("http.server_errors", target, from, pick((row) => row.errors), { caller: "browser" })] : []),
    ...neverHappens(target).map((metric) => count(metric, target, from, pick(() => 0))),
  ];
}

export type When = (minute: number) => boolean;
export const always: When = () => true;

/** 앱이 1분마다 여는 첫 화면. 따로 적지 않으면 늘 열린다. isOn이 거짓이면 앱이 꺼져 있어 재지 못한 분이다. */
export function probe(from: number, to: number, isUp: When, isOn: When): IngestItem[] {
  const minutes = Array.from({ length: to - from }, (_, i) => from + i);
  const measured = (value: (minute: number) => number) => minutes.map((minute) => (isOn(minute) ? value(minute) : null));
  // gauge는 잰 시각을 적으므로 첫 시각이 한 칸 뒤다.
  return [count("probe.ok", SITE, from + 1, measured((minute) => (isUp(minute) ? 1 : 0))), count("probe.control_ok", CLIENT, from + 1, measured(() => 1))];
}

const HEALTH_MINUTES = 5;
/** What is read of the places nobody counts requests for: do they answer (every 5 minutes), and how full is the database (every minute). */
export function answers(from: number, to: number, isOn: When = always, isAnswering: When = always): IngestItem[] {
  const checks = Array.from({ length: Math.ceil((to - from) / HEALTH_MINUTES) }, (_, i) => from + i * HEALTH_MINUTES);
  const values = checks.map((minute) => (isOn(minute) ? Number(isAnswering(minute)) : null));
  return [DATA_API, AUTH, STORAGE, DATABASE].map((target): IngestItem =>
    ({ type: "metric", metric: "service.healthy", target, start: stamp(from), stepSec: HEALTH_MINUTES * 60, values, quality: "measured" }));
}
export function databaseUse(from: number, to: number, isOn: When = always): IngestItem[] {
  return [
    count("db.connection_ratio", DATABASE, from, Array.from({ length: to - from }, (_, i) => (isOn(from + i) ? 0.2 : null))),
    { type: "metric", metric: "disk.used_ratio", target: DATABASE, start: stamp(from), stepSec: 24 * HOUR * 60, values: Array.from({ length: Math.ceil((to - from) / (24 * HOUR)) }, () => 0.19), quality: "measured" },
  ];
}

export const deploy = (minute: number): IngestItem => deployed(`review-${minute}`, timeOf(minute));

export interface Setup { from: number; to: number; functions?: Traffic; api?: Traffic; auth?: Traffic; isUp?: When; isOn?: When; more?: IngestItem[] }
export function worldOf({ from, to, functions = quiet, api = quiet, auth = quiet, isUp = always, isOn = always, more = [] }: Setup): World {
  const given = new Set(more.flatMap((item) => (item.type === "metric" ? [`${item.metric}|${item.target}`] : [])));
  const usual = [...answers(from, to, isOn), ...databaseUse(from, to, isOn)].filter((item) => item.type !== "metric" || !given.has(`${item.metric}|${item.target}`));
  return addItems(EMPTY, [
    ...baseline(design.registry, timeOf(from), false), ...usual, ...http(FUNCTIONS, from, to, functions), ...http(DATA_API, from, to, api),
    ...http(AUTH, from, to, auth), ...http(STORAGE, from, to, quiet), ...probe(from, to, isUp, isOn), ...more,
  ]);
}

// ── 1분마다 규칙을 돌려 화면을 적는다 ──────────────────────────────

export interface Moment {
  minute: number; headline: string; headlineKey: string; tone: string; told: Headline; functions: string; api: string; open: string[]; severities: string[]; closed: string[];
  states: TargetState[]; findings: Finding[]; notices: Notice[];
}

/**
 * 잘 읽고 있는 수집은 1분마다 성공한 시각을 새로 적는다.
 * 약속한 때(staleAfter)까지 새로 읽지 못하면 엔진이 스스로 "확인 불가"로 바꾼다(1-4).
 */
export const collectedAt = (world: World, minute: number): World => ({
  ...world,
  coverage: world.coverage.map((row) => (row.reading === "ok" ? { ...row, lastSuccessAt: stamp(minute), lastAttemptAt: stamp(minute), staleAfter: stamp(minute + STALE_MINUTES) } : row)),
});

export interface Play {
  before?: EngineState;
  /** 이 분에 모든 수집이 멈춘다 */
  stopsAt?: number;
  rules?: Rule[];
  rulesOff?: string[];
  /** 이 분에 열려 있는 문제에 모두 "확인했어요"라고 답한다. */
  acknowledgeAt?: number | undefined;
  /** 앞서 돌릴 때 남은 답 */
  acks?: Acks;
  /** 앱이 다시 돌기 시작한 분. 켰거나 절전에서 깬 때다. */
  runningSince?: number | undefined;
  /** 앞에서 이미 보낸 알림의 기록 */
  log?: Log;
}
export function play(world: World, from: number, to: number, options: Play = {}): { moments: Moment[]; state: EngineState; log: Log; acks: Acks } {
  const { before = {}, stopsAt = Infinity, rules = design.rules, rulesOff = [], acknowledgeAt } = options;
  const runningSince = options.runningSince === undefined ? undefined : timeOf(options.runningSince);
  let state = before;
  let acks: Acks = options.acks ?? {};
  let log = options.log ?? {};
  const moments = Array.from({ length: to - from + 1 }, (_, i): Moment => {
    const minute = from + i;
    const now = timeOf(minute);
    if (minute === acknowledgeAt) acks = answered(state, now);
    const engine = { vocabulary: design.vocabulary, texts: design.texts.ko, rules, rulesOff, acks, runningSince, world: collectedAt(world, Math.min(minute, stopsAt)) };
    state = tick(engine, state, now);
    acks = keepAcks(acks, state, now, engine.world);
    const findings = visibleFindings(engine, state);
    const told = notices(rules, state, findings, log, now);
    log = told.log;
    const input = { ...engine, registry: design.registry, now };
    const states = statesOf(input, findings, state);
    const wrong = [...falselyFine(states), ...quietGroups(states, findings, world.topology),
      ...fineWithFew(input, states, state).filter((one) => !one.isClosing).map(({ target }) => `${target}: called fine with too few requests`)];
    // 어느 장면에서나 지킬 약속이라 여기서 본다. 장면마다 따로 적지 않는다.
    const headline = headlineOf(input, findings, states);
    wrong.push(...miscountedUnread(headline, states, world.topology));
    if (wrong.length) throw new Error(`${minute}분: ${wrong.join(", ")}`);
    const summary = (target: string) => say(states.find((one) => one.target === target)!.summary);
    const open = findings.filter((one) => one.status === "open");
    return {
      minute, headline: say(headline.message), headlineKey: headline.message.key, tone: headline.tone, told: headline, functions: summary(FUNCTIONS), api: summary(DATA_API),
      open: open.map((one) => one.ruleId), severities: open.map((one) => one.severity),
      closed: findings.flatMap((one) => (one.status !== "open" && one.recovery ? [say(one.recovery)] : [])),
      states, findings, notices: told.send,
    };
  });
  return { moments, state, log, acks };
}

/** 열린 문제 모두에 "확인했어요"라고 답한 기록. 감시가 끊긴 것(A-6)에는 답할 수 없다. */
function answered(state: EngineState, now: number): Acks {
  return Object.fromEntries(Object.entries(state).flatMap(([id, { finding, measure }]) =>
    (finding?.status === "open" && !finding.ruleId.startsWith("a-6.") ? [[id, { at: new Date(now * 1000).toISOString().replace(".000Z", "Z"), severity: finding.severity, measure }]] : [])));
}

// ── 무작위 요청 ─────────────────────────────────────────────

/** 씨앗이 같으면 같은 순서로 나오는 0~1의 수(mulberry32) */
export function randomFrom(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), state | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** 그 시간대에 들쭉날쭉하게 오는 요청 수(푸아송) */
export function arrivals(expected: number, random: () => number): number {
  const limit = Math.exp(-expected);
  let [count, left] = [0, random()];
  while (left > limit) { count += 1; left *= random(); }
  return count;
}

/** [from, to)의 요청을 무작위로 만든다. ratioAt은 그 분에 요청 하나가 실패할 확률이다. */
export function randomRows(random: () => number, perHour: number, from: number, to: number, ratioAt: (minute: number) => number): Row[] {
  return Array.from({ length: to - from }, (_, i): Row => {
    const requests = arrivals(perHour / HOUR, random);
    const errors = Array.from({ length: requests }, random).filter((one) => one < ratioAt(from + i)).length;
    return { requests, errors };
  });
}

export function randomTraffic(seed: number, perHour: number, from: number, to: number, ratioAt: (minute: number) => number): Traffic {
  const rows = randomRows(randomFrom(seed), perHour, from, to, ratioAt);
  return (minute) => rows[minute - from] ?? null;
}
