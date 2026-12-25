// Where everything on the map stands. Pure: places, roads and the size of the stage in, positions in CSS pixels out.
// One grammar: level pieces, one slope, one bend. The longest chain from the users to the database is a straight line.
// Everything else at the provider of the database hangs below it, behind one door.

import { at, type Box, inkWidth, type Point, rounded } from "./geometry.ts";
import { type LabelLine, type PlacedLabel, placeLabels } from "./labels.ts";
import { ownPoints, type SignSpot, signSpot, sharedSpot } from "./spots.ts";

/** Plates are seen from 30 degrees: half as deep as wide. */
export const FLAT = 0.5;
/** Radius of a plate. `u` below is one unit in pixels. */
const PLATE = 1.15;
/** How far a thing reaches above and below the middle of its plate, in units */
export const UP = 1.8;
const DOWN = 0.68;
const ROAD = 24;
const BEND = 52;
/** Pixels between two plates. Below LEAST_U a thing can no longer be read, so the gap gives way. */
const GAP = 80;
/** Free above and below everything */
const EDGE = 12;
const LEAST_U = 26;
const TIGHT_FROM = 1130;
/** Height kept free for a name, for what stands above a road, and around things */
const NAME = 28;
const LABEL = 34;
const PAD = 20;
/** Between two rows that take turns. A name and the words of the next road stand in it. Where things would get too small, less is enough. */
const TURNING_GAPS = [36, 30] as const;
/** Below this a thing is too small to give it up for more air. */
const SMALL_U = 25;
/** The rows below the first one of the left column begin where the road has come down. */
const LOWER_LEFT = 20;
const FIELD_PAD = 10;
const FIELD_GAP = 10;

const KINDS = ["client", "vercel.site", "vercel.functions", "supabase.data_api", "supabase.edge_functions", "supabase.auth", "supabase.storage", "supabase.realtime", "supabase.database"];
const CLIENT = "client";
const DATABASE = "supabase.database";

export interface MapPlace { id: string; kind: string; groupId: string | null; name: string }
export interface MapRoad { id: string; from: string; to: string; label: readonly LabelLine[] }
export interface MapGroup { id: string; name: string }
export interface MapContent { places: readonly MapPlace[]; roads: readonly MapRoad[]; groups: readonly MapGroup[] }
export interface Fonts { name: number; amount: number; loud: number }

export interface PlacedPlace extends MapPlace { x: number; y: number; /** Widest a name may be drawn; the rest is cut and stands in full in the opened view */ nameWidth: number }
export interface PlacedRoad extends MapRoad { points: Point[]; sign: SignSpot | null; labels: PlacedLabel[] }
export interface PlacedGroup extends MapGroup, Box {}
export interface MapLayout {
  width: number;
  height: number;
  u: number;
  /** Radius of a plate */
  r: number;
  roadWidth: number;
  fonts: Fonts;
  places: PlacedPlace[];
  roads: PlacedRoad[];
  groups: PlacedGroup[];
  /** The piece in front of the fork that several roads share */
  shared: SignSpot | null;
}

const orderOf = ({ kind }: MapPlace): number => {
  const index = KINDS.indexOf(kind);
  return index < 0 ? KINDS.length - 1.5 : index;
};

/** The longest chain of roads from the users, one that reaches the database if any does. By structure, never by traffic, so that it does not jump. */
export function mainChain(places: readonly MapPlace[], roads: readonly MapRoad[]): string[] {
  const placeOf = new Map(places.map((one) => [one.id, one]));
  const value = (chain: string[]): number => {
    const reaches = placeOf.get(at(chain, -1))?.kind === DATABASE;
    return (reaches ? 100 : 0) + chain.length - chain.reduce((sum, id) => sum + orderOf(placeOf.get(id)!), 0) / 1000;
  };
  const walk = (chain: string[]): string[] =>
    roads.filter(({ from, to }) => from === at(chain, -1) && !chain.includes(to)).map(({ to }) => walk([...chain, to])).reduce((best, next) => (value(next) > value(best) ? next : best), chain);
  return walk([(places.find((one) => one.kind === CLIENT) ?? at(places, 0)).id]);
}

/** Who stands where, before anything is measured */
interface Plan {
  chain: string[];
  first: string;
  end: string;
  door: string | null;
  above: MapPlace[];
  below: MapPlace[];
  /** The users ask the last provider on the main line itself. */
  isStraight: boolean;
  /** Roads of the users past the site to a later place of the main line */
  jumps: MapRoad[];
  hasHelper: boolean;
}

