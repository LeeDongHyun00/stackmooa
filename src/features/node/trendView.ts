// 추세 하나를 그림과 말로 옮길 준비. 못 읽은 칸은 0으로 바꾸지 않고, 눈금은 늘 0에서 시작한다.

import type { MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { Trend } from "../../../docs/stage1/contracts/screen.ts";

const SECOND = 1000;
const FIVE_MINUTES = 300;
const HOUR = 3600;
const DAY = 86400;

export type NumberParam = Extract<MessageParam, { value: number }>;

export interface TrendView {
  /** 센 값은 막대로, 잰 값은 선으로 그린다. */
  shape: "bars" | "line";
  /** 눈금의 꼭대기. 비율은 늘 100%다. */
  top: number;
  /** 한 칸에 해당하는 평소. 1시간을 센 평소를 1분 막대에 그대로 그으면 거짓이 된다. */
  usual: number | null;
  low: number | null;
  high: number | null;
  from: number;
  to: number;
  /** 마지막으로 읽은 칸의 끝. 한 칸도 못 읽었으면 null */
  readUntil: number | null;
  /** 하루에 몇 번만 읽는 값. "지금"이라고 말하지 않고 읽은 때를 적는다. */
  isSlow: boolean;
  /** 지금까지 읽지 못하고 끊겼다. */
  isCut: boolean;
  hasGap: boolean;
  /** 칸의 값을 current와 같은 단위로 적는다. */
  paramOf: (value: number) => NumberParam;
}

/** 지금 값과 평소가 모두 없으면 단위를 지표의 이름으로 안다. 이름의 규칙은 vocabulary.json과 견줘 시험한다. */
export function unitOf({ metric, current, usual, perDay }: Pick<Trend, "metric" | "current" | "usual" | "perDay">): NumberParam["type"] {
  const known = [current, usual, perDay].find((one) => one !== null && typeof one.value === "number");
  if (known) return known.type as NumberParam["type"];
  if (metric.endsWith("_ms")) return "ms";
  if (metric.endsWith("_ratio")) return "percent";
  if (metric.endsWith("_bytes")) return "bytes";
  if (metric.endsWith("days_left")) return "days";
  if (metric.endsWith("_hours")) return "duration";
  return "count";
}

export function viewOf(trend: Trend): TrendView {
  const { values, stepSec, windowSec } = trend;
  const type = unitOf(trend);
  const read = values.filter((one) => one !== null);
  const isSum = type === "count" && windowSec !== null;
  const usualValue = typeof trend.usual?.value === "number" ? trend.usual.value : null;
  const usual = usualValue === null ? null : usualValue * (isSum ? stepSec / windowSec : 1);
  const from = Date.parse(trend.start);
  const last = values.findLastIndex((one) => one !== null);
  const highest = Math.max(0, ...read, usual ?? 0);
  return {
    shape: isSum ? "bars" : "line",
    top: type === "percent" ? Math.max(1, highest) : highest || 1,
    usual,
    low: read.length ? Math.min(...read) : null,
    high: read.length ? Math.max(...read) : null,
    from,
    to: from + values.length * stepSec * SECOND,
    readUntil: last < 0 ? null : from + (last + 1) * stepSec * SECOND,
    isSlow: stepSec > FIVE_MINUTES,
    isCut: last < values.length - 1,
    hasGap: read.length < values.length,
    paramOf: (value) => ({ type, value }) as NumberParam,
  };
}

/** 가로축의 끝은 하루 안이면 시각으로, 그보다 길면 며칠 전인지로 적는다. */
export const isWithinDay = ({ from, to }: TrendView): boolean => to - from <= (DAY + HOUR) * SECOND;

export type Growth = { way: "up" | "down"; by: NumberParam } | { way: "flat" };

export function growthOf(perDay: MessageParam | null, show: (param: MessageParam) => string): Growth | null {
  if (perDay === null || typeof perDay.value !== "number") return null;
  const by = { ...perDay, value: Math.abs(perDay.value) } as NumberParam;
  // 1MB보다 적게 늘면 "0MB 늘었어요"가 된다.
  if (show(by) === show({ ...by, value: 0 } as NumberParam)) return { way: "flat" };
  return { way: perDay.value > 0 ? "up" : "down", by };
}
