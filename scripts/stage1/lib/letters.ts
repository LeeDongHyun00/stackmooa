// 로고의 글자를 윤곽으로 그린다. 바탕이 된 글꼴은 없다.
// 단위: 대문자 높이 140(y 0~140), 소문자 높이 102(y 38~140). 둥근 글자는 위아래로 2쯤 넘친다.

type Point = [number, number];
type Cubic = [Point, Point, Point, Point];
export interface OvalShape { tilt?: number; up?: number; down?: number; lean?: number; hole?: boolean }
export interface Ring { rx: number; ry: number; cy: number; tilt: number; side: number; flat: number }
interface Glyph { width: number; left: number; right: number; d: string }

const round = (value: number): number => Number(value.toFixed(2));
const text = (points: Point[]): string => points.map(([x, y]) => `${round(x)} ${round(y)}`).join(" ");
const polygon = (points: Point[]): string => `M${text(points.slice(0, 1))}L${text(points.slice(1))}Z`;
const box = (x: number, y: number, w: number, h: number): string => polygon([[x, y], [x + w, y], [x + w, y + h], [x, y + h]]);
const both = (make: (axis: 0 | 1) => number): Point => [make(0), make(1)];
const at = ([a, b, c, d]: Cubic, t: number): Point => both((i) => (1 - t) ** 3 * a[i] + 3 * (1 - t) ** 2 * t * b[i] + 3 * (1 - t) * t * t * c[i] + t ** 3 * d[i]);
const slope = ([a, b, c, d]: Cubic, t: number): Point => both((i) => 3 * (1 - t) ** 2 * (b[i] - a[i]) + 6 * (1 - t) * t * (c[i] - b[i]) + 3 * t * t * (d[i] - c[i]));

/** 뼈대를 따라 굵기가 변하는 획의 윤곽. widths는 마디마다의 굵기라 뼈대보다 하나 많다. */
function brush(spine: Cubic[], widths: number[]): string {
  const STEPS = 4;
  const TINY = 1e-4;
  const edge = (i: number, t: number, side: 1 | -1): Point => {
    const [x, y] = at(spine[i]!, t);
    const [dx, dy] = slope(spine[i]!, t);
    const eased = (1 - Math.cos(Math.PI * t)) / 2;
    const half = (side * (widths[i]! + (widths[i + 1]! - widths[i]!) * eased)) / 2 / Math.hypot(dx, dy);
    return [x + dy * half, y - dx * half];
  };
  const speed = (i: number, t: number, side: 1 | -1): Point => {
    const [from, to] = [Math.max(0, t - TINY), Math.min(1, t + TINY)];
    const [p, q] = [edge(i, from, side), edge(i, to, side)];
    return both((k) => (q[k] - p[k]) / (to - from));
  };
  const pieces = (side: 1 | -1): Cubic[] => spine.flatMap((_, i) => Array.from({ length: STEPS }, (__, j): Cubic => {
    const [from, to] = [j / STEPS, (j + 1) / STEPS];
    const [p, q, u, v] = [edge(i, from, side), edge(i, to, side), speed(i, from, side), speed(i, to, side)];
    return [p, both((k) => p[k] + u[k] / STEPS / 3), both((k) => q[k] - v[k] / STEPS / 3), q];
  }));
  const line = (list: Cubic[]): string => list.map(([, ...rest]) => `C${text(rest)}`).join("");
  const there = pieces(1);
  const back = pieces(-1).toReversed().map(([a, b, c, d]): Cubic => [d, c, b, a]);
  return `M${text([there[0]![0]])}${line(there)}L${text([back[0]![0]])}${line(back)}Z`;
}

function ovalPoints(cx: number, cy: number, rx: number, ry: number, { tilt = 0, up = 0.575, down = 0.575, lean = 0, hole = false }: OvalShape): Point[] {
  const [c, s, l] = [Math.cos((tilt * Math.PI) / 180), Math.sin((tilt * Math.PI) / 180), rx * lean];
  const raw: Point[] = [[-rx, 0], [-rx, -ry * up], [l - rx * up, -ry], [l, -ry], [l + rx * up, -ry], [rx, -ry * up], [rx, 0], [rx, ry * down], [-l + rx * down, ry], [-l, ry], [-l - rx * down, ry], [-rx, ry * down], [-rx, 0]];
  const turned = raw.map(([x, y]): Point => [cx + x * c - y * s, cy + x * s + y * c]);
  return hole ? turned.toReversed() : turned;
}

/** 조약돌 윤곽. up과 down은 위아래의 둥글기, lean은 배가 부른 쪽이다. hole이면 반대로 돌아 구멍이 된다. */
export function oval(cx: number, cy: number, rx: number, ry: number, shape: OvalShape = {}): string {
  const points = ovalPoints(cx, cy, rx, ry, shape);
  return `M${text(points.slice(0, 1))}${[1, 4, 7, 10].map((i) => `C${text(points.slice(i, i + 3))}`).join("")}Z`;
}

/** 구멍은 바깥보다 덜 기울인다. 옆은 굵고 위아래는 얇은 글자의 굵기 대비를 지키기 위해서다. */
export function ring(cx: number, { rx, ry, cy, tilt, side, flat }: Ring): string {
  return oval(cx, cy, rx, ry, { tilt, up: 0.58, down: 0.6 }) + oval(cx, cy, rx - side, ry - flat, { tilt: tilt * 0.6, up: 0.6, down: 0.6, hole: true });
}

