// 물길을 흐르는 요청(07-design.md 5장의 계산). 어디까지 흘렀는지만 계산하고 그리지 않는다.

import type { EdgeFlow } from "../../../docs/stage1/contracts/screen.ts";

export interface Drop { /** 0에서 떠나 1에서 닿는다. */ at: number; isFailed: boolean }
export interface Stream { drops: readonly Drop[]; /** 다음 점이 떠날 때까지 남은 초 */ wait: number }
export interface Pace { /** 점 사이의 초. 흘리지 않으면 null */ gap: number | null; /** 지나가는 데 걸리는 초 */ travel: number; /** 마름모의 비율 */ failed: number }

const SLOWEST_GAP_SEC = 4;
const SLOW_TIMES = 3.4;
const USUAL_LATENCY_MS = 80;
/** 에러가 있으면 늘 몇 개는 보이게 한다. */
const LEAST_FAILED = 0.12;
/** 한 물길에 이보다 많으면 점이 서로 붙어 더 촘촘해 보이지 않고 그리는 일만 는다. */
export const MOST_DROPS = 40;
const MOST_STILL = 9;

/** 로그 눈금이라 급증해도 화면이 넘치지 않는다. 요청 수를 모르거나 없으면 점을 흘리지 않는다. */
export function paceOf({ perMinute, errorRatio, latencyMs, failing, slow }: EdgeFlow, length: number): Pace {
  const travel = (slow ? SLOW_TIMES : 1) * (0.7 + length / 210) * (1 + 0.4 * Math.log10(1 + (latencyMs ?? USUAL_LATENCY_MS) / 100));
  const gap = perMinute ? Math.max(travel / MOST_DROPS, Math.min(SLOWEST_GAP_SEC, 2.4 / Math.log2(1 + perMinute / 2.5))) : null;
  return { gap, travel, failed: failing ? Math.max(LEAST_FAILED, errorRatio ?? 0) : 0 };
}

export const startStream = (random: () => number): Stream => ({ drops: [], wait: random() * 0.6 });

/** 시간이 passed초 흐른 뒤 */
export function advance({ drops, wait }: Stream, { gap, travel, failed }: Pace, passed: number, random: () => number): Stream {
  const moved = drops.map((drop) => ({ ...drop, at: drop.at + passed / travel })).filter((drop) => drop.at < 1);
  if (gap === null || wait > passed) return { drops: moved, wait: gap === null ? wait : wait - passed };
  return { drops: [...moved, { at: 0, isFailed: random() < failed }], wait: gap * (0.6 + random() * 0.8) };
}

/** 움직임을 줄였을 때: 점을 물길 위에 고르게 세워 둔다. */
export function stillDrops({ gap, failed }: Pace): Drop[] {
  if (gap === null) return [];
  const amount = Math.max(1, Math.min(MOST_STILL, Math.round(2.4 / gap)));
  const failures = failed > 0 ? Math.max(1, Math.round(amount * failed)) : 0;
  return Array.from({ length: amount }, (_, i) => ({ at: (i + 0.8) / (amount + 0.6), isFailed: i < failures }));
}

const PROBE = { everyMs: 9000, travelMs: 1600 };

/** 앱이 사이트를 확인하는 신호가 물길의 어디에 있나. 쉬는 동안은 null */
export function probeAt(now: number): number | null {
  const at = (now % PROBE.everyMs) / PROBE.travelMs;
  return at > 1 ? null : at;
}
