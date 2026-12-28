import { describe, expect, test } from "vitest";
import type { CountedHour } from "../../../docs/stage1/contracts/screen.ts";
import { radiiOf, shapesOf, ticksOf } from "./ring.ts";

const START = Date.parse("2026-01-01T05:00:00Z");
const at = (minute: number): string => new Date(START + minute * 60_000).toISOString();
const hourOf = (requests: (number | null)[], more: Partial<CountedHour> = {}): CountedHour => ({
  place: "a", start: at(0), stepSec: 60, requests, failed: requests.map((one) => (one === null ? null : 0)), readTo: at(60), usualPerMinute: 10, isAsUsual: true, ...more,
});
const minutes = (value: (i: number) => number | null): (number | null)[] => Array.from({ length: 60 }, (_, i) => value(i));

describe("ticks of an hour", () => {
  test("a usual minute reaches the circle, a busier one more, a quieter one less, and none leaves the ring", () => {
    const ticks = ticksOf(hourOf(minutes((i) => [10, 20, 5, 10_000][i] ?? 10)), false);
    expect(ticks).toHaveLength(60);
    expect(ticks[0]!.length).toBe(1);
    expect(ticks[1]!.length).toBeGreaterThan(1);
    expect(ticks[2]!.length).toBeLessThan(1);
    expect(ticks[3]!.length).toBeLessThan(1.6);
  });

  test("nobody came, not read yet and never read are three different things", () => {
    const hour = hourOf(minutes((i) => (i === 3 ? null : i >= 57 ? null : 0)), { readTo: at(57) });
    const ticks = ticksOf(hour, false);
    expect(ticks).toHaveLength(57);
    expect(ticks[0]!.kind).toBe("none");
    expect(ticks[3]!.kind).toBe("lost");
    // While the place can't be read, what is missing isn't on its way.
    expect(ticksOf(hour, true).slice(-3).map(({ kind }) => kind)).toEqual(["lost", "lost", "lost"]);
  });

  test("three requests in an hour are three ticks of an ordinary length among dots, also before the usual is known", () => {
    const requests = minutes((i) => ([5, 20, 44].includes(i) ? 1 : 0));
    for (const usualPerMinute of [null, 0.05]) {
      const came = ticksOf(hourOf(requests, { usualPerMinute }), false).filter(({ kind }) => kind === "count");
      expect(came.map(({ length }) => length)).toEqual([1, 1, 1]);
    }
  });

  test("one failure among many is no trouble of its minute, a share of them is", () => {
    const failed = minutes((i) => [1, 5, 2][i] ?? 0);
    const ticks = ticksOf(hourOf(minutes((i) => (i === 2 ? 100 : 10)), { failed }), false);
    expect(ticks.slice(0, 3).map((one) => one.failed)).toEqual([0, 0.5, 0]);
  });

  test("where a few come, the only request of a minute is seen to fail", () => {
    const few = minutes((i) => ([5, 20, 44].includes(i) ? 1 : 0));
    expect(ticksOf(hourOf(few, { failed: few, usualPerMinute: 0.05 }), false).filter(({ failed }) => failed === 1)).toHaveLength(3);
  });

  test("nothing is held against a usual that the hour isn't known to keep to", () => {
    const half = hourOf(minutes(() => 5), { usualPerMinute: 10, isAsUsual: false });
    expect(ticksOf(half, false).every(({ length }) => length === 1)).toBe(true);
    expect(ticksOf({ ...half, isAsUsual: true }, false).every(({ length }) => length < 1)).toBe(true);
  });

  test("the ring closes but for the piece that parts now from an hour ago", () => {
    const ticks = ticksOf(hourOf(minutes(() => 10)), false);
    expect(ticks.at(-1)!.to - ticks[0]!.from).toBeCloseTo((Math.PI * 2 * 60) / 64);
    expect([ticks[0]!.age, ticks.at(-1)!.age]).toEqual([0, 1]);
  });

  test("coarser times fill the same ring, and of two whole hours only the last read one is shown", () => {
    const five = ticksOf(hourOf(Array.from({ length: 12 }, () => 50), { stepSec: 300 }), false);
    expect(five.at(-1)!.to - five[0]!.from).toBeCloseTo((Math.PI * 2 * 60) / 64);
    expect(ticksOf(hourOf([600, null], { stepSec: 3600 }), false)).toHaveLength(1);
  });

  test("at a full hour both hours are counted, and the newer one is shown with what failed in it", () => {
    const [tick, ...others] = ticksOf(hourOf([100, 1000], { stepSec: 3600, failed: [0, 500], readTo: at(120) }), false);
    expect(others).toEqual([]);
    expect(tick).toMatchObject({ time: START + 3_600_000, until: START + 7_200_000, failed: 0.5 });
  });
});

describe("shapes of a tick", () => {
  const R = 60;
  const kindsOf = (hour: CountedHour): string[] => shapesOf(ticksOf(hour, false)[0]!, R).map(({ kind }) => kind);
  test("each kind has a shape of its own", () => {
    expect(kindsOf(hourOf(minutes(() => 0)))).toEqual(["dot"]);
    expect(kindsOf(hourOf(minutes(() => 10)))).toEqual(["line"]);
    expect(kindsOf(hourOf(minutes(() => null)))).toEqual(["hollow"]);
    expect(kindsOf(hourOf(minutes(() => 10), { failed: minutes(() => 5) }))).toEqual(["line", "failed"]);
    expect(kindsOf(hourOf(minutes(() => 10), { failed: minutes(() => 10) }))).toEqual(["failed"]);
    expect(kindsOf(hourOf(Array.from({ length: 12 }, () => 50), { stepSec: 300 }))).toEqual(["band"]);
  });

  test("every number in a shape is one, and it stays on the plate", () => {
    for (const size of [40, 60, 86]) {
      const { inner, thick } = radiiOf(size);
      expect(inner).toBeGreaterThan(0);
      expect(inner + 1.6 * thick).toBeLessThan(size * 1.12);
      for (const tick of ticksOf(hourOf(minutes((i) => i)), false)) for (const { d } of shapesOf(tick, size)) expect(d).not.toMatch(/NaN|Infinity/);
    }
  });
});
