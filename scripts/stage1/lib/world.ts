// 수집한 자료를 모아 두고, 정해진 시각(now)까지 들어온 것만 보고 값을 읽는다.
// 2단계 이후의 SQLite 조회가 해야 할 일을 메모리에서 똑같이 한다. 뜻은 docs/stage1/03-rules.md 3장에 있다.

import type { Vocabulary } from "../../../docs/stage1/contracts/registry.ts";
import type {
  CoverageUpdate, FactUpdate, IngestItem, MetricSeries, MonitorEvent, ObjectSet, Provider,
} from "../../../docs/stage1/contracts/ingest.ts";
import type { Aggregation, TargetKind } from "../../../docs/stage1/contracts/rules.ts";
import { isMapOld, mapOf, remembered as rememberedSeen, withProject, type FlowMap, type MapMemory } from "./map.ts";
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
const HOUR = 3600;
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
  const topology = isMapOld(world.memory, now, world.events) ? mapOf(world.memory, now, world.events) : world.topology;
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

/** The user connected this project. Nothing was read of it. */
export function connected(world: World, id: string, provider: Provider): World {
  const memory = withProject(world.memory, id, provider);
  return { ...world, memory, topology: mapOf(memory) };
}

export function addItems(world: World, items: IngestItem[]): World {
  const pick = <T extends IngestItem["type"]>(type: T) =>
    items.filter((item): item is Extract<IngestItem, { type: T }> => item.type === type);
  const seen = pick("topology");
  const memory = seen.reduce(rememberedSeen, world.memory);
  const topology = seen.length ? mapOf(memory) : world.topology;
  const news = seen.length ? placeEvents({ nodes: world.topology.nodes, memory: world.memory }, { nodes: topology.nodes, memory }) : [];
  return {
    memory, topology,
    series: [...world.series, ...pick("metric")],
    events: newestBy([...world.events, ...news, ...pick("event")], (event) => event.id),
    facts: [...world.facts, ...pick("fact")],
    objects: [...world.objects, ...pick("objects")],
    coverage: newestBy([...world.coverage, ...withSince(world.coverage, pick("coverage"))], coverageKey),
  };
}

/** By the signs themselves. The order of a language (localeCompare) is another one on every PC, and the store has none. */
export const byText = (a: string, b: string): number => Number(a > b) - Number(a < b);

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

/**
 * The rows about one item that count for this place: of its own project, or, if the item belongs to another provider, all of that one's projects.
 * What was read of a second project of the same provider says nothing about this one.
 */
