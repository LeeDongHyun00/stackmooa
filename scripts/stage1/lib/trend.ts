// 노드 카드(H-3)의 추세. 무엇을 보일지는 registry/items.json의 card가 정한다.
// start는 첫 칸의 시작이고 칸은 stepSec씩 이어진다. 읽지 못한 칸은 0이 아니라 null이다.

import type { MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { MetricSeries } from "../../../docs/stage1/contracts/ingest.ts";
import type { MetricEntry, Unit, Vocabulary } from "../../../docs/stage1/contracts/registry.ts";
import type { Evidence, Trend } from "../../../docs/stage1/contracts/screen.ts";
import { lastHour } from "./unread.ts";
import { readKnown, readMetric, readUntil, readUsual, seconds, STALE_FLOOR_SEC, USUAL_STEP_SEC, whyNoMetric, type World } from "./world.ts";

const MINUTE = 60;
const FIVE_MINUTES = 300;
const HOUR = 3600;
const DAY = 86400;
/** 문제 카드의 1분 막대도 이 추세로 그린다. */
const BY_MINUTE = ["http.requests", "http.server_errors", "http.timeouts"];
/** 분마다 튀는 값은 연결선(flows)처럼 5분 평균으로 말한다. */
const AVERAGED = ["http.latency_ms"];
/** 하루에 얼마나 늘었는지 말할 뜻이 있는 지표(DB-6) */
const GROWING = ["db.size_bytes", "disk.used_ratio", "disk.used_bytes"];
/** 칸의 길이마다 몇 칸까지 보일까: 1시간, 3시간, 그보다 길면 7칸 */
const CELLS: Record<number, number> = { [MINUTE]: 60, [FIVE_MINUTES]: 36 };
const LONG_CELLS = 7;

export interface TrendInput { world: World; vocabulary: Vocabulary; now: number }
interface Cell { from: number; step: number; value: number }

function paramOf(unit: Unit, value: number): MessageParam {
  switch (unit) {
    case "ratio": return { type: "percent", value };
    case "hours": return { type: "duration", value: value * HOUR };
    case "bool": throw new Error("예, 아니요인 값은 추세로 그리지 않는다");
    default: return { type: unit, value };
  }
}

/** 전체를 대표하는 계열. 꼬리표로 나눈 게이지가 여럿이면 하나로 합칠 수 없어 그리지 않는다(접속 단계별 시간). */
function seriesOf({ world }: TrendInput, { name, kind, splits = [] }: MetricEntry, target: string): MetricSeries[] {
  const mine = world.series.filter((one) => one.metric === name && one.target === target && splits.every((split) => one.dims?.[split] === undefined));
  if (kind === "count") return mine.filter((one) => !Object.keys(one.dims ?? {}).length);
  return new Set(mine.map((one) => JSON.stringify(one.dims ?? {}))).size > 1 ? [] : mine;
}

/** count의 start는 칸의 시작이고 gauge의 start는 잰 시각이다. 둘 다 칸의 시작으로 맞춘다. */
function cellsOf(series: MetricSeries[], kind: MetricEntry["kind"], now: number): Cell[] {
  return series.flatMap(({ start, stepSec: step, values }) => {
    const first = seconds(start) - (kind === "count" ? 0 : step);
    return values.flatMap((value, i) => (value === null || first + (i + 1) * step > now ? [] : [{ from: first + i * step, step, value }]));
  });
}

const round = (value: number): number => Number(value.toFixed(4));

/** 개수에는 소수가 없다. 연결 수의 5분 평균이나 평소의 요청 수도 "13.2개"라고 하지 않는다. */
const rounded = (unit: Unit, value: number): number => (unit === "count" ? Math.round(value) : round(value));

/** 칸의 값도 current와 같은 단위로 적는다(시간은 초로). */
const inShownUnit = (unit: Unit, value: number | null): number | null => (value === null ? null : unit === "hours" ? value * HOUR : rounded(unit, value));

/** 한 칸의 값. 촘촘한 칸이 다 있으면 그것을 모으고, 없으면 같은 길이의 칸을 쓴다. 덜 찬 칸은 모름이다. */
function valueAt(cells: Cell[], from: number, step: number, kind: MetricEntry["kind"]): number | null {
  const inside = cells.filter((cell) => cell.from >= from && cell.from + cell.step <= from + step);
  const fine = [...new Map(inside.filter((cell) => cell.step < step).map((cell) => [cell.from, cell])).values()];
  if (fine.length && fine.reduce((total, cell) => total + cell.step, 0) >= step) {
    const sum = fine.reduce((total, cell) => total + cell.value, 0);
    return round(kind === "count" ? sum : sum / fine.length);
  }
  return inside.findLast((cell) => cell.step === step)?.value ?? null;
}

/** The cells of a longer series can come last in the list and still be older. Of two that end together the finer one says more. */
const newestOf = (cells: Cell[]): Cell => cells.reduce((a, b) => (b.from + b.step - (a.from + a.step) || a.step - b.step) >= 0 ? b : a);

function drawn(cells: Cell[], { name, kind }: MetricEntry, now: number): { start: number; stepSec: number; values: (number | null)[] } {
  const newest = newestOf(cells);
  const stepSec = BY_MINUTE.includes(name) ? MINUTE : Math.max(newest.step, FIVE_MINUTES);
  // 자료가 끊겼으면 끝이 빈칸으로 보이도록 지금까지 그린다. 하루에 몇 번 읽는 값은 마지막으로 읽은 때까지다.
  const end = stepSec > FIVE_MINUTES ? newest.from + newest.step : Math.floor(now / stepSec) * stepSec;
  const count = CELLS[stepSec] ?? LONG_CELLS;
  const all = Array.from({ length: count }, (_, i) => valueAt(cells, end - (count - i) * stepSec, stepSec, kind));
  const first = Math.max(0, all.findIndex((value) => value !== null));
  return { start: end - (count - first) * stepSec, stepSec, values: all.slice(first) };
}

/** 지금 값과 구간. 요청 수는 돌의 글("최근 1시간 요청")과 같은 구간으로 센다. */
function currentOf(input: TrendInput, entry: MetricEntry, target: string, step: number): { value: number | null; windowSec: number | null } {
  const read = (agg: "sum" | "avg" | "last", windowSec: number) => {
    const value = readMetric(input.world, input.vocabulary, { metric: entry.name, target }, { agg, windowSec, offsetSec: 0, now: input.now });
    return typeof value === "number" ? value : null;
  };
  if (entry.kind === "count" && step <= FIVE_MINUTES) {
    // 칸이 넓으면 1시간의 끝에 걸친 칸을 나눌 수 없어 읽은 만큼을 셀 수 없다. 그때는 아래에서 모름이 된다.
    // 일부를 읽지 못한 시간은 돌의 글과 같이 읽은 만큼만 세고, 구간도 읽은 만큼이라고 적는다.
    const query = { metric: entry.name, target };
    const { readSec, isPart } = lastHour(input, entry.name, target);
    if (isPart && readSec > 0 && whyNoMetric(input.world, input.vocabulary, query, input.now) === null) {
      const end = readUntil(input.world, input.vocabulary, query, input.now);
      return { value: readKnown(input.world, input.vocabulary, query, end - HOUR, end).sum, windowSec: readSec };
    }
  }
  if (entry.kind === "count") return { value: read("sum", Math.max(HOUR, step)), windowSec: Math.max(HOUR, step) };
  if (AVERAGED.includes(entry.name)) {
    // The map counts the same five minutes. Without a request in them there is no answer to time.
    const requests = readMetric(input.world, input.vocabulary, { metric: "http.requests", target }, { agg: "sum", windowSec: FIVE_MINUTES, offsetSec: 0, now: input.now });
    return { value: requests === 0 ? null : read("avg", FIVE_MINUTES), windowSec: FIVE_MINUTES };
  }
  return { value: read("last", Math.max(STALE_FLOOR_SEC, 2 * step)), windowSec: null };
}

/** 구간을 30분 칸의 경계에서 자른다. */
function pieces(from: number, to: number): { windowSec: number; now: number }[] {
  if (from >= to) return [];
  const end = Math.min(to, (Math.floor(from / USUAL_STEP_SEC) + 1) * USUAL_STEP_SEC);
  return [{ windowSec: end - from, now: end }, ...pieces(end, to)];
}

/** 규칙의 평소(readUsual)는 30분 구간에 맞춰 양 끝의 칸만 본다. 1시간이나 하루를 센 값은 걸친 칸마다 겹친 만큼 더해야 맞다. */
function usualOf(input: TrendInput, { name, kind }: MetricEntry, target: string, windowSec: number | null): number | null {
  const read = (span: { windowSec: number; now: number }) => readUsual(input.world, input.vocabulary, { metric: name, target }, span);
  const spans = kind === "count" && windowSec !== null ? pieces(input.now - windowSec, input.now) : [{ windowSec: windowSec ?? FIVE_MINUTES, now: input.now }];
  return spans.map(read).reduce<number | null>((total, usual) => (total === null || usual === "learning" ? null : total + usual.value), 0);
}

/** 하루 전 값과의 차이. 하루 전에 가장 가까운 앞의 칸을 쓰고, 그것이 한 칸보다 더 오래됐으면 모른다고 한다. */
function perDayOf(cells: Cell[], { name }: MetricEntry, current: number | null, step: number, now: number): number | null {
  if (current === null || !GROWING.includes(name)) return null;
  const sorted = cells.toSorted((a, b) => a.from + a.step - b.from - b.step);
  const upTo = (step >= DAY ? sorted.at(-1)!.from + step : now) - DAY;
  const before = sorted.findLast((cell) => cell.from + cell.step <= upTo);
  return before && upTo - before.from - before.step <= Math.max(before.step, HOUR) ? round(current - before.value) : null;
}

/**
 * 한 번도 받지 못한 지표와 예, 아니요인 지표는 추세가 없다(null).
 * isRead가 거짓이면 이 값을 주는 항목을 지금 읽지 못하는 것이다. 지난 칸은 그리되 지금 값은 모른다고 한다.
 * told: what an open problem of this place says about the same metric. The opened place says that number and that period, not one of its own.
 */
export function trendOf(input: TrendInput, name: string, target: string, isRead = true, told: Evidence | null = null): Trend | null {
  const entry = input.vocabulary.metrics.find((one) => one.name === name);
  if (!entry || entry.unit === "bool") return null;
  const series = seriesOf(input, entry, target);
  const cells = cellsOf(series, entry.kind, input.now);
  if (!cells.length) return null;
  const { step } = newestOf(cells);
  const { start, stepSec, values } = drawn(cells, entry, input.now);
  const now = currentOf(input, entry, target, step);
  const { value, windowSec } = isRead ? { ...now, windowSec: told?.windowSec ?? now.windowSec } : { ...now, value: null };
  const usual = usualOf(input, entry, target, windowSec);
  const isUsualTold = isRead && told?.compare?.label.key === "evidence.usual";
  const perDay = perDayOf(cells, entry, value, step, input.now);
  const show = (number: number | null) => (number === null ? null : paramOf(entry.unit, rounded(entry.unit, number)));
  return {
    metric: name, label: { key: `metric.${name}` }, current: isRead && told ? told.value : show(value), windowSec, usual: isUsualTold ? told!.compare!.value : show(usual),
    start: new Date(start * 1000).toISOString().replace(".000Z", "Z"), stepSec, values: values.map((one) => inShownUnit(entry.unit, one)), perDay: show(perDay), quality: series.at(-1)!.quality,
  };
}
