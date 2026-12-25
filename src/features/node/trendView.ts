// One trend, ready to be drawn and put in words. A step that could not be read never becomes 0, and every scale starts at 0.

import type { MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { Trend } from "../../../docs/stage1/contracts/screen.ts";

const SECOND = 1000;
const FIVE_MINUTES = 300;
const HOUR = 3600;
const DAY = 86400;

export type NumberParam = Extract<MessageParam, { value: number }>;

export interface TrendView {
  /** What is counted is drawn as bars, what is measured as a line. */
  shape: "bars" | "line";
  /** Top of the scale. Always 100 % for a share. */
  top: number;
  /** The usual value of one step. That of an hour would be false on bars of a minute. */
  usual: number | null;
  low: number | null;
  high: number | null;
  from: number;
  to: number;
  /** End of the last step that was read. Null if none was. */
  readUntil: number | null;
  /** Read only a few times a day: it says when, and never "now". */
  isSlow: boolean;
  /** Not read up to now */
  isCut: boolean;
  hasGap: boolean;
  /** The value of a step in the unit of `current` */
  paramOf: (value: number) => NumberParam;
}

/** Without any value the unit follows from the name of the metric. A test compares this rule with vocabulary.json. */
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

/** Within a day the axis shows times, beyond it how many days ago. */
export const isWithinDay = ({ from, to }: TrendView): boolean => to - from <= (DAY + HOUR) * SECOND;

export type Growth = { way: "up" | "down"; by: NumberParam } | { way: "flat" };

export function growthOf(perDay: MessageParam | null, show: (param: MessageParam) => string): Growth | null {
  if (perDay === null || typeof perDay.value !== "number") return null;
  const by = { ...perDay, value: Math.abs(perDay.value) } as NumberParam;
  // Otherwise it would say "up 0 MB".
  if (show(by) === show({ ...by, value: 0 } as NumberParam)) return { way: "flat" };
  return { way: perDay.value > 0 ? "up" : "down", by };
}
