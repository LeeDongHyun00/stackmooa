// 요청 수 글자의 자리. 제 물길 가까이에서 어느 물길, 돌, 영역의 테두리와도 닿지 않는 곳을 고른다.

import { BED, BED_SIDE, type Box, type Layout, overlaps, type Point, SAMPLES, STONE_SIDE } from "./layout.ts";

export const LABEL_HEIGHT = 16;
/** 물길의 가운데에서 글자의 상자까지. 바닥의 테두리와 옆면 밖으로 조금 더 떨어진다. */
export const CLEAR = BED.rim / 2 + BED_SIDE + 1;
const AWAY = LABEL_HEIGHT / 2 + CLEAR;
/** 겹쳤을 때 물리는 값. 큰 것부터 피한다. near는 가장 커도 CLEAR × 25 = 375라 blocked보다 작다. */
const COST = { outside: 800, blocked: 500, tight: 40, torn: 40, near: 25, offMiddle: 16 };
/** 글자가 놓일 수 있는, 물길 위의 자리 */
const ALONG = Array.from({ length: 29 }, (_, i) => 0.15 + i * 0.025);

/** Wanted Sans의 굵은 글자(700)에서 잰 폭. 글자 크기를 1로 센다. */
const WIDTHS: readonly [RegExp, number][] = [[/\s/, 0.25], [/[.,()]/, 0.38], [/\d/, 0.67], [/[mwMW]/, 0.9], [/[\u1100-\uffff]/, 0.87]];
const USUAL_WIDTH = 0.62;

/** 글자의 폭을 조금 넉넉하게 어림한다. 화면에 물어보지 않으므로 글꼴을 읽기 전에도 자리가 같다. */
export function widthOf(text: string, fontSize: number): number {
  return [...text].reduce((sum, letter) => sum + (WIDTHS.find(([kind]) => kind.test(letter))?.[1] ?? USUAL_WIDTH) * fontSize, 4);
}

export const boxAt = ([x, y]: Point, width: number, height = LABEL_HEIGHT): Box => ({ left: x - width / 2, top: y - height / 2, right: x + width / 2, bottom: y + height / 2 });
/** 돌의 오른쪽 위에 걸친 표시의 자리. flow.css의 .flow-stone .mark와 같다. */
export const markOn = ({ right, top }: Box): Box => ({ left: right - 19, top: top - 7, right: right + 6, bottom: top + 18 });
const grow = ({ left, top, right, bottom }: Box, x: number, y: number): Box => ({ left: left - x, top: top - y, right: right + x, bottom: bottom + y });
const holds = (outer: Box, inner: Box): boolean => inner.left > outer.left && inner.right < outer.right && inner.top > outer.top && inner.bottom < outer.bottom;

/** 상자에서 가장 가까운 물길까지의 거리 */
export function clearance({ left, top, right, bottom }: Box, routes: readonly (readonly Point[])[]): number {
  let least = Infinity;
  for (const points of routes) for (const [x, y] of points) {
    const across = Math.max(0, left - x, x - right);
    const down = Math.max(0, top - y, y - bottom);
    least = Math.min(least, across * across + down * down);
  }
  return Math.sqrt(least);
}

function candidates(points: readonly Point[], width: number): { at: Point; cost: number }[] {
  return ALONG.flatMap((along) => {
    const [x, y] = points[Math.round(along * SAMPLES)]!;
    const rows = [0, 6, 12, 18, 26].flatMap((more): [number, number, number][] => [[x, y - AWAY - more, more / 4], [x, y + AWAY + more, 3 + more / 4]]);
    const sides = [0, 8].flatMap((more): [number, number, number][] => [[x + width / 2 + CLEAR + 1 + more, y, 3 + more / 4], [x - width / 2 - CLEAR - 1 - more, y, 3 + more / 4]]);
    return [...rows, ...sides].map(([cx, cy, cost]) => ({ at: [cx, cy] as const, cost: cost + Math.abs(along - 0.5) * COST.offMiddle }));
  });
}

export interface Wanted { id: string; width: number; points: readonly Point[] }

/** 앞의 글자부터 차례로 놓는다. 먼저 놓은 글자도 뒤의 글자가 피한다. */
export function placeLabels(wanted: readonly Wanted[], routes: readonly (readonly Point[])[], layout: Layout, providers: readonly (keyof Layout["zones"])[], marks: readonly Box[]): Map<string, Point> {
  const zones = providers.map((provider) => layout.zones[provider]);
  const page = { left: 0, top: 0, right: layout.width, bottom: layout.height };
  const names = zones.map(({ name: [x, y] }) => ({ left: x - 4, top: y - 2, right: x + 70, bottom: y + 22 }));
  const taken = [...[...layout.stones.values()].map((stone) => ({ ...stone, bottom: stone.bottom + STONE_SIDE })), ...marks, ...names];
  const spots = new Map<string, Point>();
  for (const { id, width, points } of wanted) {
    const roughCost = (at: Point, cost: number): number => {
      const box = boxAt(at, width);
      const torn = zones.filter((zone) => overlaps(box, grow(zone.box, 7, 5)) && !holds(grow(zone.box, -4, -2), box)).length;
      return cost + (holds(page, box) ? 0 : COST.outside) + taken.filter((one) => overlaps(box, one)).length * COST.blocked + taken.filter((one) => overlaps(box, grow(one, 6, 5))).length * COST.tight
        + torn * COST.torn;
    };
    // 물길까지의 거리는 재는 데 오래 걸린다. 싼 값이 이미 가장 나은 자리를 넘으면 재지 않는다.
    let best: { at: Point; cost: number } = { at: points[SAMPLES / 2]!, cost: Infinity };
    for (const { at, cost } of candidates(points, width).map((one) => ({ at: one.at, cost: roughCost(one.at, one.cost) })).sort((a, b) => a.cost - b.cost)) {
      if (cost >= best.cost) break;
      const whole = cost + Math.max(0, CLEAR - clearance(boxAt(at, width), routes)) * COST.near;
      if (whole < best.cost) best = { at, cost: whole };
    }
    spots.set(id, best.at);
    taken.push(boxAt(best.at, width));
  }
  return spots;
}
