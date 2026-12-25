// Finds a free spot for the words of every road. No label is hidden: one that has no room stands on both sides of its road,
// breaks into lines, or moves along its road.

import { angleAt, type Box, crossesEdge, gapToBox, gapToPoint, grown, inkWidth, overlaps, type Point, reachOf } from "./geometry.ts";
import type { Fonts, PlacedGroup, PlacedPlace } from "./layout.ts";
import { LEVEL, type Line, type SignSpot } from "./spots.ts";

export interface LabelLine { text: string; isLoud: boolean; /** Goes on with the words of the line before it */ isRest?: boolean }
export interface PlacedLabel extends Box { lines: LabelLine[]; align: "center" | "left" | "right" }
export interface LabelWorld { places: readonly PlacedPlace[]; roads: readonly Line[]; groups: readonly PlacedGroup[]; u: number; r: number; roadWidth: number; fonts: Fonts; width: number; height: number }
export interface Signed extends Line { sign: SignSpot | null; /** Points that belong to this road alone */ own: boolean[] }

const AIR = 2;
const LINE = 1.36;
const NAME_LINE = 22;
const MARK_ROOM = 22;
const TITLE = { left: 10, top: 6, icon: 30, height: 24 };
const BESIDE_ROAD = 4;
const FARTHEST = 44;
/** What a label would rather do: move along its road, use both sides of it, break, change sides */
const COST = { line: 24, below: 60, both: 14, left: 30, torn: 400 };

const sizeOf = ({ isLoud }: LabelLine, fonts: Fonts): number => (isLoud ? fonts.loud : fonts.amount);
export const lineHeight = (line: LabelLine, fonts: Fonts): number => Math.round(sizeOf(line, fonts) * LINE);
const widthOf = (lines: readonly LabelLine[], fonts: Fonts): number => Math.max(...lines.map((one) => inkWidth(one.text, sizeOf(one, fonts))));
const heightOf = (lines: readonly LabelLine[], fonts: Fonts): number => lines.reduce((sum, one) => sum + lineHeight(one, fonts), 0);

