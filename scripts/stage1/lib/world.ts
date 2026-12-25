// 수집한 자료를 모아 두고, 정해진 시각(now)까지 들어온 것만 보고 값을 읽는다.
// 2단계 이후의 SQLite 조회가 해야 할 일을 메모리에서 똑같이 한다. 뜻은 docs/stage1/03-rules.md 3장에 있다.

import type { Vocabulary } from "../../../docs/stage1/contracts/registry.ts";
import type {
  CoverageUpdate, FactUpdate, IngestItem, MetricSeries, MonitorEvent, ObjectSet,
} from "../../../docs/stage1/contracts/ingest.ts";
import type { Aggregation, TargetKind } from "../../../docs/stage1/contracts/rules.ts";
import { isMapOld, mapOf, remembered as rememberedSeen, type FlowMap, type MapMemory } from "./map.ts";
import { placeEvents } from "./place-events.ts";

export const MIN_KNOWN_RATIO = 0.8;
/** 새 값이 이만큼(또는 칸 세 개만큼) 오지 않으면 모름이다. */
export const STALE_FLOOR_SEC = 600;
export const STALE_STEPS = 3;
const LEARNING_DAYS = 7;
const WEEKDAY_DAYS = 28;
const WEEKDAY_SAMPLES = 4;
/** "평소"를 쌓는 칸의 길이. 규칙이 보는 구간(30분)과 같아야 짧게 몰리는 배치를 급증으로 보지 않는다. */
export const USUAL_STEP_SEC = 1800;
const DAY = 86400;
/** 목록(Advisors, 노출 파일)은 하루 한 번 넘게 읽는다. 이보다 오래되면 모름으로 본다. */
const OBJECTS_STALE_SEC = 2 * DAY;

/** undefined: 모름, null: 없다는 것을 앎 */
export type Value = number | string | boolean | null | undefined;

export interface World {
  /** Everything the collectors have seen of the places. */
  memory: MapMemory;
  /** The map worked out from the memory (map.ts). */
  topology: FlowMap;
  series: MetricSeries[];
  events: MonitorEvent[];
  facts: FactUpdate[];
  objects: ObjectSet[];
  coverage: CoverageState[];
}

/** since: 읽을 수 있게(또는 없게) 된 때. 처음부터 한 번도 못 읽었어도 언제부터인지 안다. schema.sql의 coverage.since_ms */
export type CoverageState = CoverageUpdate & { since: string | null };

/**
 * 약속한 때(staleAfter)까지 새로 읽지 못한 항목은 저절로 "확인 불가"가 된다.
 * 수집이 조용히 멈추면 아무도 상태를 고쳐 주지 않으므로, 읽는 쪽이 시각을 보고 스스로 안다.
 */
export function expireCoverage(world: World, now: number): World {
  const isExpired = (row: CoverageState) =>
    row.capability === "on" && row.reading === "ok" && Boolean(row.staleAfter) && now > seconds(row.staleAfter!);
  const topology = isMapOld(world.memory, now) ? mapOf(world.memory, now) : world.topology;
  if (!world.coverage.some(isExpired)) return topology === world.topology ? world : { ...world, topology };
  const coverage = world.coverage.map((row): CoverageState =>
    (isExpired(row) ? { ...row, reading: "unavailable", reason: "no_new_data", since: row.staleAfter! } : row));
  return { ...world, topology, coverage };
}

/** "마지막 확인": 홈의 답에 꼭 필요한 항목(대표 항목) 가운데 가장 오래전에 성공한 것의 시각 */
export function lastCheckedAt(world: World, mainItems: string[]): string | null {
  const rows = world.coverage.filter((row) => row.capability === "on" && mainItems.includes(row.itemId));
  if (!rows.length || rows.some((row) => row.lastSuccessAt === null)) return null;
  return rows.map((row) => row.lastSuccessAt!).toSorted((a, b) => seconds(a) - seconds(b))[0]!;
}

export const EMPTY: World = {
  memory: {}, topology: mapOf({}), series: [], events: [], facts: [], objects: [], coverage: [],
};

function newestBy<T>(items: T[], key: (item: T) => string): T[] {
  return [...new Map(items.map((item) => [key(item), item])).values()];
}

