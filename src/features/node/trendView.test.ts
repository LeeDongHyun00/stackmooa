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

test("값이 하나도 없어도 지표의 이름으로 단위를 안다", () => {
  const units: Record<string, string> = { ratio: "percent", hours: "duration" };
  for (const { name, unit } of vocabulary.metrics.filter((one) => one.unit !== "bool")) {
    expect([name, unitOf({ metric: name, current: null, usual: null, perDay: null })]).toEqual([name, units[unit] ?? unit]);
  }
});

test("1시간을 센 평소는 한 칸의 몫으로 나눠 긋고, 잰 값의 평소는 그대로 긋는다", () => {
  expect(viewOf(trend()).usual).toBe(20);
  expect(viewOf(trend({ metric: "http.latency_ms", current: { type: "ms", value: 130 }, usual: { type: "ms", value: 140 }, windowSec: 300 })).usual).toBe(140);
  expect(viewOf(trend({ metric: "db.connections", windowSec: null, usual: { type: "count", value: 13 } })).usual).toBe(13);
});

test("눈금은 평소까지 담고, 비율은 늘 100%까지다", () => {
  expect(viewOf(trend()).top).toBe(20);
  expect(viewOf(trend({ usual: null, values: [3, 7, null] })).top).toBe(7);
  expect(viewOf(trend({ usual: null, values: [0, 0] })).top).toBe(1);
  expect(viewOf(trend({ current: { type: "percent", value: 0.2 }, usual: null, windowSec: null, values: [0.1, 0.2] })).top).toBe(1);
});

test("못 읽은 칸은 0이 아니라 모름이고, 마지막으로 읽은 때를 안다", () => {
  const view = viewOf(trend({ values: [5, null, 7, null] }));
  expect([view.low, view.high, view.hasGap, view.isCut]).toEqual([5, 7, true, true]);
  expect(view.readUntil).toBe(Date.parse("2026-12-15T05:03:00Z"));
  const none = viewOf(trend({ values: [null, null] }));
  expect([none.low, none.high, none.readUntil]).toEqual([null, null, null]);
});

test("하루에 몇 번 읽는 값만 드물게 읽는 값이다", () => {
  expect([60, 300, 3600, 86400].map((stepSec) => viewOf(trend({ stepSec })).isSlow)).toEqual([false, false, true, true]);
});

test("너무 조금 바뀐 것은 늘었다고 하지 않는다", () => {
  const { show } = speechFor("ko");
  expect(growthOf(null, show)).toBeNull();
  expect(growthOf({ type: "bytes", value: 1000 }, show)).toEqual({ way: "flat" });
  expect(growthOf({ type: "bytes", value: 8 * 1024 ** 2 }, show)).toMatchObject({ way: "up" });
  expect(growthOf({ type: "percent", value: -0.02 }, show)).toEqual({ way: "down", by: { type: "percent", value: 0.02 } });
});

test("데모의 모든 값은 눈금 안에 있다", () => {
  for (const demo of DEMOS) for (const step of demo.steps) for (const detail of step.expected.details) for (const one of detail.trends) {
    const view = viewOf(one);
    expect(Math.max(0, view.high ?? 0, view.usual ?? 0)).toBeLessThanOrEqual(view.top);
  }
});
