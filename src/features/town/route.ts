// How a road runs from one place to the next: only level and upright pieces, never across a place.

import type { Point } from "../flow/geometry.ts";
import { FLAT, PLAZA, ROAD, TALL } from "./path.ts";
import type { Spot } from "./plan.ts";

const EDGE = "supabase.edge_functions";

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

type Piece = readonly [Point, Point];

export interface Routed {
  /** Middle of the road, from place to place */
  line: Point[];
  /** The piece that belongs to who sends on it. Only it takes the colour of trouble: what others use too would blame them. */
  own: Point[];
  /** Where its sign stands on that piece, free of plates and crossings */
  sign: Piece;
  /** Its sign stands far from where it leads, so its label says where that is. */
  isFar: boolean;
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

/** It stands in the row at the street. */
const isNext = ({ y }: Spot, lane: number): boolean => Math.abs(y - lane) < 0.5;

/**
 * Each sender has pieces of its own: the server functions the way up behind them, the edge functions the one beside them,
 * the users the last one before a place. What a sender sends to several places leaves on one piece.
 */
export function route(from: Spot, to: Spot, spots: readonly Spot[], { R, fork, lane, base, end, row }: Streets): Routed {
  const [a, b]: [Point, Point] = [[from.x, from.y], [to.x, to.y]];
  const [edge, half] = [PLAZA * R, (ROAD * R) / 2];
  const near = { isFar: false, isOnStreet: false };
  const isBetween = spots.some(({ x, y, id }) => y === base && id !== from.id && id !== to.id && x > Math.min(from.x, to.x) && x < Math.max(from.x, to.x));
  if (from.y === base && to.y === base && !isBetween) {
    const crosses = from.x < fork && to.x > fork;
    // Where the street is the main road, the piece behind the fork is the own one. Otherwise it ends where the street comes down.
    if (crosses && lane === base) return { line: [a, b], own: [[fork, base], b], sign: [[fork + half, base], [to.x - edge, base]], isFar: false, isOnStreet: true };
    const stop = crosses ? fork - half : to.x - edge;
    return { ...near, line: [a, b], own: [a, crosses ? [stop, base] : b], sign: [[from.x + edge, base], [stop, base]] };
  }
  if (to.kind === "supabase.database" && from.x > fork && from.y !== base) {
    return { ...near, line: tidy([a, [end, from.y], b]), own: [a, [end, from.y]], sign: [[from.x + edge, from.y], [end - half, from.y]] };
  }
  const isFromStreet = from.y === base && from.x < fork;
  const out: Point[] = isFromStreet ? [a, [from.x, lane], [fork, lane]] : [a, [fork, from.y]];
  const line = tidy([...out, [fork, to.y], b]);
  if (from.kind !== "client") {
    // Upwards behind the thing itself, so the sign stands above it.
    if (isFromStreet) return { line, own: [a, [from.x, lane + half * FLAT]], sign: [[from.x, base - TALL * R], [from.x, lane + half * FLAT]], isFar: true, isOnStreet: true };
    const side = from.x < fork ? -1 : 1;
    const [plate, street] = [from.x - side * edge, fork + side * half];
    // Beside the street the users come in on the same piece. They keep the half at the street.
    const stop = isNext(from, lane) ? (plate + street) / 2 : street;
    return { line, own: [a, [stop, from.y]], sign: [[plate, from.y], [stop, from.y]], isFar: true, isOnStreet: false };
  }
  if (to.y === base) return { line, own: [[fork, lane + half * FLAT], [fork, base - half * FLAT]], sign: [[fork, lane + half * FLAT], [fork, base - half * FLAT]], isFar: false, isOnStreet: isFromStreet };
  const side = to.x < fork ? -1 : 1;
  const [street, plate] = [fork + side * half, to.x - side * edge];
  if (to.kind !== EDGE) return { line, own: [[street, to.y], b], sign: [[street, to.y], [plate, to.y]], isFar: false, isOnStreet: isFromStreet };
  if (isNext(to, lane)) {
    const stop = (street + plate) / 2;
    return { line, own: [[street, to.y], [stop, to.y]], sign: [[street, to.y], [stop, to.y]], isFar: false, isOnStreet: isFromStreet };
  }
  const up: Piece = [[fork, to.y + half * FLAT], [fork, to.y + row - half * FLAT]];
  return { line, own: [...up], sign: up, isFar: true, isOnStreet: isFromStreet };
}

export interface Mark { piece: Piece; /** The road that its sign and its colour speak of, and that it opens */ id: string; /** All roads that leave on this piece, the heaviest first */ ids: string[] }

/** One sign stands on each piece. It speaks of the road that weighs most. */
export function marksOf(roads: readonly (Routed & { id: string })[], weightOf: (id: string) => number): Mark[] {
  const middle = ({ sign: [[ax, ay], [bx, by]] }: Routed): string => `${Math.round(ax + bx)} ${Math.round(ay + by)}`;
  return [...Map.groupBy(roads, middle).values()].map((group) => {
    const ids = group.map(({ id }) => id).toSorted((one, other) => weightOf(other) - weightOf(one));
    return { piece: group[0]!.sign, id: ids[0]!, ids };
  });
}