const coverageKey = (row: CoverageUpdate): string => `${row.itemId}|${row.target}`;

function withSince(old: CoverageState[], rows: CoverageUpdate[]): CoverageState[] {
  return rows.map((row) => {
    const before = old.find((one) => coverageKey(one) === coverageKey(row));
    const isSame = before?.capability === row.capability && before.reading === row.reading;
    return { ...row, since: isSame ? before.since : row.lastAttemptAt };
  });
}

export function addItems(world: World, items: IngestItem[]): World {
  const pick = <T extends IngestItem["type"]>(type: T) =>
    items.filter((item): item is Extract<IngestItem, { type: T }> => item.type === type);
  const seen = pick("topology");
  const memory = seen.reduce(rememberedSeen, world.memory);
  const topology = seen.length ? mapOf(memory) : world.topology;
  const asOf = seen.map((one) => one.asOf).toSorted((a, b) => seconds(b) - seconds(a))[0];
  const news = asOf ? placeEvents({ nodes: world.topology.nodes, memory: world.memory }, topology.nodes, asOf) : [];
  return {
    memory, topology,
    series: [...world.series, ...pick("metric")],
    events: newestBy([...world.events, ...news, ...pick("event")], (event) => event.id),
    facts: [...world.facts, ...pick("fact")],
    objects: [...world.objects, ...pick("objects")],
    coverage: newestBy([...world.coverage, ...withSince(world.coverage, pick("coverage"))], coverageKey),
  };
}

export const seconds = (time: string): number => Date.parse(time) / 1000;

export function targetsOf(world: World, kind: TargetKind): string[] {
  const { groups, nodes } = world.topology;
  if (kind === "group.vercel" || kind === "group.supabase") {
    return groups.filter((group) => `group.${group.provider}` === kind).map((group) => group.id);
  }
  return nodes.filter((node) => node.kind === kind && node.presence !== "absent").map((node) => node.id);
}

/** 두 대상이 같거나, 한쪽이 다른 쪽을 품은 묶음인가 */
export function related(world: World, a: string, b: string): boolean {
  const groupOf = (id: string) => world.topology.nodes.find((node) => node.id === id)?.groupId;
  return a === b || groupOf(a) === b || groupOf(b) === a;
}

/** 후보 가운데 같은 묶음(프로젝트)에 있는 것. 없으면 모두. 프로젝트가 여럿일 때 남의 배포나 상태를 읽지 않게 한다. */
export function nearest(world: World, from: string, candidates: string[]): string[] {
  const groupOf = (id: string) => world.topology.nodes.find((node) => node.id === id)?.groupId ?? id;
  const near = candidates.filter((one) => groupOf(one) === groupOf(from));
  return near.length ? near : candidates;
}

// ── 지표 ─────────────────────────────────────────────────

interface Cell { from: number; to: number; at: number; value: number | null; step: number; dims: string }
export interface MetricQuery { metric: string; target: string; dims?: Record<string, string> | undefined }

/** count의 칸은 [시각, 시각+간격), gauge의 칸은 (시각-간격, 시각]으로 본다. */
function rawCells(series: MetricSeries[], isCount: boolean): Cell[] {
  return series.flatMap((one) => {
    const start = seconds(one.start);
    const dims = JSON.stringify(Object.entries(one.dims ?? {}).sort());
    return one.values.map((value, i) => {
      const at = start + i * one.stepSec;
      const from = isCount ? at : at - one.stepSec;
      return { from, to: from + one.stepSec, at, value, step: one.stepSec, dims };
    });
  }).filter((cell) => cell.value !== null);
}

/**
 * 값이 있는 칸만 돌려준다. 같은 칸이 다시 오면 나중 값을 쓰고, 긴 칸이 촘촘한 칸과 겹치면 촘촘한 쪽을 쓴다.
 * 겹쳐 읽거나 합친 값(1시간)과 원래 값(1분)이 함께 있어도 두 번 세지 않는다.
 */
