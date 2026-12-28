// Where everything on the map stands. Pure: places, roads and the room in, positions in CSS pixels out.
// 1. The users, then Vercel, then Data API and database stand on the main road along the bottom.
// 2. Who asks at Supabase from further left joins one street. It passes behind Vercel and forks in front of Supabase.
// 3. Behind the fork up to three other places stand in rows, right of the street, and lead down to the database. More stand left of it.
// 4. Things are as large as the room and the words at the top left allow.

import { inkWidth, type Point } from "../flow/geometry.ts";
import { FLAT, PLAZA, ROAD, TALL } from "./path.ts";
import { route, type Routed, type Streets } from "./route.ts";

/** Lengths are in radii of a ring where they are not said to be pixels. */
const [LEAST, MOST] = [40, 86];
/** From one place on the main road to the next, and where the street comes down between them */
const [STEP, STEP_FORK, STEP_FORK_LEVEL] = [3.25, 4.3, 4.7];
/** From a place left of the street to where the words may reach */
const WING = 1.4;
const [FORK, FORK_LEVEL, COLUMN, LAST] = [1.78, 2.3, 2.45, 2.2];
/** Three rows at most right of the street */
const ROWS = 3;
/** In pixels: letters of a name and its second line, its mark, and the name of a provider */
export const NAME_SIZE = 16;
const [NAME, SECOND_LINE, MARK, FIELD_NAME] = [30, 20, 34, 30];
const [SIDE, SIDE_LEAST, GAP] = [14, 80, 8];

const BOTTOM = ["client", "vercel.site", "vercel.functions", "supabase.data_api", "supabase.database"];
const BACK = new Set(BOTTOM.slice(3));
const UPPER = ["supabase.auth", "supabase.storage", "supabase.realtime", "supabase.edge_functions"];
const EDGE = "supabase.edge_functions";

export interface TownPlace { id: string; kind: string; groupId: string | null; name: string }
export interface TownRoad { id: string; from: string; to: string }
export interface TownContent { places: readonly TownPlace[]; roads: readonly TownRoad[]; groups: readonly { id: string; name: string }[] }
/** words: how far to the right and down the words at the top left reach */
export interface Room { width: number; height: number; words: { width: number; height: number } }

export interface Spot extends TownPlace { x: number; y: number; /** Widest a line of its name may be */ nameWidth: number; nameHeight: number }
export interface Field { id: string; name: string; left: number; right: number; top: number; bottom: number; /** Ground of the places left of the street. It ends above it. */ wing: { left: number; bottom: number } | null }
export interface TownPlan {
  R: number;
  spots: Spot[];
  roads: (TownRoad & Routed)[];
  /** The piece that several roads of the users share */
  shared: readonly [Point, Point] | null;
  fields: Field[];
  /** False where even the smallest things have no room */
  fits: boolean;
  /** How far the words may reach to the right */
  wordsRight: number;
}

const byKind = (order: readonly string[]) => (one: TownPlace, other: TownPlace): number => {
  const rank = ({ kind }: TownPlace): number => (order.includes(kind) ? order.indexOf(kind) : order.length);
  return rank(one) - rank(other);
};

interface Cast { main: TownPlace[]; right: TownPlace[]; left: TownPlace[]; /** Index of the first place at Supabase on the main road */ firstBack: number; hasStreet: boolean; /** Without Vercel nothing is in the way: the street is the main road itself. */ isLevel: boolean }