function planOf(places: readonly MapPlace[], roads: readonly MapRoad[]): Plan {
  const chain = mainChain(places, roads);
  const [first, end] = [at(chain, 0), at(chain, -1)];
  const groupOf = (id: string | undefined): string | null => places.find((one) => one.id === id)?.groupId ?? null;
  const door = groupOf(end);
  const rest = places.filter((one) => !chain.includes(one.id)).toSorted((a, b) => orderOf(a) - orderOf(b));
  const below = rest.filter((one) => one.groupId === door);
  return {
    chain, first, end, door, below,
    above: rest.filter((one) => one.groupId !== door),
    isStraight: chain.length > 1 && groupOf(chain[1]) === door,
    jumps: roads.filter(({ from, to }) => from === first && to !== chain[1] && chain.includes(to)),
    hasHelper: below.some(({ id }) => roads.some(({ from, to }) => from === id && to !== end)),
  };
}

/** How large things can be, and whether the places below take turns in two columns */
interface Size { u: number; isTurning: boolean; turnGap: number; steps: number[]; x0: number; x1: number; /** 0 to 1: how little room the steps have */ tight: number }

/** turnGap: 0 where all places stand in one column */
const rowOf = (u: number, turnGap: number): number => (turnGap > 0 ? UP * u + turnGap : (UP + DOWN) * u + NAME + 8);
/** Main line to the first row: the road to the door runs below the ground of the first provider. */
const leadOf = (u: number, turnGap: number): number => Math.max(rowOf(u, turnGap), DOWN * u + NAME + PAD + ROAD);

function heightOf({ above, below, jumps }: Plan, u: number, turnGap: number): { top: number; deep: number; low: number; all: number } {
  const top = UP * u + LABEL + (above.length > 0 ? (UP + DOWN) * u + NAME + LABEL + PAD : 0);
  const low = DOWN * u + NAME + PAD - 4;
  const deep = below.length > 0 ? leadOf(u, turnGap) + (below.length - 1) * rowOf(u, turnGap) : jumps.length > 0 ? DOWN * u + NAME + PAD + ROAD : 0;
  return { top, deep, low, all: top + deep + low };
}

function sizeOf(plan: Plan, places: readonly MapPlace[], roads: readonly MapRoad[], width: number, height: number): Size {
  const { chain, above, below, jumps, isStraight, door, end, hasHelper } = plan;
  const doorStep = chain.findIndex((id, i) => i > 0 && places.find((one) => one.id === id)?.groupId === door);
  const isGathering = below.some(({ id }) => roads.some(({ from, to }) => from === id && to === end));
  // The step that holds the door is wider, and so is the one where roads gather in front of the database.
  // Where all steps are short, the others need more of it: the words of a road in trouble must fit between two things.
  const tight = Math.max(0, Math.min(1, (TIGHT_FROM - width) / 230));
  const stepsOf = (isTurning: boolean): number[] => chain.slice(1).map((_, i) => {
    if (i + 1 === doorStep && (jumps.length > 0 || (isStraight && below.length > 0))) return (isTurning ? 2.35 : 1.95) - 0.35 * tight;
    if (i + 2 === chain.length && isGathering) return 1.6;
    return i === 0 ? 1.12 + 0.15 * tight : 1 + 0.13 * tight;
  });
  const endsOf = (u: number): [number, number] => [Math.max(PLATE * u + 22, width * 0.066), width - Math.max(PLATE * u + 40, width * 0.074)];
  const gapOf = (u: number, isTurning: boolean): number => {
    const [a, b] = endsOf(u);
    const steps = stepsOf(isTurning);
    return ((b - a) * Math.min(...steps)) / steps.reduce((x, y) => x + y, 0) - 2 * PLATE * u;
  };
  const most = Math.min(below.length > 0 || above.length > 0 ? 54 : 64, width / 23);
  const largest = (turnGap: number, least: number): number | null => {
    for (let u = most; u >= least; u -= 0.5) if (heightOf(plan, u, turnGap).all <= height - EDGE && (gapOf(u, turnGap > 0) >= GAP || u <= LEAST_U)) return u;
    return null;
  };
  const wantsTurns = hasHelper || below.length > 3;
  const inOneColumn = wantsTurns ? null : largest(0, 34);
  const isTurning = wantsTurns || (inOneColumn === null && below.length > 1);
  const [airy, close] = TURNING_GAPS;
  const inAir = isTurning ? largest(airy, SMALL_U) : null;
  const turnGap = isTurning ? (inAir === null ? close : airy) : 0;
  const u = inOneColumn ?? inAir ?? largest(turnGap, 18) ?? 18;
  const [x0, x1] = endsOf(u);
  return { u, isTurning, turnGap, steps: stepsOf(isTurning), x0, x1, tight };
}