function cells(series: MetricSeries[], isCount: boolean): Cell[] {
  const latest = newestBy(rawCells(series, isCount), (cell) => `${cell.dims}|${cell.step}|${cell.from}`);
  const slot = (cell: Cell, step: number) => `${cell.dims}|${Math.floor(cell.from / step)}`;
  const steps = [...new Set(latest.map((cell) => cell.step))];
  const finer = new Map(steps.map((step) =>
    [step, new Set(latest.filter((cell) => cell.step < step).map((cell) => slot(cell, step)))]));
  return latest.filter((cell) => !finer.get(cell.step)!.has(slot(cell, cell.step))).sort((a, b) => a.to - b.to);
}

/** 같은 자료를 1분마다 다시 풀지 않게 기억해 둔다. 자료가 바뀌면 world.series가 새 배열이 되어 저절로 다시 만든다. */
const remembered = new WeakMap<MetricSeries[], Map<string, Cell[]>>();
function cellsOf(world: World, key: string, make: () => Cell[]): Cell[] {
  const mine = remembered.get(world.series) ?? new Map<string, Cell[]>();
  remembered.set(world.series, mine);
  const found = mine.get(key) ?? make();
  mine.set(key, found);
  return found;
}

/** cell.to가 time보다 크지 않은 칸의 수. 칸은 to 순서로 놓여 있다. */
function countUntil(sorted: Cell[], time: number): number {
  let [low, high] = [0, sorted.length];
  while (low < high) {
    const middle = (low + high) >> 1;
    if (sorted[middle]!.to <= time) low = middle + 1;
    else high = middle;
  }
  return low;
}

function entryOf(vocabulary: Vocabulary, metric: string): Vocabulary["metrics"][number] {
  const entry = vocabulary.metrics.find((item) => item.name === metric);
  if (!entry) throw new Error(`등록되지 않은 지표: ${metric}`);
  return entry;
}

/** 나누는 꼬리표(splits)가 붙은 값은 전체를 대표하지 않는다. 그 꼬리표를 물었을 때만 준다. 스테이징의 결과가 운영의 결과로 읽히지 않게 한다. */
function matching(world: World, vocabulary: Vocabulary, query: MetricQuery): MetricSeries[] {
  const wanted = Object.entries(query.dims ?? {});
  const splits = (entryOf(vocabulary, query.metric).splits ?? []).filter((name) => query.dims?.[name] === undefined);
  return world.series.filter((one) =>
    one.metric === query.metric && one.target === query.target && wanted.every(([name, value]) => one.dims?.[name] === value)
    && splits.every((name) => one.dims?.[name] === undefined));
}

const isCount = (vocabulary: Vocabulary, metric: string): boolean => entryOf(vocabulary, metric).kind === "count";

function aggregate(all: Cell[], agg: Aggregation): Value {
  const values = all.map((cell) => cell.value!);
  const sum = values.reduce((a, b) => a + b, 0);
  switch (agg) {
    case "sum": return sum;
    case "avg": return sum / values.length;
    case "max": return Math.max(...values);
    case "min": return Math.min(...values);
    case "last": return values.at(-1)!;
    case "minutes": return all.some((cell) => cell.step > 60) ? undefined : values.filter((value) => value > 0).length;
  }
}

export interface Span {
  agg: Aggregation;
  windowSec: number;
  offsetSec: number;
  now: number;
  /** 구간 가운데 값이 있어야 하는 몫. 없으면 80% */
  minKnown?: number | undefined;
  /** 이 시각에서 앞뒤로 나눠 한쪽만 본다(배포 앞뒤). */
  split?: { at: number; side: "before" | "after" } | undefined;
}

const isWhole = (one: MetricSeries): boolean => !Object.keys(one.dims ?? {}).length;

/** 어디까지 읽었는지 보여 주는 칸들. count는 꼬리표 없는 합계 계열로 본다. */
function knownCells(world: World, vocabulary: Vocabulary, query: MetricQuery): Cell[] {
  const count = isCount(vocabulary, query.metric);
  const asked = count ? { ...query, dims: undefined } : query;
  return cellsOf(world, `known|${JSON.stringify([asked.metric, asked.target, asked.dims ?? null])}`, () => {
    const found = matching(world, vocabulary, asked);
    return cells(count ? found.filter(isWhole) : found, count);
  });
}