/** Who stands in which row, before anything is measured */
function castOf({ places, roads }: TownContent): Cast {
  const main = places.filter(({ kind }) => BOTTOM.includes(kind)).toSorted(byKind(BOTTOM));
  const kindOf = new Map(places.map(({ id, kind }) => [id, kind]));
  // Functions that ask the Data API stand lowest: from there it is one bend to it.
  const isAsking = roads.some(({ from, to }) => kindOf.get(from) === EDGE && kindOf.get(to) === "supabase.data_api");
  const upper = places.filter(({ kind }) => !BOTTOM.includes(kind)).toSorted(byKind(isAsking ? [EDGE, ...UPPER.slice(0, -1)] : UPPER));
  const isFull = upper.length > ROWS;
  const standsLeft = (one: TownPlace, i: number): boolean => isFull && (upper.some(({ kind }) => kind === EDGE) && upper.length === ROWS + 1 ? one.kind === EDGE : i >= ROWS);
  const firstBack = main.findIndex(({ kind }) => BACK.has(kind));
  const orderOf = new Map(main.map(({ id }, i) => [id, i]));
  const hasStreet = roads.some(({ from, to }) => {
    const [a, b] = [orderOf.get(from), orderOf.get(to)];
    return a !== undefined && a < firstBack && (b === undefined || b - a > 1);
  });
  return { main, right: upper.filter((one, i) => !standsLeft(one, i)), left: upper.filter(standsLeft), firstBack, hasStreet, isLevel: firstBack <= 1 };
}

interface Measured { steps: number[]; side: number; base: number; row: number; fits: boolean }

const isLong = (name: string, width: number): boolean => inkWidth(name, NAME_SIZE) > width - MARK;
/** A row of the column is as wide as the free ground between the street and the way down to the database. */
const columnName = (R: number): number => 2 * (LAST - ROAD / 2) * R - GAP;
/** Left of the street a name stands beside the words. */
const wingName = (R: number): number => 2 * WING * R;

function measure(cast: Cast, { width, height, words }: Room, R: number): Measured {
  const free = words.height;
  const { main, right, left, firstBack, hasStreet, isLevel } = cast;
  const rows = Math.max(right.length, left.length > 0 ? left.length + 1 : 0);
  const need = main.slice(1).map((_, i) => (i + 1 !== firstBack || !hasStreet ? STEP : isLevel ? STEP_FORK_LEVEL : STEP_FORK) * R);
  const side = Math.max(PLAZA * R + SIDE, SIDE_LEAST);
  const spare = width - 2 * side - need.reduce((sum, one) => sum + one, 0);
  // Without Vercel the words stand above the way to the fork, so most of the air goes there.
  const shares = need.map((_, i) => (i + 1 === firstBack && hasStreet && isLevel ? 3 : 1));
  const all = shares.reduce((sum, one) => sum + one, 0);
  const steps = need.map((one, i) => one + (Math.max(0, spare) * shares[i]!) / all);
  const lines = (names: readonly TownPlace[], room: number): number => NAME + (names.some(({ name }) => isLong(name, room)) ? SECOND_LINE : 0);
  const nameRoom = Math.min(2 * side, ...steps) - GAP;
  const base = height - R * PLAZA * FLAT - lines(main, nameRoom) - 4;
  // A name stands between two rows. Below the lowest place left of the street there is only the street. A street without a row above it only has to clear the things in front of it.
  const least = rows > 0 ? (PLAZA * FLAT + TALL) * R + Math.max(lines(right, columnName(R)), lines(left.slice(1), wingName(R))) : (TALL + ROAD * FLAT) * R + FIELD_NAME;
  const top = rows > 0 ? (base - TALL * R - 10) / rows : base - ROAD * R;
  const row = Math.min(Math.max(2.45 * R, least), top, isLevel ? Infinity : Math.max(least, base - free - 0.3 * R - 14));
  const isLane = hasStreet && !isLevel;
  const clear = isLane ? base - row - 0.3 * R : base - TALL * R - FIELD_NAME;
  const fits = spare >= 0 && ((rows === 0 && !isLane) || row >= least) && clear >= free + 8;
  return { steps, side, base, row, fits };
}