const GLYPHS: Record<string, Glyph> = {
  S: { width: 95, left: 5, right: 4, d: brush([[[82, 35], [76, 19], [63, 9], [47, 9]], [[47, 9], [28.5, 9], [16, 20.5], [16, 37]], [[16, 37], [16, 55], [30, 61.5], [48, 67.5]], [[48, 67.5], [66, 73.5], [80.5, 82], [80.5, 101]], [[80.5, 101], [80.5, 119.5], [66.5, 131], [47, 131]], [[47, 131], [29, 131], [16.5, 121], [11, 103.5]]], [24, 21.5, 26, 27.5, 27, 22, 25]) },
  t: { width: 73, left: 1, right: 2, d: polygon([[17, 15], [44, 8], [44, 70], [17, 70]]) + box(0, 38, 66, 21.5) + brush([[[30.5, 60], [30.5, 75], [30.5, 86], [30.5, 99]], [[30.5, 99], [30.5, 119], [38, 129.8], [54, 129.8]], [[54, 129.8], [60, 129.8], [65, 129], [70, 127.5]]], [27, 27, 22, 21.5]) },
  a: { width: 107, left: 5, right: 11, d: oval(52, 89, 52, 53) + oval(54, 89, 26, 31.5, { up: 0.6, down: 0.6, hole: true }) + box(80, 38, 27, 102) },
  c: { width: 97, left: 5, right: 2, d: brush([[[87, 66], [81, 53.5], [69, 47], [55, 47]], [[55, 47], [31, 47], [14, 64], [14, 89]], [[14, 89], [14, 114], [31, 131], [55, 131]], [[55, 131], [69, 131], [81, 124.5], [87.5, 112]]], [24, 21.5, 28, 21.5, 24]) },
  k: { width: 105, left: 11, right: 0, d: box(0, -3, 27, 143) + polygon([[68, 38], [101, 38], [27, 113.5], [25, 113.5], [25, 83]]) + polygon([[41, 98], [62.5, 76], [105, 140], [71.5, 140]]) },
  M: { width: 146, left: 11, right: 11, d: polygon([[0, 140], [0, 0], [30, 0], [73, 84], [116, 0], [146, 0], [146, 140], [119.5, 140], [119.5, 46], [79, 123], [67, 123], [26.5, 46], [26.5, 140]]) },
};
/** 글자 쌍마다의 자간 보정 */
const KERN: Record<string, number> = { St: -1, ta: -3, ck: 2 };

/** 기운 고리의 윤곽 위 점들. 두 돌 사이의 실제 틈을 재는 데 쓴다. */
function outline(cx: number, cy: number, rx: number, ry: number, shape: OvalShape): Point[] {
  const p = ovalPoints(cx, cy, rx, ry, shape);
  return [0, 3, 6, 9].flatMap((i) => Array.from({ length: 24 }, (_, j) => at([p[i]!, p[i + 1]!, p[i + 2]!, p[i + 3]!], j / 24)));
}

/** next를 오른쪽에서 밀어 넣어 before와의 가장 가까운 틈이 gap이 되는 자리 */
function seat(before: Point[], next: Point[], gap: number): number {
  const nearest = (dx: number): number => Math.min(...before.flatMap((p) => next.map((q) => Math.hypot(q[0] + dx - p[0], q[1] - p[1]))));
  const middle = (points: Point[]): number => points.reduce((sum, [x]) => sum + x, 0) / points.length;
  const search = (low: number, high: number, left: number): number => {
    if (left === 0) return high;
    const half = (low + high) / 2;
    return nearest(half) < gap ? search(half, high, left - 1) : search(low, half, left - 1);
  };
  return search(middle(before) - middle(next) + 25, 400, 32);
}

export interface WordCut { track: number; afterM: number; gap: number; first: Ring; second: Ring }
export interface Drawing { viewBox: string; paths: { x: number; d: string }[] }

/** StackMooa. 둘째 o만 대문자 높이까지 떠오르고, 양옆 글자와의 틈은 같다. */
export function word({ track, afterM, gap, first, second }: WordCut): Drawing {
  const letters = [..."StackM"];
  const spots = letters.reduce<number[]>((list, letter, i) => {
    const before = letters[i - 1];
    if (!before) return [0];
    const last = GLYPHS[before]!;
    return [...list, list[i - 1]! + last.width + last.right + GLYPHS[letter]!.left + track + (KERN[before + letter] ?? 0)];
  }, []);
  const start = spots.at(-1)! + GLYPHS["M"]!.width + afterM;
  const [one, two, last] = [first, second].map((r) => outline(r.rx, r.cy, r.rx, r.ry, { tilt: r.tilt, up: 0.58, down: 0.6 })).concat([outline(52, 89, 52, 53, {})]) as [Point[], Point[], Point[]];
  const x2 = seat(one, two, gap);
  const x3 = x2 + seat(two, last, gap);
  const paths = [
    ...letters.map((letter, i) => ({ x: round(spots[i]!), d: GLYPHS[letter]!.d })),
    { x: round(start), d: ring(first.rx, first) }, { x: round(start + x2), d: ring(second.rx, second) }, { x: round(start + x3), d: GLYPHS["a"]!.d },
  ];
  return { viewBox: `-3 -6 ${round(start + x3 + GLYPHS["a"]!.width + 6)} 151`, paths };
}