/** 값을 모르는 까닭. 알면 null이다. */
export function whyNoMetric(world: World, vocabulary: Vocabulary, query: MetricQuery, now: number): "not_checked_yet" | "no_new_data" | null {
  const known = knownCells(world, vocabulary, query);
  const newest = known[countUntil(known, now) - 1];
  if (!newest) return "not_checked_yet";
  return now - newest.to > Math.max(STALE_FLOOR_SEC, STALE_STEPS * newest.step) ? "no_new_data" : null;
}

/** 볼 구간 [from, to). 나누는 시각이 있으면 그 앞이나 뒤로 잘라 낸다. */
function rangeOf({ windowSec, offsetSec, split }: Span, newestTo: number): { from: number; to: number } {
  if (split?.side === "before") {
    const to = Math.min(newestTo, split.at);
    return { from: to - windowSec, to };
  }
  const to = newestTo - offsetSec;
  return { from: split ? Math.max(to - windowSec, split.at) : to - windowSec, to };
}

/**
 * 꼬리표로 나눈 count 지표는 수집기가 꼬리표 없는 합계 계열을 함께 보낸다.
 * 어디까지 읽었는지는 합계 계열로 보고, 찾는 꼬리표의 계열이 없으면 0으로 센다.
 */
export function readMetric(world: World, vocabulary: Vocabulary, query: MetricQuery, span: Span): Value {
  const { agg, windowSec, now, minKnown = MIN_KNOWN_RATIO } = span;
  const count = isCount(vocabulary, query.metric);
  const known = knownCells(world, vocabulary, query);
  const newest = known[countUntil(known, now) - 1];
  if (!newest) return undefined;
  if (agg === "last") return now - newest.at <= windowSec ? newest.value : undefined;
  if (now - newest.to > Math.max(STALE_FLOOR_SEC, STALE_STEPS * newest.step)) return undefined;

  const { from, to } = rangeOf(span, newest.to);
  // Not one whole cell fits in: nobody read this span, so nobody knows that nothing came.
  if (to - from < newest.step) return undefined;
  const inside = (all: Cell[]) => all.slice(countUntil(all, from), countUntil(all, to)).filter((cell) => cell.from >= from);
  const covered = inside(known).reduce((total, cell) => total + cell.step, 0);
  // 나누는 시각은 칸의 가운데일 수 있다. 걸친 칸은 어느 쪽에도 넣지 않으므로 한 칸만큼 봐준다.
  const spare = span.split ? newest.step : 0;
  if (covered === 0 || covered + spare < (to - from) * minKnown) return undefined;
  const chosen = inside(query.dims && count ? partCells(world, vocabulary, query) : known);
  return chosen.length ? aggregate(chosen, agg) : 0;
}

/** 꼬리표를 붙여 물은 count 지표의 칸 */
function partCells(world: World, vocabulary: Vocabulary, query: MetricQuery): Cell[] {
  return cellsOf(world, `part|${JSON.stringify([query.metric, query.target, query.dims])}`, () => cells(matching(world, vocabulary, query), true));
}

export interface ShareBefore { part: string; whole: string; target: string; dims?: Record<string, string> | undefined; beforeSec: number; atLeast: number; withinSec: number; now: number }

/** 앞서 본 요청 atLeast건 가운데의 몫. 뜻은 contracts/rules.ts의 shareBefore에 있다. */
export function readShareBefore(world: World, vocabulary: Vocabulary, asked: ShareBefore): Value {
  const cellsFor = (metric: string) => {
    const query = { metric, target: asked.target, dims: asked.dims };
    return asked.dims ? partCells(world, vocabulary, query) : knownCells(world, vocabulary, query);
  };
  const whole = cellsFor(asked.whole);
  const seenTo = knownCells(world, vocabulary, { metric: asked.whole, target: asked.target });
  const newest = seenTo[countUntil(seenTo, asked.now) - 1];
  if (!newest) return undefined;
  const to = newest.to - asked.beforeSec;
  const older = whole.slice(countUntil(whole, to - asked.withinSec), countUntil(whole, to));
  let [sum, from] = [0, to];
  for (let i = older.length - 1; i >= 0 && sum < asked.atLeast; i -= 1) [sum, from] = [sum + older[i]!.value!, older[i]!.from];
  if (sum < asked.atLeast) return undefined;
  const part = cellsFor(asked.part);
  const failed = part.slice(countUntil(part, from), countUntil(part, to)).reduce((total, cell) => total + cell.value!, 0);
  return failed / sum;
}

