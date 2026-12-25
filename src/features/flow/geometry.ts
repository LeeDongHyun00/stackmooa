// Lines and boxes of the map. Pure functions, in CSS pixels.

export type Point = readonly [x: number, y: number];

export interface Box { left: number; top: number; right: number; bottom: number }

/** Distance between two points of a road */
export const STEP = 4;
const BEND_POINTS = 10;

export const at = <Value>(list: readonly Value[], index: number): Value => {
  const one = list.at(index);
  if (one === undefined) throw new Error(`no item ${index} in a list of ${list.length}`);
  return one;
};

const between = ([ax, ay]: Point, [bx, by]: Point, t: number): Point => [ax + (bx - ax) * t, ay + (by - ay) * t];
const distance = ([ax, ay]: Point, [bx, by]: Point): number => Math.hypot(bx - ax, by - ay);

/** The same line as points at equal distances */
function even(points: readonly Point[]): Point[] {
  let length = 0;
  const reached = points.map((point, i) => (length += i === 0 ? 0 : distance(at(points, i - 1), point)));
  const count = Math.max(2, Math.round(length / STEP));
  let next = 1;
  return Array.from({ length: count + 1 }, (_, k) => {
    const wanted = (length * k) / count;
    while (next < points.length - 1 && at(reached, next) < wanted) next++;
    const from = at(reached, next - 1);
    return between(at(points, next - 1), at(points, next), (wanted - from) / (at(reached, next) - from || 1));
  });
}

/** A line through corners, with every corner rounded */
export function rounded(corners: readonly Point[], radius: number): Point[] {
  const bends = corners.slice(1, -1).flatMap((corner, i): Point[] => {
    const [before, after] = [at(corners, i), at(corners, i + 2)];
    const [toBefore, toAfter] = [distance(corner, before), distance(corner, after)];
    const room = Math.min(radius, toBefore / 2, toAfter / 2);
    if (room < 0.5) return [];
    const [start, end] = [between(corner, before, room / toBefore), between(corner, after, room / toAfter)];
    return Array.from({ length: BEND_POINTS + 1 }, (_, k) => between(between(start, corner, k / BEND_POINTS), between(corner, end, k / BEND_POINTS), k / BEND_POINTS));
  });
  return even([at(corners, 0), ...bends, at(corners, -1)]);
}

export const pathOf = (points: readonly Point[]): string => points.map(([x, y], i) => `${i === 0 ? "M" : "L"}${x.toFixed(1)} ${y.toFixed(1)}`).join("");

/** Direction of the line at one of its points, in radians */
export function angleAt(points: readonly Point[], index: number): number {
  const [from, to] = [at(points, Math.max(0, index - 1)), at(points, Math.min(points.length - 1, index + 1))];
  return Math.atan2(to[1] - from[1], to[0] - from[0]);
}

/** The smallest box around a line */
export function reachOf(points: readonly Point[]): Box {
  const [xs, ys] = [points.map(([x]) => x), points.map(([, y]) => y)];
  return { left: Math.min(...xs), right: Math.max(...xs), top: Math.min(...ys), bottom: Math.max(...ys) };
}

export const grown = ({ left, top, right, bottom }: Box, by: number): Box => ({ left: left - by, top: top - by, right: right + by, bottom: bottom + by });
export const overlaps = (a: Box, b: Box): boolean => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
const isInside = (inner: Box, outer: Box): boolean => inner.left >= outer.left && inner.right <= outer.right && inner.top >= outer.top && inner.bottom <= outer.bottom;
/** Neither inside nor outside: an edge runs through it. */
export const crossesEdge = (box: Box, field: Box): boolean => overlaps(box, field) && !isInside(box, field);

export const gapToPoint = ({ left, top, right, bottom }: Box, [x, y]: Point): number => Math.hypot(Math.max(left - x, 0, x - right), Math.max(top - y, 0, y - bottom));
export const gapToBox = (a: Box, b: Box): number => Math.hypot(Math.max(b.left - a.right, 0, a.left - b.right), Math.max(b.top - a.bottom, 0, a.top - b.bottom));

/** First letter of the Korean alphabet. From here on every letter is equally wide. */
const WIDE_FROM = "\u1100";
/** Widths of the app's font at its heaviest weight here (800), as a part of the letter size. Digits are the wide, equal ones. */
const WIDTHS: readonly (readonly [letters: string, width: number])[] = [
  [" '", 0.25], ["ilI|j,.:;·", 0.3], ["/\\!()[]{}", 0.39], ["tfr\"*-", 0.44], ["s_z", 0.54], ["FL?k$cxJevySo", 0.61], ["abdghnpquBERP", 0.63],
  ["0123456789+<=>KTZ×~#", 0.68], ["DUXYHACV&N", 0.76], ["GOQw", 0.85], ["Mm@", 0.92], ["%W", 1.08], ["→", 1],
];
const WIDTH_OF = new Map(WIDTHS.flatMap(([letters, width]) => [...letters].map((letter) => [letter, width] as const)));
const OTHER = 0.7;

/** Width of a text without measuring it, so that the layout stays pure */
export const inkWidth = (text: string, size: number): number =>
  Math.ceil([...text].reduce((sum, letter) => sum + (letter >= WIDE_FROM && letter !== "→" ? 0.87 : (WIDTH_OF.get(letter) ?? OTHER)) * size, 0));