interface Standing { spots: Map<string, Point>; cornersOf: (road: MapRoad) => Point[]; bend: number; fork: number; laneY: number; leave: number }

function stand(plan: Plan, { u, isTurning, turnGap, steps, x0, x1, tight }: Size, places: readonly MapPlace[], height: number): Standing {
  const { chain, first, end, door, above, below, isStraight, jumps } = plan;
  const need = heightOf(plan, u, turnGap);
  const r = PLATE * u;
  const spare = Math.max(0, height - need.all);
  const loosen = below.length > 0 ? Math.min((spare * 0.5) / below.length, 40) : 0;
  const mainY = need.top + (spare - loosen * below.length) * 0.5;
  const rowY = (i: number): number => mainY + leadOf(u, turnGap) + loosen + i * (rowOf(u, turnGap) + loosen);
  const spots = new Map<string, Point>();
  const whole = steps.reduce((a, b) => a + b, 0);
  let x = x0;
  chain.forEach((id, i) => {
    if (i > 0) x += ((x1 - x0) * at(steps, i - 1)) / whole;
    spots.set(id, [x, mainY]);
  });
  const doorStep = chain.findIndex((id, i) => i > 0 && places.find((one) => one.id === id)?.groupId === door);
  const hubX = doorStep > 0 ? spots.get(at(chain, doorStep))![0] : x1;
  const before = doorStep > 0 ? spots.get(at(chain, doorStep - 1))![0] : x0;
  // How deep the road to the door runs
  const laneY = isStraight ? mainY : below.length > 0 ? rowY(0) : mainY + need.deep;
  const deepest = below.length > 0 ? rowY(below.length - 1) : laneY;
  const slope = Math.max(1.5, Math.min(2.6, (deepest - mainY) / Math.max(60, x1 - r - 26 - (hubX + r + 34))));
  const fork = isStraight ? before + r + 60 : before + r + PAD + 44;
  const reach = (deepest - laneY) / slope;
  const left = Math.min(hubX - r * 1.1, Math.max(hubX - (hubX - fork) * 0.4, fork + r + 78 + 26 * tight, fork + reach * 0.7 + r + 52));
  below.forEach(({ id }, i) => spots.set(id, [isTurning && i % 2 === 0 ? Math.min(hubX - r * 1.1, left + (i > 0 ? LOWER_LEFT : 0)) : hubX, rowY(i)]));
  const aboveY = mainY - ((UP + DOWN) * u + NAME + LABEL + PAD);
  above.forEach(({ id }, i) => spots.set(id, [x0 + (hubX - x0) * 0.46 + i * (r * 2 + 96), aboveY]));

  const joinX = x1 - r - 14;
  const leave = x0 + r * 0.92;
  const toDoor: Point[] = isStraight ? [[x0, mainY]] : [[x0, mainY], [leave, mainY], [leave + (laneY - mainY) / slope, laneY]];
  // The branch up to the main line has its number on the slope, so it takes a longer, gentler way.
  const jumpRun = Math.max((laneY - mainY) / slope, Math.min((laneY - mainY) / 0.9, hubX - r - 44 - fork));
  const isLow = (id: string): boolean => below.some((one) => one.id === id);
  const isHigh = (id: string): boolean => above.some((one) => one.id === id);
  const cornersOf = (road: MapRoad): Point[] => {
    const [a, b] = [spots.get(road.from)!, spots.get(road.to)!];
    if (jumps.includes(road)) return [...toDoor, [fork, laneY], [fork + jumpRun, mainY], b];
    if (road.from === first && isLow(road.to)) return b[1] === laneY ? [...toDoor, b] : [...toDoor, [fork, laneY], [fork + (b[1] - laneY) / slope, b[1]], b];
    if (road.from === first && isHigh(road.to)) return [a, [leave, mainY], [leave + (mainY - b[1]) / slope, b[1]], b];
    if (isLow(road.from) && road.to === end) return [a, [joinX - (a[1] - mainY) / slope, a[1]], [joinX, mainY], b];
    if (isLow(road.from) && chain.includes(road.to)) return [a, [b[0] - r - 12 - (a[1] - mainY) / slope, a[1]], [b[0] - r - 12, mainY], b];
    if (isHigh(road.from) && chain.includes(road.to)) return [a, [Math.max(a[0] + r, b[0] - r - 12 - (mainY - a[1]) / slope), a[1]], [b[0] - r - 12, mainY], b];
    if (a[1] === mainY && isLow(road.to)) return [a, [fork, mainY], [fork + (b[1] - mainY) / slope, b[1]], b];
    return [a, b];
  };
  return { spots, cornersOf, bend: Math.min(BEND, (rowY(0) - mainY) * 0.36), fork, laneY, leave };
}