function fieldsOf({ groups }: TownContent, spots: readonly Spot[], cast: Cast, { width, height }: Room, R: number, { fork, lane, base }: Streets): Field[] {
  const bottom = height - 6;
  const roof = base - TALL * R - FIELD_NAME;
  return groups.flatMap(({ id, name }): Field[] => {
    const own = spots.filter((one) => one.groupId === id);
    if (own.length === 0) return [];
    const xs = own.map(({ x }) => x);
    if (!own.some(({ kind }) => kind.startsWith("supabase."))) {
      return [{ id, name, left: Math.min(...xs) - 1.34 * R, right: Math.min(width - 8, Math.max(...xs) + 1.34 * R), top: Math.max(roof, cast.hasStreet ? lane + 0.25 * R + 8 : 0), bottom, wing: null }];
    }
    const hasRows = cast.right.length + cast.left.length > 0;
    const top = hasRows ? 2 : Math.max(2, Math.min(roof, cast.hasStreet && !cast.isLevel ? lane - 0.25 * R - FIELD_NAME : roof));
    const wing = cast.left.length > 0 ? { left: Math.min(...xs) - 1.37 * R, bottom: lane - 0.25 * R - 12 } : null;
    return [{ id, name, left: (cast.hasStreet ? fork : Math.min(...xs) - 0.92 * R) - 0.42 * R, right: width - 8, top, bottom, wing }];
  });
}

/** The words always get this much, so that a sentence isn't cut on a map with few places. */
const WORDS = 400;
const [WORDS_SHARE, WORDS_MOST] = [0.42, 0.66];

/** The width that the map leaves for the words, before anyone knows how tall they are */
export const wordsRoom = (content: TownContent, width: number, height: number): number =>
  planOf(content, { width, height, words: { width: Math.min(WORDS, width * WORDS_SHARE), height: 0 } }).wordsRight;

export function planOf(content: TownContent, room: Room): TownPlan {
  const cast = castOf(content);
  for (let R = MOST; R > LEAST; R--) {
    const plan = planAt(content, cast, room, R);
    if (plan.fits) return plan;
  }
  return planAt(content, cast, room, LEAST);
}

function planAt(content: TownContent, cast: Cast, room: Room, R: number): TownPlan {
  const { steps, side, base, row, fits } = measure(cast, room, R);
  const { main, right, left, firstBack, isLevel, hasStreet } = cast;
  const mainX = main.map((_, i) => side + steps.slice(0, i).reduce((sum, one) => sum + one, 0));
  const xOf = (kind: string): number | undefined => mainX[main.findIndex((one) => one.kind === kind)];
  const end = xOf("supabase.database") ?? room.width - side;
  const back = xOf("supabase.data_api") ?? end - STEP * R;
  // Without Supabase nothing forks.
  const fork = firstBack < 0 ? Infinity : back - (isLevel ? FORK_LEVEL : FORK) * R;
  const column = Math.min(fork + COLUMN * R, end - LAST * R);
  const spotOf = (one: TownPlace, x: number, y: number, nameWidth: number): Spot => ({ ...one, x, y, nameWidth, nameHeight: NAME + (isLong(one.name, nameWidth) ? SECOND_LINE : 0) });
  const nameRoom = Math.min(2 * side, ...steps) - GAP;
  const spots = [
    ...main.map((one, i) => spotOf(one, mainX[i]!, base, nameRoom)),
    ...right.map((one, i) => spotOf(one, column, base - (i + 1) * row, columnName(R))),
    ...left.map((one, i) => spotOf(one, fork - 2.35 * R, base - (i + 2) * row, wingName(R))),
  ];
  const streets: Streets = { R, fork, lane: isLevel ? base : base - row, base, end, row };
  const byId = new Map(spots.map((one) => [one.id, one]));
  const roads = content.roads.flatMap((one) => {
    const [from, to] = [byId.get(one.from), byId.get(one.to)];
    return from && to ? [{ ...one, ...route(from, to, spots, streets) }] : [];
  });
  const users = main.find(({ kind }) => kind === "client");
  const sharing = roads.filter(({ from, isOnStreet }) => from === users?.id && isOnStreet);
  const half = (ROAD * R) / 2;
  const start = isLevel ? PLAZA * R : half;
  const shared: TownPlan["shared"] = hasStreet && sharing.length > 1 ? [[side + start, streets.lane], [fork - half, streets.lane]] : null;
  const edge = left.length > 0 ? fork - 2.35 * R : right.length > 0 || (hasStreet && !isLevel) ? fork : room.width;
  const wordsRight = Math.min(edge - WING * R, room.width * WORDS_MOST);
  return { R, spots, roads, shared, fields: fieldsOf(content, spots, cast, room, R, streets), fits: fits && wordsRight >= room.words.width - 1, wordsRight };
}