/** A line stays whole, breaks in front of its bracket, or between all words. */
const BREAKS = [/\s*(?=\()/, /\s+|(?=\()/] as const;
function waysOfLine(line: LabelLine): LabelLine[][] {
  const broken = BREAKS.map((pattern) => line.text.split(pattern).filter(Boolean).map((text, i) => ({ ...line, text, ...(i > 0 && !text.startsWith("(") ? { isRest: true } : {}) })));
  return [[line], ...broken].filter((lines, i, all) => i === 0 || lines.length > all[i - 1]!.length);
}
/** Every line breaks for itself, so that a long one does not tear a short one. */
const waysToBreak = (label: readonly LabelLine[]): LabelLine[][] =>
  label.reduce<LabelLine[][]>((ways, line) => ways.flatMap((before) => waysOfLine(line).map((lines) => [...before, ...lines])), [[]]);

export function nameBox({ x, y, name, nameWidth }: PlacedPlace, r: number, fonts: Fonts): Box {
  const half = Math.min(nameWidth, inkWidth(name, fonts.name) + MARK_ROOM) / 2;
  const top = y + r * 0.5 + 7;
  return { left: x - half, right: x + half, top, bottom: top + NAME_LINE };
}

const titleBox = ({ left, top, name }: PlacedGroup, fonts: Fonts): Box =>
  ({ left: left + TITLE.left, top: top + TITLE.top, right: left + TITLE.left + TITLE.icon + inkWidth(name, fonts.amount), bottom: top + TITLE.top + TITLE.height });

/** The thing on its plate, and the ellipse of the plate */
export function hitsPlace(box: Box, { x, y }: PlacedPlace, u: number, r: number): boolean {
  if (overlaps(box, { left: x - 0.92 * u, right: x + 0.92 * u, top: y - 1.72 * u, bottom: y })) return true;
  return Math.hypot(Math.max(box.left - x, 0, x - box.right), Math.max(box.top - y, 0, y - box.bottom) / 0.5) < r;
}

/** Everything a label must keep clear of, worked out once */
interface Obstacles { world: LabelWorld; names: Box[]; titles: Box[]; reaches: Box[] }
export const obstaclesOf = (world: LabelWorld): Obstacles => ({
  world,
  names: world.places.map((one) => nameBox(one, world.r, world.fonts)),
  titles: world.groups.map((one) => titleBox(one, world.fonts)),
  reaches: world.roads.map(({ points }) => reachOf(points)),
});

/** Faults that need only a few boxes */
function boxFaults(box: Box, taken: readonly Box[], { world, names, titles }: Obstacles): string[] {
  const { places, groups, u, r, width, height } = world;
  const airy = grown(box, AIR);
  return [
    ...(box.left < AIR || box.top < AIR || box.right > width - AIR || box.bottom > height - AIR ? ["leaves the stage"] : []),
    ...places.filter((one) => hitsPlace(airy, one, u, r)).map(({ id }) => `covers ${id}`),
    ...(names.some((one) => overlaps(airy, one)) ? ["covers a name"] : []),
    ...groups.filter((one) => crossesEdge(airy, one)).map(({ id }) => `crosses the edge of ${id}`),
    ...(titles.some((one) => overlaps(airy, one)) ? ["covers a provider's name"] : []),
    ...(taken.some((one) => overlaps(airy, one)) ? ["covers another label"] : []),
  ];
}

/** Faults that need every point of the roads */
function roadFaults(box: Box, road: Line, { world: { roads, roadWidth }, names, reaches }: Obstacles): string[] {
  const clear = roadWidth / 2 + AIR;
  const near = grown(box, clear);
  const isTouching = (point: Point): boolean => gapToPoint(box, point) < clear;
  const nearestName = Math.min(...names.map((one) => gapToBox(box, one)));
  const toOwn = road.points.reduce((least, point) => Math.min(least, gapToPoint(box, point)), Infinity) - roadWidth / 2;
  return [
    ...roads.filter(({ points }, i) => overlaps(near, reaches[i]!) && points.some(isTouching)).map(({ id }) => `touches the road ${id}`),
    ...(nearestName < toOwn ? ["is nearer to a name than to its road"] : []),
  ];
}

/** Why a label may not stand here. The search and the tests ask the same question. */
export const faultsOf = (box: Box, road: Line, taken: readonly Box[], obstacles: Obstacles): string[] =>
  [...boxFaults(box, taken, obstacles), ...roadFaults(box, road, obstacles)];

/** Where no spot is free: words on a thing or on other words cannot be read, words at the edge of a road can. */
const weightOf = (faults: readonly string[]): number => faults.reduce((sum, one) => sum + (one.startsWith("covers") || one.startsWith("leaves") || one.startsWith("crosses") ? 4 : 1), 0);

/** Only the few that are looked at are worked out. */
interface Candidate { partsOf: () => PlacedLabel[]; cost: number }

/** The first lines on one side of the road, the last ones on the other. Nobody reads "3 [road] per min" as one: that is the last resort. */
const inTwo = (lines: LabelLine[], cost: number, first: (some: LabelLine[]) => PlacedLabel, last: (some: LabelLine[]) => PlacedLabel): Candidate[] =>
  lines.slice(1).map((_, i) => ({ cost: cost + COST.both * (i + 1) + (lines.at(-1 - i)!.isRest ? COST.torn : 0), partsOf: () => [first(lines.slice(0, -1 - i)), last(lines.slice(-1 - i))] }));

function candidatesOf(road: Signed, sign: SignSpot, { world }: Obstacles): Candidate[] {
  const { fonts, roadWidth } = world;
  const free = road.points.flatMap((point, i) => (road.own[i] ? [{ point, angle: angleAt(road.points, i) }] : []));
  const spots = [{ point: [sign.x, sign.y] as Point, angle: sign.angle }, ...free];
  return waysToBreak(road.label).flatMap((lines) => spots.flatMap(({ point: [x, y], angle }): Candidate[] => {
    const cost = Math.hypot(x - sign.x, y - sign.y) + (lines.length - road.label.length) * COST.line;
    const steep = Math.abs(angle);
    const away = roadWidth / 2 + BESIDE_ROAD;
    const part = (some: LabelLine[], align: PlacedLabel["align"], left: number, top: number): PlacedLabel => ({ lines: some, align, left, top, right: left + widthOf(some, fonts), bottom: top + heightOf(some, fonts) });
    if (steep < LEVEL) {
      const above = (some: LabelLine[]): PlacedLabel => part(some, "center", x - widthOf(some, fonts) / 2, y - away - heightOf(some, fonts));
      const under = (some: LabelLine[]): PlacedLabel => part(some, "center", x - widthOf(some, fonts) / 2, y + away);
      return [{ cost, partsOf: () => [above(lines)] }, ...inTwo(lines, cost, above, under), { cost: cost + COST.below, partsOf: () => [under(lines)] }];
    }
    // Beside a climbing road: so far away that no corner of the label touches its edge.
    const aside = (some: LabelLine[]): number => roadWidth / 2 / Math.sin(steep) + heightOf(some, fonts) / 2 / Math.tan(steep) + BESIDE_ROAD;
    const right = (some: LabelLine[]): PlacedLabel => part(some, "left", x + aside(some), y - heightOf(some, fonts) / 2);
    const left = (some: LabelLine[]): PlacedLabel => part(some, "right", x - aside(some) - widthOf(some, fonts), y - heightOf(some, fonts) / 2);
    // In a bend the road is neither level nor steep, and words that keep clear of it would stand far from it.
    if (aside(lines) > FARTHEST) return [];
    const far = cost + aside(lines) - away;
    return [{ cost: far, partsOf: () => [right(lines)] }, ...inTwo(lines, far + COST.left, left, right), { cost: far + COST.left, partsOf: () => [left(lines)] }];
  })).toSorted((a, b) => a.cost - b.cost);
}

const isLoud = ({ label }: Signed): boolean => label.some((one) => one.isLoud);

/** The parts of every label: one, or two with the road between them */
export function placeLabels(roads: readonly Signed[], world: LabelWorld): Map<string, PlacedLabel[]> {
  const obstacles = obstaclesOf(world);
  const placed = new Map<string, PlacedLabel[]>();
  // Trouble first, then the roads with the least room.
  const order = roads.filter((one) => one.label.length > 0 && one.sign).toSorted((a, b) => Number(isLoud(b)) - Number(isLoud(a)) || a.sign!.room - b.sign!.room);
  for (const road of order) {
    const taken = [...placed.values()].flat();
    let [best, least]: [PlacedLabel[] | null, number] = [null, Infinity];
    for (const { partsOf } of candidatesOf(road, road.sign!, obstacles)) {
      const parts = partsOf();
      const rough = parts.reduce((sum, part) => sum + weightOf(boxFaults(part, taken, obstacles)), 0);
      if (rough >= least) continue;
      const faults = parts.reduce((sum, part) => sum + weightOf(roadFaults(part, road, obstacles)), rough);
      if (faults < least) [best, least] = [parts, faults];
      if (faults === 0) break;
    }
    if (best) placed.set(road.id, best);
  }
  return placed;
}