/** 못 읽은 칸을 빼고 센 합과, 실제로 읽은 시간. "원래 얼마나 오던 곳인가"를 볼 때만 쓴다. */
export function readKnown(world: World, vocabulary: Vocabulary, query: MetricQuery, from: number, to: number): { sum: number; knownSec: number } {
  const known = knownCells(world, vocabulary, query);
  const inside = known.slice(countUntil(known, from), countUntil(known, to)).filter((cell) => cell.from >= from);
  return { sum: inside.reduce((total, cell) => total + cell.value!, 0), knownSec: inside.reduce((total, cell) => total + cell.step, 0) };
}

/** The sum of one part (one caller, for example) in the cells that were read. */
export function readPart(world: World, vocabulary: Vocabulary, query: MetricQuery, from: number, to: number): number {
  const part = partCells(world, vocabulary, query);
  return part.slice(countUntil(part, from), countUntil(part, to)).filter((cell) => cell.from >= from).reduce((total, cell) => total + cell.value!, 0);
}

/** How long the newest cell is. Some providers give only one value an hour. */
export function stepOf(world: World, vocabulary: Vocabulary, query: MetricQuery, now: number): number | null {
  const known = knownCells(world, vocabulary, query);
  return known[countUntil(known, now) - 1]?.step ?? null;
}

/** The longest cell that was read in this span. Whoever draws the span cell by cell must not cut a longer one. */
export function longestStep(world: World, vocabulary: Vocabulary, query: MetricQuery, from: number, to: number): number | null {
  const steps = knownCells(world, vocabulary, query).filter((cell) => cell.to > from && cell.to <= to).map((cell) => cell.step);
  return steps.length ? Math.max(...steps) : null;
}

/** Values keep coming, but not one whole cell of them lies after this time yet. */
export function isTooSoonAfter(world: World, vocabulary: Vocabulary, query: MetricQuery, at: number, now: number): boolean {
  const known = knownCells(world, vocabulary, query);
  const newest = known[countUntil(known, now) - 1];
  return newest !== undefined && whyNoMetric(world, vocabulary, query, now) === null && newest.to - at < newest.step;
}

/** 어디까지 읽었는가. 이보다 뒤의 빈 시간을 "실패가 없던 시간"으로 세지 않으려고 본다. 새 값이 10분 넘게 오지 않았으면 지금으로 본다. */
export function readUntil(world: World, vocabulary: Vocabulary, query: MetricQuery, now: number): number {
  const known = knownCells(world, vocabulary, query);
  const newest = known[countUntil(known, now) - 1];
  return newest && now - newest.to <= STALE_FLOOR_SEC ? newest.to : now;
}

/** [from, to) 안에서 0이 아닌 값이 처음 있던 칸의 시작과 마지막으로 있던 칸의 끝. 없으면 null이다. */
export function spanSeen(world: World, vocabulary: Vocabulary, query: MetricQuery, from: number, to: number): { from: number; to: number } | null {
  const known = knownCells(world, vocabulary, query);
  const inside = known.slice(countUntil(known, from), countUntil(known, to)).filter((cell) => cell.from >= from && cell.value! > 0);
  return inside.length ? { from: inside[0]!.from, to: inside.at(-1)!.to } : null;
}

/** 0이 아닌 값이 마지막으로 있던 칸의 끝. 한 번도 없었으면 null이다. */
export function lastSeenAt(world: World, vocabulary: Vocabulary, query: MetricQuery, now: number): number | null {
  const known = knownCells(world, vocabulary, query);
  return known.slice(0, countUntil(known, now)).findLast((cell) => cell.value! > 0)?.to ?? null;
}

export type Usual = { value: number } | "learning";

