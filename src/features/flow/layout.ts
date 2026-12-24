// 돌과 물길의 자리. 계산만 하고 그리지 않는다. 시안의 stage.js를 옮겼다.

import type { FlowNode, Provider } from "../../../docs/stage1/contracts/ingest.ts";

export type Point = readonly [x: number, y: number];
/** 3차 베지에 곡선: 시작, 당기는 점 둘, 끝 */
export type Curve = readonly [Point, Point, Point, Point];
export interface Box { left: number; top: number; right: number; bottom: number }

export interface Layout {
  width: number;
  height: number;
  /** 좁거나 낮아서 아이콘을 빼고 작은 돌을 쓴다. */
  isCompact: boolean;
  /** 노드 ID마다의 돌 */
  stones: ReadonlyMap<string, Box>;
  kinds: ReadonlyMap<string, string>;
  /** 묶음의 영역과 이름의 왼쪽 위 */
  zones: Record<Provider, { box: Box; name: Point }>;
}

/** 이보다 좁거나 낮으면 줄이지 않고 틀 안에서 굴려 본다. 글자를 줄이지 않기 위해서다. */
export const LEAST = { width: 540, height: 400 };
const MOST_HEIGHT = 780;
const COMPACT = { stone: [110, 46], pad: 11, inset: 32, drop: 40, gap: 86, reach: 0 } as const;
/** 큰 돌은 세 줄이 겹치지 않을 만큼 높을 때만 쓴다(tall). 넓어도 낮으면 작은 돌을 쓴다. */
const SIZES = [
  { from: 940, tall: 440, stone: [172, 66], pad: 20, inset: 38, drop: 48, gap: 100, reach: 84 },
  { from: 700, tall: 420, stone: [152, 60], pad: 16, inset: 34, drop: 46, gap: 90, reach: 66 },
] as const;
const NAME_HEIGHT = 20;

export const drawn = (nodes: FlowNode[]): FlowNode[] => nodes.filter((node) => node.presence !== "absent");
export const overlaps = (a: Box, b: Box): boolean => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;

/**
 * 물은 왼쪽 위에서 오른쪽 아래로 흐른다. 사용자에게서 나가는 네 길은 도착하는 곳의 위아래 순서대로 떠나므로 서로 건너지 않는다.
 * 서버 함수의 물은 바로 아래 Data API로 떨어진다.
 */
export function placeStones(frameWidth: number, frameHeight: number, nodes: FlowNode[]): Layout {
  const width = Math.max(LEAST.width, frameWidth);
  const height = Math.max(LEAST.height, frameHeight);
  const size = SIZES.find((one) => width >= one.from && height >= one.tall) ?? COMPACT;
  const { stone: [sw, sh], pad, inset, drop, gap, reach } = size;
  const tall = Math.min(height, MOST_HEIGHT);
  const start = (height - tall) / 2;
  const free = (width - 4 * sw - pad - 10) / 3;
  const column = (i: number): number => 3 + sw / 2 + i * (sw + free);
  const [x0, x1, x3] = [column(0), column(1), column(3)];
  // 데이터베이스로 모이는 세 물길이 가파르게 꺾이지 않을 만큼 마지막 열을 띄운다.
  const x2 = Math.min(column(2), x3 - sw - reach);
  const top = start + inset + sh / 2;
  const vercelEnd = top + sh / 2 + pad - 2;
  const api = vercelEnd + drop + pad + sh / 2;
  const low = start + tall - pad - sh / 2 - 4;
  const middle = (api + low) / 2;
  const functions = x2 - Math.min(26, free * 0.25);
  // 두 돌 사이에 요청 수 글자가 들어갈 만큼은 늘 벌린다.
  const site = Math.min(x1 - free * 0.2, functions - sw - gap);
  const known = new Map<string, Point>([
    ["client", [x0, (api + middle) / 2 + 8]], ["vercel.site", [site, top]], ["vercel.functions", [functions, top]],
    ["supabase.data_api", [x2, api]], ["supabase.auth", [x2, middle]], ["supabase.storage", [x2, low]], ["supabase.database", [x3, middle]],
  ]);
  const spare: Point[] = [[x3, low], [x3, api], [x0, low], [site, low]];
  const shown = drawn(nodes);
  const strangers = shown.filter((node) => !known.has(node.kind)).map((node) => node.id);
  const placeOf = (node: FlowNode): Point => known.get(node.kind) ?? spare[strangers.indexOf(node.id) % spare.length]!;
  const stoneAt = ([x, y]: Point): Box => ({ left: x - sw / 2, top: y - sh / 2, right: x + sw / 2, bottom: y + sh / 2 });
  const around = (left: number, right: number, from: number, to: number): Box => ({ left: left - sw / 2 - pad, top: from, right: right + sw / 2 + pad, bottom: to });
  const supabaseTop = vercelEnd + drop - 8;
  const nameAt = (x: number, zoneTop: number): Point => [x - sw / 2 + 4, zoneTop + (inset - NAME_HEIGHT) / 2 + 1];
  return {
    width, height, isCompact: size === COMPACT,
    stones: new Map(shown.map((node) => [node.id, stoneAt(placeOf(node))])),
    kinds: new Map(shown.map((node) => [node.id, node.kind])),
    zones: {
      vercel: { box: around(site, functions, start, vercelEnd), name: nameAt(site, start) },
      // Supabase의 이름은 서버 함수에서 떨어지는 물을 피해 오른쪽 열에 둔다.
      supabase: { box: around(x2, x3, supabaseTop, start + tall), name: nameAt(x3, supabaseTop) },
    },
  };
}