/** Two grounds side by side never touch. */
const apart = (fields: PlacedGroup[]): PlacedGroup[] => fields.map((one) => {
  const next = fields.find((other) => other !== one && other.left > one.left && other.left < one.right + FIELD_GAP && other.top < one.bottom && other.bottom > one.top);
  return next ? { ...one, right: next.left - FIELD_GAP } : one;
});

/** Room for a name: half way to the next name at about the same height, or to the edge of the stage. */
function nameWidth(place: Point, all: readonly Point[], width: number, u: number): number {
  const beside = all.filter((other) => other !== place && Math.abs(other[1] - place[1]) < u).map((other) => Math.abs(other[0] - place[0]));
  return Math.floor(Math.min(...beside.map((one) => one - 12), 2 * place[0] - 8, 2 * (width - place[0]) - 8));
}

export const MARK_ROOM = 22;

/** The map gets higher than the room where not even the smallest things would fit into it. */
export function layout({ places, roads, groups }: MapContent, width: number, room: number, fonts: Fonts): MapLayout {
  const known = roads.filter(({ from, to }) => places.some((one) => one.id === from) && places.some((one) => one.id === to));
  const plan = planOf(places, known);
  const size = sizeOf(plan, places, known, width, room);
  const { u } = size;
  const height = Math.max(room, Math.ceil(heightOf(plan, u, size.turnGap).all) + EDGE);
  const r = PLATE * u;
  const roadWidth = Math.max(17, Math.min(ROAD, u * 0.46));
  const standing = stand(plan, size, places, height);
  const all = [...standing.spots.values()];
  const placed: PlacedPlace[] = places.map((one) => {
    const spot = standing.spots.get(one.id)!;
    return { ...one, x: spot[0], y: spot[1], nameWidth: nameWidth(spot, all, width, u) };
  });
  const lines = known.map((one) => ({ ...one, points: rounded(standing.cornersOf(one), standing.bend) }));

  const fieldOf = (group: MapGroup): PlacedGroup | null => {
    const inside = placed.filter((one) => one.groupId === group.id);
    if (inside.length === 0) return null;
    const isDoor = group.id === plan.door;
    const own = Math.min(...inside.map((one) => one.x)) - r - (isDoor ? PAD : FIELD_PAD);
    const top = Math.max(8, Math.min(...inside.map((one) => one.y)) - UP * u - LABEL + 4);
    // The name of an opened place stays inside, with its dark ground.
    const reach = (one: PlacedPlace): number => one.x + Math.max(r + PAD, Math.min(one.nameWidth, inkWidth(one.name, fonts.name) + MARK_ROOM) / 2 + 16);
    return {
      ...group, top,
      left: isDoor && !plan.isStraight && (plan.jumps.length > 0 || plan.below.length > 0) ? Math.min(own, standing.fork - 30) : own,
      right: isDoor ? width - Math.max(16, width * 0.0125) : Math.max(...inside.map(reach)),
      bottom: Math.max(...inside.map((one) => one.y)) + DOWN * u + NAME + 10,
    };
  };
  const fields = apart(groups.map(fieldOf).filter((one) => one !== null));
  const world = { places: placed, roads: lines, groups: fields, u, r, roadWidth, fonts, width, height };
  const owns = ownPoints(world);
  const signed = lines.map((one) => {
    const own = owns.get(one.id)!;
    return { ...one, own, sign: signSpot(one, own, world) };
  });
  const labels = placeLabels(signed, world);
  return {
    width, height, u, r, roadWidth, fonts, places: placed, groups: fields,
    roads: signed.map(({ own: _, ...one }) => ({ ...one, labels: labels.get(one.id) ?? [] })),
    shared: sharedSpot(lines, plan.first, world),
  };
}
