// 물길 위의 점을 캔버스에 그린다. 뜻이 없는 그림이라 스크린리더에는 숨기고, 같은 내용은 표가 말한다.

import type { Route } from "./map.ts";
import { type Point, SAMPLES } from "./layout.ts";
import type { Drop } from "./water.ts";

export interface Ink { water: string; failed: string }
export interface Flowing { route: Route; drops: readonly Drop[] }

const RADIUS = 4.2;
const DIAMOND = 7;
/** 돌 가까이에서 옅어지는 구간 */
const FADE = 1 / 8;

/** 뽑아 둔 두 점 사이를 이어, 느린 점도 끊기지 않고 움직인다. */
export function pointAt(points: readonly Point[], at: number): Point {
  const place = Math.min(Math.max(at, 0), 1) * SAMPLES;
  const i = Math.min(Math.floor(place), SAMPLES - 1);
  const [[x1, y1], [x2, y2]] = [points[i]!, points[i + 1]!];
  return [x1 + (x2 - x1) * (place - i), y1 + (y2 - y1) * (place - i)];
}

function trace(context: CanvasRenderingContext2D, [x, y]: Point, isFailed: boolean): void {
  if (!isFailed) {
    context.moveTo(x + RADIUS, y);
    context.arc(x, y, RADIUS, 0, Math.PI * 2);
    return;
  }
  context.moveTo(x, y - DIAMOND);
  context.lineTo(x + DIAMOND, y);
  context.lineTo(x, y + DIAMOND);
  context.lineTo(x - DIAMOND, y);
  context.closePath();
}

/** 진한 점은 색마다 한 번에 칠하고, 양 끝의 옅은 점만 하나씩 칠한다. */
export function paintDrops(context: CanvasRenderingContext2D, flowing: readonly Flowing[], ink: Ink): void {
  for (const isFailed of [false, true]) {
    context.fillStyle = isFailed ? ink.failed : ink.water;
    const mine = flowing.flatMap(({ route, drops }) => drops.filter((drop) => drop.isFailed === isFailed).map(({ at }) => ({ spot: pointAt(route.points, at), strength: Math.min(1, at / FADE, (1 - at) / FADE) })));
    context.globalAlpha = 1;
    context.beginPath();
    mine.filter((one) => one.strength === 1).forEach((one) => trace(context, one.spot, isFailed));
    context.fill();
    for (const { spot, strength } of mine) {
      if (strength === 1) continue;
      context.globalAlpha = strength;
      context.beginPath();
      trace(context, spot, isFailed);
      context.fill();
    }
  }
  context.globalAlpha = 1;
}

/** 앱이 사이트를 확인하는 신호. 사용자의 요청과 다르게 속이 빈 고리로 그린다. */
export function paintProbe(context: CanvasRenderingContext2D, [x, y]: Point, { water }: Ink): void {
  context.strokeStyle = water;
  context.lineWidth = 2;
  context.beginPath();
  context.arc(x, y, DIAMOND, 0, Math.PI * 2);
  context.stroke();
}
