// Dots that travel along the signs. They say nothing that the signs do not say. No dot ever leaves its road for longer than a blink,
// so that also a still picture shows on which roads something travels.

import { useEffect, type RefObject } from "react";
import { LANE, TURN } from "./signs.ts";

/** 24 pictures a second are enough for something this small. At the rate of a fast screen it would cost a third of a processor core. */
const PER_SECOND = 24;
export const BEAD = 7;
export type BeadKind = "ok" | "failing" | "slow" | "lasting";

/** Seconds for one round, and the part of it that the request takes. Everything after it is the answer. */
const PACE: Record<BeadKind, { round: number; request: number }> = {
  ok: { round: 2.8, request: 0.44 }, failing: { round: 2.8, request: 0.44 }, slow: { round: 5.4, request: 0.2 }, lasting: { round: 3.6, request: 0.5 },
};
const TURNING = 0.06;

/** Where the dot is, seen from the middle of the sign: out on the far side, round the turn, home on the near side. */
export function beadAt(kind: BeadKind, seconds: number, length: number): readonly [x: number, y: number] {
  const { round, request } = PACE[kind];
  const t = (((seconds / round) % 1) + 1) % 1;
  if (kind === "lasting") {
    const half = length / 2 - 4;
    return [t < request ? -half + (2 * half * t) / request : half - (2 * half * (t - request)) / (1 - request), 0];
  }
  const [near, far] = [-length / 2, length / 2 - TURN];
  if (t < request) return [near + ((far - near) * t) / request, -LANE];
  if (t < request + TURNING) {
    const angle = ((t - request) / TURNING - 0.5) * Math.PI;
    return [far + Math.cos(angle) * LANE, Math.sin(angle) * LANE];
  }
  return [far - ((far - near) * (t - request - TURNING)) / (1 - request - TURNING), LANE];
}

/** Dots of different roads do not march in step. */
const OFFSET = 0.83;

/** Moves every dot below `ref`. Stands still while the window is hidden, and does nothing when `isStill`. */
export function useBeads(ref: RefObject<HTMLElement | null>, isStill: boolean): void {
  useEffect(() => {
    if (isStill) return undefined;
    const draw = (): void => {
      if (document.hidden) return;
      const now = performance.now() / 1000;
      ref.current?.querySelectorAll<HTMLElement>(".bead").forEach((bead, i) => {
        const [x, y] = beadAt(bead.dataset["kind"] as BeadKind, now + i * OFFSET, Number(bead.dataset["length"]));
        bead.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)`;
      });
    };
    draw();
    const timer = setInterval(draw, 1000 / PER_SECOND);
    return () => clearInterval(timer);
  }, [ref, isStill]);
}
