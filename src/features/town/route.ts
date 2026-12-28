// How a road runs from one place to the next: only level and upright pieces, never across a place.

import type { Point } from "../flow/geometry.ts";
import { PLAZA, ROAD } from "./path.ts";
import type { Spot } from "./plan.ts";

/** What the roads of one map have in common */
export interface Streets {
  R: number;
  /** x of the upright street in front of Supabase */
  fork: number;
  /** y of the level street behind Vercel. On the main road itself where nothing is in its way. */
  lane: number;
  /** y of the main road */
  base: number;
  /** x of the way down to the database */
  end: number;
  /** From one row to the next */
  row: number;
}

export interface Routed {
  /** Middle of the road, from place to place */
  line: Point[];
  /** The piece that no other road uses. Only it takes the colour of trouble. */
  own: Point[];
  /** Where its sign may stand, free of plates and crossings. Null where it has no piece of its own that can be seen. */
  sign: readonly [Point, Point] | null;
  isOnStreet: boolean;
}

const isSame = ([ax, ay]: Point, [bx, by]: Point): boolean => Math.abs(ax - bx) < 0.5 && Math.abs(ay - by) < 0.5;
/** Without points that say nothing: twice the same, or in the middle of a straight piece */
function tidy(line: readonly Point[]): Point[] {
  const apart = line.filter((point, i) => i === 0 || !isSame(point, line[i - 1]!));
  return apart.filter(([x, y], i) => {
    const [before, after] = [apart[i - 1], apart[i + 1]];
    return !before || !after || !((before[0] === x && after[0] === x) || (before[1] === y && after[1] === y));
  });
}

export function route(from: Spot, to: Spot, spots: readonly Spot[], { R, fork, lane, base, end, row }: Streets): Routed {
  const [a, b]: [Point, Point] = [[from.x, from.y], [to.x, to.y]];
  const [edge, half] = [PLAZA * R, (ROAD * R) / 2];
  const isBetween = spots.some(({ x, y, id }) => y === base && id !== from.id && id !== to.id && x > Math.min(from.x, to.x) && x < Math.max(from.x, to.x));
  if (from.y === base && to.y === base && !isBetween) {
    const crosses = from.x < fork && to.x > fork;
    // Where the street is the main road, the piece behind the fork is the own one. Otherwise the sign stands before the street comes down.
    if (crosses && lane === base) return { line: [a, b], own: [[fork, base], b], sign: [[fork + half, base], [to.x - edge, base]], isOnStreet: true };
    return { line: [a, b], own: [a, b], sign: [[from.x + edge, base], [crosses ? fork - half : to.x - edge, base]], isOnStreet: false };
  }
  if (to.kind === "supabase.database" && from.x > fork && from.y !== base) {
    const line = tidy([a, [end, from.y], b]);
    return { line, own: [a, [end, from.y]], sign: [[from.x + edge, from.y], [end - half, from.y]], isOnStreet: false };
  }
  const isFromStreet = from.y === base && from.x < fork;
  const out: Point[] = isFromStreet ? [a, [from.x, lane], [fork, lane]] : [a, [fork, from.y]];
  const line = tidy([...out, [fork, to.y], b]);
  // A riser from the server functions stands behind them, and what comes from a row shares the street.
  const isUsers = from.kind === "client";
  if (to.y === base) return { line, own: isUsers ? [[fork, lane + half], [fork, base], b] : [], sign: isUsers ? [[fork, lane + half], [fork, base - half]] : null, isOnStreet: isFromStreet };
  const side = to.x < fork ? -1 : 1;
  const own: Point[] = [[fork + side * half, to.y], b];
  if (!isUsers) return { line, own, sign: null, isOnStreet: isFromStreet };
  // Beside the street itself there is only the short piece to the place. Further up its own upright piece begins at the row below.
  const isNext = Math.abs(to.y - lane) < 0.5;
  return { line, own, sign: isNext ? [[fork + side * half, to.y], [to.x - side * edge, to.y]] : [[fork, to.y + half + 0.1 * R], [fork, to.y + row - half]], isOnStreet: isFromStreet };
}
