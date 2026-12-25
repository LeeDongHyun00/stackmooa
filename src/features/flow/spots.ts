// Where the sign of a road stands: in the middle of the longest straight piece that belongs to this road alone.

import { angleAt, at, type Box, grown, type Point, reachOf, STEP } from "./geometry.ts";
import type { MapRoad, PlacedPlace } from "./layout.ts";

export interface SignSpot { x: number; y: number; angle: number; /** Length of the sign */ length: number; /** Length of the free piece it stands on */ room: number }
export interface Line extends MapRoad { points: Point[] }
interface World { places: readonly PlacedPlace[]; roads: readonly Line[]; r: number; roadWidth: number }

const FLATNESS = 0.5;
const STRAIGHT = 0.05;
export const LEVEL = 0.1;
/** Shorter than this a loop can no longer be read as one. */
const LEAST_PIECE = 30;
const LEAST_SIGN = 30;

const isOnPlate = ([x, y]: Point, { places, r }: World): boolean => places.some((one) => Math.hypot(x - one.x, (y - one.y) / FLATNESS) < r + 3);

/** For every road: which of its points belong to it alone and lie on no plate */
export function ownPoints(world: World): Map<string, boolean[]> {
  const near = world.roadWidth * 0.9;
  const all = world.roads.map(({ points }) => ({ points, reach: grown(reachOf(points), near) }));
  const isOnRoad = ([x, y]: Point, { points, reach }: { points: Point[]; reach: Box }): boolean =>
    x > reach.left && x < reach.right && y > reach.top && y < reach.bottom && points.some(([a, b]) => (x - a) ** 2 + (y - b) ** 2 < near ** 2);
  return new Map(world.roads.map(({ id, points }, own) => [id, points.map((point) => !isOnPlate(point, world) && !all.some((other, i) => i !== own && isOnRoad(point, other)))]));
}

interface Piece { from: number; to: number; length: number }

/** Runs of points for which `isIn` holds. A run ends where `isSame` says that it has turned. */
function pieces(count: number, isIn: (index: number) => boolean, isSame: (start: number, index: number) => boolean): Piece[] {
  const found: Piece[] = [];
  for (let from = 0; from < count;) {
    let to = from;
    while (to < count && isIn(to) && isSame(from, to)) to++;
    if (to > from) found.push({ from, to: to - 1, length: (to - 1 - from) * STEP });
    from = Math.max(to, from + 1);
  }
  return found;
}

const longest = (list: Piece[], scoreOf: (piece: Piece) => number): Piece | undefined => list.toSorted((a, b) => scoreOf(b) - scoreOf(a))[0];
const signLength = (roadWidth: number): number => Math.max(34, Math.min(58, roadWidth * 2.35));

function spotOn(points: readonly Point[], isFree: boolean[], roadWidth: number): SignSpot | null {
  const wide = signLength(roadWidth);
  const straight = pieces(points.length, (i) => isFree[i] === true, (start, i) => Math.abs(angleAt(points, i) - angleAt(points, start)) < STRAIGHT);
  const best = longest(straight, ({ from, length }) => Math.min(length, wide + 40) + (Math.abs(angleAt(points, from)) < LEVEL ? 30 : 0));
  // No straight piece is long enough: the longest piece of its own, bent as it is.
  const piece = best && best.length >= LEAST_PIECE ? best : longest([...pieces(points.length, (i) => isFree[i] === true, () => true), ...(best ? [best] : [])], ({ length }) => length);
  if (!piece) return null;
  const middle = Math.round((piece.from + piece.to) / 2);
  const [x, y] = at(points, middle);
  return { x, y, angle: angleAt(points, middle), room: piece.length, length: Math.max(LEAST_SIGN, Math.min(wide, piece.length - 6)) };
}

/** A road always has a sign. If nothing of it is free, the sign stands in its middle. */
export function signSpot(line: Line, own: boolean[], world: World): SignSpot | null {
  return spotOn(line.points, own, world.roadWidth) ?? spotOn(line.points, line.points.map((one) => !isOnPlate(one, world)), world.roadWidth);
}

/** The long piece that all roads of the users share before they fork. Null if there is none. */
export function sharedSpot(roads: readonly Line[], first: string, world: World): SignSpot | null {
  const sharing = roads.filter((one) => one.from === first);
  const spots = sharing.flatMap((line) => {
    const others = sharing.filter((other) => other.id !== line.id);
    const isShared = line.points.map((point) => !isOnPlate(point, world) && others.some((other) => other.points.some(([a, b]) => Math.hypot(point[0] - a, point[1] - b) < 2)));
    const spot = spotOn(line.points, isShared, world.roadWidth);
    return spot && spot.room >= 2 * signLength(world.roadWidth) ? [spot] : [];
  });
  return spots.toSorted((a, b) => b.room - a.room)[0] ?? null;
}
