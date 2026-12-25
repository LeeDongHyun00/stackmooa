import { expect, test } from "vitest";
import vocabulary from "../../../docs/stage1/registry/vocabulary.json";
import type { Trend } from "../../../docs/stage1/contracts/screen.ts";
import { speechFor } from "../../i18n/texts.ts";
import { DEMOS } from "../../test/home.ts";
import { growthOf, unitOf, viewOf } from "./trendView.ts";

const trend = (change: Partial<Trend> = {}): Trend => ({
  metric: "http.requests", label: { key: "metric.http.requests" }, current: { type: "count", value: 600 }, windowSec: 3600, usual: { type: "count", value: 1200 },
  start: "2026-12-15T05:00:00Z", stepSec: 60, values: Array.from({ length: 60 }, () => 10), perDay: null, quality: "measured", ...change,
});

test("the unit follows from the name of the metric even without any value", () => {
  const units: Record<string, string> = { ratio: "percent", hours: "duration" };
  for (const { name, unit } of vocabulary.metrics.filter((one) => one.unit !== "bool")) {
    expect([name, unitOf({ metric: name, current: null, usual: null, perDay: null })]).toEqual([name, units[unit] ?? unit]);
  }
});

test("the usual count of an hour is divided among its steps, a usual measure is drawn as it is", () => {
  expect(viewOf(trend()).usual).toBe(20);
  expect(viewOf(trend({ metric: "http.latency_ms", current: { type: "ms", value: 130 }, usual: { type: "ms", value: 140 }, windowSec: 300 })).usual).toBe(140);
  expect(viewOf(trend({ metric: "db.connections", windowSec: null, usual: { type: "count", value: 13 } })).usual).toBe(13);
});

test("the scale holds the usual value, and a share always goes up to 100 %", () => {
  expect(viewOf(trend()).top).toBe(20);
  expect(viewOf(trend({ usual: null, values: [3, 7, null] })).top).toBe(7);
  expect(viewOf(trend({ usual: null, values: [0, 0] })).top).toBe(1);
  expect(viewOf(trend({ current: { type: "percent", value: 0.2 }, usual: null, windowSec: null, values: [0.1, 0.2] })).top).toBe(1);
});

test("a step that was not read is unknown and not 0, and the last read time is known", () => {
  const view = viewOf(trend({ values: [5, null, 7, null] }));
  expect([view.low, view.high, view.hasGap, view.isCut]).toEqual([5, 7, true, true]);
  expect(view.readUntil).toBe(Date.parse("2026-12-15T05:03:00Z"));
  const none = viewOf(trend({ values: [null, null] }));
  expect([none.low, none.high, none.readUntil]).toEqual([null, null, null]);
});

test("only what is read a few times a day is slow", () => {
  expect([60, 300, 3600, 86400].map((stepSec) => viewOf(trend({ stepSec })).isSlow)).toEqual([false, false, true, true]);
});

test("a change too small to show is no growth", () => {
  const { show } = speechFor("ko");
  expect(growthOf(null, show)).toBeNull();
  expect(growthOf({ type: "bytes", value: 1000 }, show)).toEqual({ way: "flat" });
  expect(growthOf({ type: "bytes", value: 8 * 1024 ** 2 }, show)).toMatchObject({ way: "up" });
  expect(growthOf({ type: "percent", value: -0.02 }, show)).toEqual({ way: "down", by: { type: "percent", value: 0.02 } });
});

test("every value of the demos fits its scale", () => {
  for (const demo of DEMOS) for (const step of demo.steps) for (const detail of step.expected.details) for (const one of detail.trends) {
    const view = viewOf(one);
    expect(Math.max(0, view.high ?? 0, view.usual ?? 0)).toBeLessThanOrEqual(view.top);
  }
});