export function rowsNear(world: World, itemId: string, target: string): CoverageState[] {
  const groupOf = (id: string) => world.topology.nodes.find((node) => node.id === id)?.groupId ?? id;
  const providerOf = (id: string) => world.topology.groups.find((group) => group.id === groupOf(id))?.provider;
  const all = world.coverage.filter((row) => row.itemId === itemId);
  const own = all.filter((row) => groupOf(row.target) === groupOf(target));
  if (own.length) return own;
  const mine = providerOf(target);
  return all.filter((row) => mine === undefined || providerOf(row.target) !== mine);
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

/** Every cell with a value, in order of its end. If the same cell comes again the later one counts. */
interface Cells { all: Cell[]; isMixed: boolean; isCount: boolean }

function cells(series: MetricSeries[], isCount: boolean): Cells {
  const all = newestBy(rawCells(series, isCount), (cell) => `${cell.dims}|${cell.step}|${cell.from}`).sort((a, b) => a.to - b.to);
  return { all, isMixed: new Set(all.map((cell) => cell.step)).size > 1, isCount };
}

const slotOf = (cell: Cell, step: number): string => `${cell.dims}|${Math.floor(cell.from / step)}`;

/** The longer cells that know more than the finer ones inside them, and the finer ones they don't replace. */
function replaced(finer: Cell[], longer: Cell[], step: number, isCount: boolean): Cell[] {
  const inside = new Map<string, { known: number; sum: number }>();
  for (const cell of finer) {
    const { known, sum } = inside.get(slotOf(cell, step)) ?? { known: 0, sum: 0 };
    inside.set(slotOf(cell, step), { known: known + cell.step, sum: sum + cell.value! });
  }
  const winners = longer.filter((cell) => {
    const { known, sum } = inside.get(slotOf(cell, step)) ?? { known: 0, sum: 0 };
    return known < step * MIN_KNOWN_RATIO || (isCount && known < step && cell.value! > sum);
  });
  const taken = new Set(winners.map((cell) => slotOf(cell, step)));
  return [...finer.filter((cell) => !taken.has(slotOf(cell, step))), ...winners];
}

/**
 * Of cells that lie over each other only one kind may count, or a request is counted twice. The finer ones count if they cover at least
 * 80 % of the longer one. A few minutes that were seen live must not hide the hour they are part of. A longer count that knows of more
 * wins as long as anything is missing in the finer ones: what they don't have may be the failures.
 * Half hours are a copy for the usual value: they give way to an hour, whatever they know.
 */
function withoutOverlap(all: Cell[], isCount: boolean): Cell[] {
  const steps = [...new Set(all.map((cell) => cell.step))].sort((a, b) => a - b);
  if (steps.length < 2) return all;
  const of = (step: number) => all.filter((cell) => cell.step === step);
  const climb = (found: Cell[], step: number) => replaced(found, of(step), step, isCount);
  const upToHour = steps.filter((step) => step <= HOUR && step !== USUAL_STEP_SEC).reduce<Cell[]>(climb, []);
  const hours = new Set(upToHour.filter((cell) => cell.step === HOUR).map((cell) => slotOf(cell, HOUR)));
  const halves = of(USUAL_STEP_SEC).filter((cell) => !hours.has(slotOf(cell, HOUR)));
  return steps.filter((step) => step > HOUR).reduce<Cell[]>(climb, replaced(upToHour, halves, USUAL_STEP_SEC, isCount)).sort((a, b) => a.to - b.to);
}

/**
 * The cells that answer a question about [from, to]: only those that lie wholly inside. A longer one that sticks out can't be cut,
 * so it doesn't push out the finer ones inside either.
 */
function between({ all, isMixed, isCount }: Cells, from: number, to: number): Cell[] {
  const inside = all.slice(countUntil(all, from), countUntil(all, to)).filter((cell) => cell.from >= from);
  return isMixed ? withoutOverlap(inside, isCount) : inside;
}

/** The newest cell that is over. Of several that end together the finest. It says up to when and how finely was read. */
function newestOf({ all }: Cells, now: number): Cell | undefined {
  const last = all[countUntil(all, now) - 1];
  return last && all.slice(countUntil(all, last.to - 1), countUntil(all, last.to)).filter((cell) => cell.to === last.to).reduce((a, b) => (b.step < a.step ? b : a));
}

const isStale = (newest: Cell, now: number): boolean => now - newest.to > Math.max(STALE_FLOOR_SEC, STALE_STEPS * newest.step);

/** 같은 자료를 1분마다 다시 풀지 않게 기억해 둔다. 자료가 바뀌면 world.series가 새 배열이 되어 저절로 다시 만든다. */
const remembered = new WeakMap<MetricSeries[], Map<string, Cells>>();
function cellsOf(world: World, key: string, make: () => Cells): Cells {
  const mine = remembered.get(world.series) ?? new Map<string, Cells>();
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
  switch (agg) {
    case "sum": return sumOf(all);
    // An hour weighs more than a minute.
    case "avg": return averageOf(all);
    case "max": return Math.max(...values);
    case "min": return Math.min(...values);
    case "last": return values.at(-1)!;
    case "minutes": return all.some((cell) => cell.step > 60) ? undefined : values.filter((value) => value > 0).length;
  }
}

const sumOf = (all: Cell[]): number => all.reduce((total, cell) => total + cell.value!, 0);
const averageOf = (all: Cell[]): number => {
  const shortest = Math.min(...all.map((cell) => cell.step));
  return all.reduce((total, cell) => total + cell.value! * (cell.step / shortest), 0) / (lengthOf(all) / shortest);
};
const lengthOf = (all: Cell[]): number => all.reduce((total, cell) => total + cell.step, 0);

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
function knownCells(world: World, vocabulary: Vocabulary, query: MetricQuery): Cells {
  const count = isCount(vocabulary, query.metric);
  const asked = count ? { ...query, dims: undefined } : query;
  return cellsOf(world, `known|${JSON.stringify([asked.metric, asked.target, asked.dims ?? null])}`, () => {
    const found = matching(world, vocabulary, asked);
    return cells(count ? found.filter(isWhole) : found, count);
  });
}

/** 값을 모르는 까닭. 알면 null이다. */
export function whyNoMetric(world: World, vocabulary: Vocabulary, query: MetricQuery, now: number): "not_checked_yet" | "no_new_data" | null {
  const newest = newestOf(knownCells(world, vocabulary, query), now);
  if (!newest) return "not_checked_yet";
  return isStale(newest, now) ? "no_new_data" : null;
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
  const newest = newestOf(known, now);
  if (!newest) return undefined;
  if (agg === "last") return now - newest.at <= windowSec ? newest.value : undefined;
  if (isStale(newest, now)) return undefined;

  const { from, to } = rangeOf(span, newest.to);
  // Not one whole cell fits in: nobody read this span, so nobody knows that nothing came.
  if (to - from < newest.step) return undefined;
  const covered = lengthOf(between(known, from, to));
  // 나누는 시각은 칸의 가운데일 수 있다. 걸친 칸은 어느 쪽에도 넣지 않으므로 한 칸만큼 봐준다.
  const spare = span.split ? newest.step : 0;
  if (covered === 0 || covered + spare < (to - from) * minKnown) return undefined;
  const chosen = between(query.dims && count ? partCells(world, vocabulary, query) : known, from, to);
  return chosen.length ? aggregate(chosen, agg) : 0;
}

/** 꼬리표를 붙여 물은 count 지표의 칸 */
function partCells(world: World, vocabulary: Vocabulary, query: MetricQuery): Cells {
  return cellsOf(world, `part|${JSON.stringify([query.metric, query.target, query.dims])}`, () => cells(matching(world, vocabulary, query), true));
}

export interface ShareBefore { part: string; whole: string; target: string; dims?: Record<string, string> | undefined; beforeSec: number; atLeast: number; withinSec: number; now: number }

/**
 * 앞서 본 요청 atLeast건 가운데의 몫. 뜻은 contracts/rules.ts의 shareBefore에 있다.
 * Unknown unless the part was read for 80 % of the time in which the whole was read. Failures nobody has read are not "none".
 */
export function readShareBefore(world: World, vocabulary: Vocabulary, asked: ShareBefore): Value {
  const queryOf = (metric: string): MetricQuery => ({ metric, target: asked.target, dims: asked.dims });
  const cellsFor = (metric: string) => (asked.dims ? partCells : knownCells)(world, vocabulary, queryOf(metric));
  const seenTo = knownCells(world, vocabulary, { metric: asked.whole, target: asked.target });
  const newest = newestOf(seenTo, asked.now);
  if (!newest) return undefined;
  const to = newest.to - asked.beforeSec;
  const older = between(cellsFor(asked.whole), to - asked.withinSec, to);
  let [sum, from] = [0, to];
  for (let i = older.length - 1; i >= 0 && sum < asked.atLeast; i -= 1) [sum, from] = [sum + older[i]!.value!, older[i]!.from];
  if (sum < asked.atLeast || sum === 0) return undefined;
  const needed = lengthOf(between(seenTo, from, to));
  const read = lengthOf(between(knownCells(world, vocabulary, queryOf(asked.part)), from, to));
  if (read === 0 || read < needed * MIN_KNOWN_RATIO) return undefined;
  return sumOf(between(cellsFor(asked.part), from, to)) / sum;
}

/** 못 읽은 칸을 빼고 센 합과, 실제로 읽은 시간. "원래 얼마나 오던 곳인가"를 볼 때만 쓴다. */
export function readKnown(world: World, vocabulary: Vocabulary, query: MetricQuery, from: number, to: number): { sum: number; knownSec: number } {
  const inside = between(knownCells(world, vocabulary, query), from, to);
  return { sum: sumOf(inside), knownSec: lengthOf(inside) };
}

/** The sum of one part (one caller, for example) in the cells that were read. */
export function readPart(world: World, vocabulary: Vocabulary, query: MetricQuery, from: number, to: number): number {
  return sumOf(between(partCells(world, vocabulary, query), from, to));
}

/** How long the newest cell is. Some providers give only one value an hour. */
export function stepOf(world: World, vocabulary: Vocabulary, query: MetricQuery, now: number): number | null {
  return newestOf(knownCells(world, vocabulary, query), now)?.step ?? null;
}

/** The longest cell that was read in this span. Whoever draws the span cell by cell must not cut a longer one. */
export function longestStep(world: World, vocabulary: Vocabulary, query: MetricQuery, from: number, to: number): number | null {
  const steps = between(knownCells(world, vocabulary, query), from, to).map((cell) => cell.step);
  return steps.length ? Math.max(...steps) : null;
}

/** Values keep coming, but not one whole cell of them lies after this time yet. */
export function isTooSoonAfter(world: World, vocabulary: Vocabulary, query: MetricQuery, at: number, now: number): boolean {
  const newest = newestOf(knownCells(world, vocabulary, query), now);
  return newest !== undefined && whyNoMetric(world, vocabulary, query, now) === null && newest.to - at < newest.step;
}

/** 어디까지 읽었는가. 이보다 뒤의 빈 시간을 "실패가 없던 시간"으로 세지 않으려고 본다. 자료가 끊겨 모름이 된 뒤에는(whyNoMetric) 지금으로 본다. */
export function readUntil(world: World, vocabulary: Vocabulary, query: MetricQuery, now: number): number {
  const newest = newestOf(knownCells(world, vocabulary, query), now);
  return newest && !isStale(newest, now) ? newest.to : now;
}

/** [from, to) 안에서 0이 아닌 값이 처음 있던 칸의 시작과 마지막으로 있던 칸의 끝. 없으면 null이다. */
export function spanSeen(world: World, vocabulary: Vocabulary, query: MetricQuery, from: number, to: number): { from: number; to: number } | null {
  const inside = between(knownCells(world, vocabulary, query), from, to).filter((cell) => cell.value! > 0);
  return inside.length ? { from: inside[0]!.from, to: inside.at(-1)!.to } : null;
}

/** 0이 아닌 값이 마지막으로 있던 칸의 끝. 한 번도 없었으면 null이다. */
export function lastSeenAt(world: World, vocabulary: Vocabulary, query: MetricQuery, now: number): number | null {
  return between(knownCells(world, vocabulary, query), -Infinity, now).findLast((cell) => cell.value! > 0)?.to ?? null;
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
  const known = between(slots, -Infinity, now);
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
export const readFact = (world: World, fact: string, target: string, now: number): Value => newestFact(world, fact, target, now)?.value;

/** The one that was seen last. An older one can arrive after it. */
export function newestFact(world: World, fact: string, target: string, now: number): FactUpdate | undefined {
  return world.facts.filter((item) => item.fact === fact && item.target === target && !item.domain && seconds(item.at) <= now)
    .toSorted((a, b) => seconds(a.at) - seconds(b.at)).at(-1);
}

export function readEvents(world: World, kind: string, target: string, withinSec: number, now: number): MonitorEvent[] {
  return world.events.filter((event) =>
    event.kind === kind && event.target === target && seconds(event.at) <= now && now - seconds(event.at) <= withinSec);
}

/** 일부만 읽은 목록(complete가 거짓)은 마지막으로 다 읽은 목록에 더한다. 빠진 대상을 사라진 것으로 보지 않는다. 다 읽은 지 이틀이 넘으면 "없다"고 말할 수 없다. */
export function readObjects(world: World, set: string, target: string, now: number): ObjectSet | undefined {
  const sets = world.objects.filter((item) => item.set === set && item.target === target && seconds(item.asOf) <= now)
    .toSorted((a, b) => seconds(a.asOf) - seconds(b.asOf));
  const last = sets.at(-1);
  if (!last || now - seconds(last.asOf) > OBJECTS_STALE_SEC) return undefined;
  if (last.complete) return last;
  const base = sets.findLastIndex((item) => item.complete);
  const objects = newestBy(sets.slice(Math.max(base, 0)).flatMap((item) => item.objects), (item) => item.key);
  return { ...last, complete: base >= 0 && now - seconds(sets[base]!.asOf) <= OBJECTS_STALE_SEC, objects };
}
