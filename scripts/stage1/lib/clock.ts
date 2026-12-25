// PC 시계가 어긋나도 서버 시각에 맞춰 판단한다(1-4). 공급자 응답의 Date 머리말과 견준다.

/** Below this the clock of the PC counts as right, so whatever compares its times with those of a provider must look this far around them. */
export const TOLERATED_SEC = 120;

export interface ClockSample { pc: number; server: number }

/** PC가 서버보다 몇 초 빠른가. 한두 번의 느린 응답에 흔들리지 않게 가운데 값을 쓴다. 2분 안이면 0이다. */
export function skewOf(samples: ClockSample[]): number {
  if (!samples.length) return 0;
  const sorted = samples.map(({ pc, server }) => pc - server).sort((a, b) => a - b);
  const middle = sorted[Math.floor(sorted.length / 2)]!;
  return Math.abs(middle) <= TOLERATED_SEC ? 0 : middle;
}

/** 엔진과 저장이 쓰는 "지금" */
export const correctedNow = (pcNow: number, skewSec: number): number => pcNow - skewSec;
