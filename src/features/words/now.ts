// The one number of a problem, large, with what it was before and how the hour ran. Knows nothing about looks.

import type { CountedHour, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import type { ProblemContent } from "../lead/answer.ts";

/** One cell of the hour. unsure: the requests were read, but not how many of them failed. lost: it was not read. later: not read yet. */
export interface HourBar { kind: "read" | "unsure" | "lost" | "later"; requests: number; failed: number }

export interface NowContent {
  value: string;
  /** What is counted, and over how long */
  label: string;
  counts: string | null;
  before: string | null;
  /** Null where the requests of the place are not counted, or none of the failures lies in this hour. */
  bars: HourBar[] | null;
}

/** With fewer cells there is no course to see. */
const LEAST_CELLS = 12;

export function barsOf({ start, stepSec, requests, failed, readTo }: CountedHour, isUnread: boolean): HourBar[] {
  const first = Date.parse(start);
  const read = Date.parse(readTo);
  return requests.map((count, i): HourBar => {
    const broken = failed[i] ?? null;
    // Where nobody came, nothing can have failed.
    if (count !== null) return { kind: broken === null && count > 0 ? "unsure" : "read", requests: count, failed: Math.min(count, broken ?? 0) };
    const isLater = first + (i + 1) * stepSec * 1000 > read && !isUnread;
    return { kind: isLater ? "later" : "lost", requests: 0, failed: 0 };
  });
}

function hourOf({ glance: { hours, unread } }: HomeSnapshot, { finding }: ProblemContent): HourBar[] | null {
  const [place] = finding.targets;
  const hour = hours.find((one) => one.place === place);
  if (!hour || hour.requests.length < LEAST_CELLS || finding.evidence[0]?.label.key !== "evidence.error_ratio") return null;
  const bars = barsOf(hour, unread.some((one) => one.place === place));
  return bars.some((one) => one.failed > 0) ? bars : null;
}

/** A number that can be held against something. A state or a mere sum is a row like the others. */
export function nowOf(snapshot: HomeSnapshot, problem: ProblemContent): NowContent | null {
  const { number, finding } = problem;
  if (!number || finding.question || (!number.compare && !number.counts)) return null;
  const { value, label, counts, compare } = number;
  return { value, label, counts, before: compare && `${compare.label} ${compare.value}`, bars: hourOf(snapshot, problem) };
}