/** 여러 물길이 한 돌에 닿을 때 서로 떨어지는 만큼 */
const EXIT: Record<string, number> = { "supabase.data_api": -12, "supabase.storage": 12 };
const ENTER: Record<string, number> = { "supabase.data_api": -13, "supabase.storage": 13 };

const middleOf = ({ left, top, right, bottom }: Box): Point => [(left + right) / 2, (top + bottom) / 2];

/** 두 돌 사이의 물길. 그리지 않은 돌이 끼어 있으면 null이다. */
export function curveBetween({ stones, kinds }: Layout, from: string, to: string): Curve | null {
  const [begin, end] = [stones.get(from), stones.get(to)];
  if (!begin || !end) return null;
  const [leaving, entering] = [kinds.get(from) ?? "", kinds.get(to) ?? ""];
  const [[x1, y1], [x2, y2]] = [middleOf(begin), middleOf(end)];
  if (leaving === "client" && entering === "vercel.site") {
    return [[x1, begin.top], [x1, y2 + (begin.top - y2) * 0.3], [x1 + (end.left - x1) * 0.25, y2], [end.left, y2]];
  }
  if (Math.abs(x2 - x1) < end.right - end.left) {
    const [y, stop] = y2 > y1 ? [begin.bottom, end.top] : [begin.top, end.bottom];
    return [[x1, y], [x1, (y + stop) / 2], [x2, (y + stop) / 2], [x2, stop]];
  }
  const [x, stop] = x2 > x1 ? [begin.right, end.left] : [begin.left, end.right];
  const leave = y1 + (leaving === "client" ? EXIT[entering] ?? 0 : 0);
  const enter = y2 + (entering === "supabase.database" ? ENTER[leaving] ?? 0 : 0);
  const bend = (stop - x) * 0.48;
  return [[x, leave], [x + bend, leave], [stop - bend, enter], [stop, enter]];
}

export const pathOf = ([a, b, c, d]: Curve): string => `M${a.join(" ")} C ${b.join(" ")}, ${c.join(" ")}, ${d.join(" ")}`;

/** 물길 바닥의 폭. 테두리(rim)가 바닥(bed)의 양옆으로 조금 나온다. */
export const BED = { rim: 20, bed: 18 } as const;
/** 점토로 만든 물길의 옆면 높이. flow.css의 .flow-bed-side와 같다. */
export const BED_SIDE = 4;
/** 돌의 옆면 높이. flow.css의 box-shadow와 같다. */
export const STONE_SIDE = 6;

/** 물길 하나에서 뽑는 점의 수. 흐르는 점은 이 자리들 사이를 지난다. */
export const SAMPLES = 120;
const FINE = 480;

export interface Sampled { points: Point[]; length: number }

/** 길을 따라 고른 간격으로 점을 뽑는다. SVG에 묻지 않으므로 화면 없이도 계산된다. */
export function sample([a, b, c, d]: Curve): Sampled {
  const at = (t: number): Point => {
    const s = 1 - t;
    const mix = (i: 0 | 1): number => s ** 3 * a[i] + 3 * s * s * t * b[i] + 3 * s * t * t * c[i] + t ** 3 * d[i];
    return [mix(0), mix(1)];
  };
  const fine = Array.from({ length: FINE + 1 }, (_, i) => at(i / FINE));
  const reached = [0];
  for (let i = 1; i <= FINE; i += 1) reached.push(reached[i - 1]! + Math.hypot(fine[i]![0] - fine[i - 1]![0], fine[i]![1] - fine[i - 1]![1]));
  const length = reached[FINE]!;
  let i = 1;
  const points = Array.from({ length: SAMPLES + 1 }, (_, n): Point => {
    const wanted = (length * n) / SAMPLES;
    while (i < FINE && reached[i]! < wanted) i += 1;
    const part = Math.min(1, (wanted - reached[i - 1]!) / (reached[i]! - reached[i - 1]! || 1));
    const [[x1, y1], [x2, y2]] = [fine[i - 1]!, fine[i]!];
    return [x1 + (x2 - x1) * part, y1 + (y2 - y1) * part];
  });
  return { points, length };
}