export interface UsualSpan { windowSec: number; now: number; /** 구간이 두 칸에 걸칠 때 어느 쪽을 평소로 볼까. 없으면 큰 쪽 */ pick?: "max" | "min" | undefined }

/**
 * 같은 시간대의 30분 값 가운데 최근 7개의 중앙값(A-10). 4주가 쌓이면 같은 요일의 최근 4개를 본다. 꺼져 있던 날은 건너뛴다.
 * 1분마다 보는 구간은 30분 칸 둘에 걸친다. 늘었는지 볼 때는 큰 쪽, 줄었는지 볼 때는 작은 쪽과 견줘야 날마다 같은 시각에 몰리는 요청을 이상하다고 하지 않는다.
 */
export function readUsual(world: World, vocabulary: Vocabulary, query: MetricQuery, { windowSec, now, pick = "max" }: UsualSpan): Usual {
  const count = isCount(vocabulary, query.metric);
  const slots = cellsOf(world, `usual|${JSON.stringify([query.metric, query.target, query.dims ?? null])}`, () =>
    cells(matching(world, vocabulary, query).filter((one) => one.stepSec === USUAL_STEP_SEC && (!count || query.dims !== undefined || isWhole(one))), count));
  const known = slots.slice(0, countUntil(slots, now));
  const touched = [now - windowSec, now - 1].map((time) => usualAt(known, time));
  if (touched.includes(null)) return "learning";
  const median = Math[pick](...touched.map((value) => value!));
  return { value: count ? (median * windowSec) / USUAL_STEP_SEC : median };
}

function usualAt(slots: Cell[], time: number): number | null {
  const slotOf = (one: number) => Math.floor((one % DAY) / USUAL_STEP_SEC);
  const dayOf = (one: number) => Math.floor(one / DAY);
  const same = slots.filter((cell) => slotOf(cell.from) === slotOf(time) && dayOf(cell.from) < dayOf(time)).sort((a, b) => a.from - b.from);
  const days = new Set(same.map((cell) => dayOf(cell.from))).size;
  if (days < LEARNING_DAYS) return null;
  const isSameWeekday = (cell: Cell) => dayOf(cell.from) % 7 === dayOf(time) % 7;
  const used = days >= WEEKDAY_DAYS ? same.filter(isSameWeekday).slice(-WEEKDAY_SAMPLES) : same.slice(-LEARNING_DAYS);
  const sorted = used.map((cell) => cell.value!).sort((a, b) => a - b);
  const half = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[half]! : (sorted[half - 1]! + sorted[half]!) / 2;
}

// ── 그 밖의 값 ─────────────────────────────────────────────

/** 운영 도메인의 사실만 읽는다. 다른 도메인의 것(domain이 있음)은 카드에서만 본다. */
export function readFact(world: World, fact: string, target: string, now: number): Value {
  return world.facts.filter((item) => item.fact === fact && item.target === target && !item.domain && seconds(item.at) <= now)
    .toSorted((a, b) => seconds(a.at) - seconds(b.at)).at(-1)?.value;
}

export function readEvents(world: World, kind: string, target: string, withinSec: number, now: number): MonitorEvent[] {
  return world.events.filter((event) =>
    event.kind === kind && event.target === target && seconds(event.at) <= now && now - seconds(event.at) <= withinSec);
}

/** 일부만 읽은 목록(complete가 거짓)은 마지막으로 다 읽은 목록에 더한다. 빠진 대상을 사라진 것으로 보지 않는다. */
export function readObjects(world: World, set: string, target: string, now: number): ObjectSet | undefined {
  const sets = world.objects.filter((item) => item.set === set && item.target === target && seconds(item.asOf) <= now)
    .toSorted((a, b) => seconds(a.asOf) - seconds(b.asOf));
  const last = sets.at(-1);
  if (!last || now - seconds(last.asOf) > OBJECTS_STALE_SEC) return undefined;
  if (last.complete) return last;
  const base = sets.findLastIndex((item) => item.complete);
  const objects = newestBy(sets.slice(Math.max(base, 0)).flatMap((item) => item.objects), (item) => item.key);
  return { ...last, complete: base >= 0, objects };
}
