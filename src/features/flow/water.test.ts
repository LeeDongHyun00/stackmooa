import { describe, expect, test } from "vitest";
import type { EdgeFlow } from "../../../docs/stage1/contracts/screen.ts";
import { advance, MOST_DROPS, paceOf, probeAt, startStream, stillDrops, type Stream } from "./water.ts";

const flow = (change: Partial<EdgeFlow> = {}): EdgeFlow => ({ edge: "a>b", perMinute: 12, errorRatio: 0, latencyMs: 80, windowSec: 300, failing: false, slow: false, basis: "measured", ...change });
const half = () => 0.5;
const run = (change: Partial<EdgeFlow>, seconds: number, random = half): Stream => {
  const pace = paceOf(flow(change), 210);
  let stream = startStream(random);
  for (let i = 0; i < seconds * 60; i += 1) stream = advance(stream, pace, 1 / 60, random);
  return stream;
};

describe("흐르는 점", () => {
  test.each([null, 0])("요청 수가 %s이면 점이 없다", (perMinute) => {
    expect(run({ perMinute }, 30).drops).toEqual([]);
    expect(stillDrops(paceOf(flow({ perMinute }), 210))).toEqual([]);
  });

  test("요청이 많으면 촘촘하고, 느리면 천천히 간다", () => {
    expect(paceOf(flow({ perMinute: 100 }), 210).gap!).toBeLessThan(paceOf(flow(), 210).gap!);
    expect(paceOf(flow({ slow: true }), 210).travel).toBeCloseTo(paceOf(flow(), 210).travel * 3.4);
    expect(paceOf(flow({ latencyMs: 900 }), 210).travel).toBeGreaterThan(paceOf(flow(), 210).travel);
  });

  test("요청이 아무리 많아도 한 물길의 점은 정한 수 안팎이다", () => {
    const { drops } = run({ perMinute: 1e9, slow: true }, 60);
    expect(drops.length).toBeGreaterThan(MOST_DROPS * 0.8);
    expect(drops.length).toBeLessThanOrEqual(MOST_DROPS * 1.1);
  });

  test("실패로 칠한 물길에만 마름모가 있고, 비율이 낮아도 보인다", () => {
    expect(paceOf(flow({ errorRatio: 0.02 }), 210).failed).toBe(0);
    expect(paceOf(flow({ errorRatio: 0.02, failing: true }), 210).failed).toBe(0.12);
    expect(paceOf(flow({ errorRatio: null, failing: true }), 210).failed).toBe(0.12);
    expect(run({ failing: true, errorRatio: 1 }, 5).drops.every((drop) => drop.isFailed)).toBe(true);
    expect(stillDrops(paceOf(flow({ failing: true, errorRatio: 0.05 }), 210)).filter((drop) => drop.isFailed)).toHaveLength(1);
  });

  test("멈춘 그림의 점은 물길 안에 고르게 있다", () => {
    const drops = stillDrops(paceOf(flow({ perMinute: 1e9 }), 210));
    expect(drops).toHaveLength(9);
    expect(drops.every(({ at }) => at > 0 && at < 1)).toBe(true);
  });

  test("앱의 확인 신호는 가끔만 지나간다", () => {
    expect(probeAt(800)).toBe(0.5);
    expect(probeAt(5000)).toBeNull();
  });
});
