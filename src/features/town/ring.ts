// From the counted hour of a place to its ring: which ticks there are, how long they are, what failed and what was never read.
// The circle is an ordinary minute. The hour ends where a clock has its minute now, and an empty piece parts now from an hour ago.

import type { CountedHour } from "../../../docs/stage1/contracts/screen.ts";

const MINUTE = 60_000;
const [MINUTES, GAP] = [60, 4];
const TURN = Math.PI * 2;
/** What failed is shown from this share on. A single failure is an everyday thing, so it has to be at least half of its minute. */
const [FAILED_SHARE, FAILED_ALONE] = [0.05, 0.5];
/** A tick is at most this much longer or shorter than the circle. */
const BEND = 0.59;
/** The red piece of a tick is seen however small the share is. It is a sign here, not a measure. */
const LEAST_FAILED = 0.45;

export interface Tick {
  /** Start of the time it stands for */
  time: number;
  /** End of it, as an hour names what was read */
  until: number;
  /** none: read, and nobody came. count: somebody came. lost: not read, and never will be. */
  kind: "none" | "count" | "lost";
  /** Angles in radians, clockwise from the right */
  from: number;
  to: number;
  /** 1 on the circle */
  length: number;
  /** Share that failed, 0 where nothing failed or nobody knows */
  failed: number;
  /** 0 an hour ago, 1 now */
  age: number;
}

const average = (list: readonly number[]): number => (list.length === 0 ? 0 : list.reduce((sum, one) => sum + one, 0) / list.length);

/**
 * Few requests more or less are no news, so a rare tick is pulled towards the circle.
 * While the usual isn't learned, a minute is held against the others in which somebody came. Below one request there is no more or less.
 */
function lengthOf(count: number, usual: number): number {
  const calmer = 2 * Math.sqrt(usual);
  return 1 + Math.max(-BEND, Math.min(BEND, (count + calmer) / (usual + calmer) - 1));
}

/** What the ring stands for. With one value an hour that is the newest hour that was counted, which at a full hour is the second of the two. */
export function shownHour(hour: CountedHour): CountedHour {
  const step = hour.stepSec * 1000;
  if (step < MINUTES * MINUTE) return hour;
  const i = Math.max(0, hour.requests.findLastIndex((one) => one !== null));
  return { ...hour, start: new Date(Date.parse(hour.start) + i * step).toISOString(), requests: hour.requests.slice(i, i + 1), failed: hour.failed.slice(i, i + 1) };
}

/** isUnread: the place can't be read now. What is missing at its end is lost, not on its way. */
export function ticksOf(hour: CountedHour, isUnread: boolean): Tick[] {
  const { start, stepSec, requests: shown, failed, readTo, usualPerMinute, isAsUsual } = shownHour(hour);
  const [first, read] = [Date.parse(start), Date.parse(readTo)];
  const step = stepSec * 1000;
  const wide = step / MINUTE;
  const usual = Math.max(1, usualPerMinute === null || !isAsUsual ? average(shown.filter((one) => one !== null && one > 0) as number[]) : usualPerMinute * wide);
  const slot = TURN / (MINUTES + GAP);
  const zero = -TURN / 4 + (new Date(first).getMinutes() / MINUTES) * TURN + GAP * slot;
  return shown.flatMap((count, i): Tick[] => {
    const time = first + i * step;
    const until = time + step;
    if (count === null && until > read && !isUnread) return [];
    const broken = failed[i] ?? 0;
    const share = count && (broken > 1 ? broken / count > FAILED_SHARE : broken / count >= FAILED_ALONE) ? Math.min(1, broken / count) : 0;
    return [{
      time, until, kind: count === null ? "lost" : count === 0 ? "none" : "count",
      from: zero + i * wide * slot, to: zero + (i + 1) * wide * slot,
      length: count ? lengthOf(count, usual) : 1, failed: share, age: shown.length > 1 ? i / (shown.length - 1) : 1,
    }];
  });
}

const smooth = (from: number, to: number, x: number): number => {
  const t = Math.max(0, Math.min(1, (x - from) / (to - from)));
  return t * t * (3 - 2 * t);
};
/** Radii of a ring in the outer radius R: where its ticks begin, how long an ordinary one is, and the circle in their middle */
export function radiiOf(R: number): { inner: number; thick: number; middle: number } {
  const thick = R * (0.27 - 0.12 * smooth(18, 110, R));
  const middle = R - thick * 1.18;
  return { inner: middle - thick / 2, thick, middle };
}

const n = (value: number): string => (Math.round(value * 100) / 100).toString();
const point = (angle: number, r: number): string => `${n(Math.cos(angle) * r)} ${n(Math.sin(angle) * r)}`;

export interface TickShape { kind: "dot" | "line" | "band" | "hollow" | "failed"; d: string; width: number }

/** The shapes of one tick around the middle of its ring, seen from above */
export function shapesOf({ kind, from, to, length, failed }: Tick, R: number): TickShape[] {
  const { inner, thick } = radiiOf(R);
  const isWide = to - from > (1.5 * TURN) / (MINUTES + GAP);
  const minute = (inner * TURN) / (MINUTES + GAP);
  const width = Math.max(1.6, minute * 0.55);
  const middle = (from + to) / 2;
  const line = (a: number, b: number, as: TickShape["kind"], wide = width): TickShape => ({ kind: as, width: wide, d: `M${point(middle, a + wide / 2)}L${point(middle, Math.max(b - wide / 2, a + wide / 2 + 0.01))}` });
  // Air between two ticks, as an angle
  const air = isWide ? 0.9 / R + 0.02 : (to - from) * 0.24;
  const [left, right] = [from + air, to - air];
  const large = right - left > Math.PI ? 1 : 0;
  const band = (a: number, b: number, as: TickShape["kind"]): TickShape =>
    ({ kind: as, width: 0, d: `M${point(left, a)}A${n(a)} ${n(a)} 0 ${large} 1 ${point(right, a)}L${point(right, b)}A${n(b)} ${n(b)} 0 ${large} 0 ${point(left, b)}Z` });
  const draw = isWide ? band : line;
  if (kind === "none") return [{ kind: "dot", width: Math.max(2, width), d: `M${point(middle, inner + width / 2)}h.01` }];
  if (kind === "lost") return [band(inner + 0.5, inner + thick - 0.5, "hollow")];
  if (failed === 0) return [draw(inner, inner + thick * length, isWide ? "band" : "line")];
  // What failed breaks out of the circle.
  const top = inner + thick * 1.6;
  const cut = top - thick * Math.max(LEAST_FAILED, failed);
  const rest = failed > 0.98 ? [] : [draw(inner, Math.max(inner + thick * 0.2, Math.min(cut - thick * 0.15, inner + thick * 0.7)), isWide ? "band" : "line")];
  return [...rest, isWide ? { ...band(cut, top, "failed") } : line(cut, top, "failed", width * 1.35)];
}
