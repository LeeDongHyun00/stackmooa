import { describe, expect, test } from "vitest";
import type { CountedHour, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { speechFor, withNames } from "../../i18n/texts.ts";
import { homeOf, stepOf, TESTED } from "../../test/home.ts";
import { answerOf } from "../lead/answer.ts";
import { barsOf, nowOf } from "./now.ts";

const START = "2026-12-15T06:00:00Z";
const hourOf = (requests: (number | null)[], failed: (number | null)[], readTo: string): CountedHour =>
  ({ place: "functions@r1", start: START, stepSec: 60, requests, failed, readTo, usualPerMinute: null, isAsUsual: false });
const leadOf = (snapshot: HomeSnapshot) => {
  const lead = answerOf(snapshot, withNames(speechFor("en"), [...snapshot.groups, ...snapshot.nodes])).lead;
  return lead && nowOf(snapshot, lead);
};

describe("the hour in bars", () => {
  const hour = hourOf([4, null, 0, null], [1, null, null, null], "2026-12-15T06:03:00Z");

  test("nobody came, not read and not read yet are three different things", () => {
    expect(barsOf(hour, false)).toEqual([
      { kind: "read", requests: 4, failed: 1 }, { kind: "lost", requests: 0, failed: 0 }, { kind: "read", requests: 0, failed: 0 }, { kind: "later", requests: 0, failed: 0 },
    ]);
  });

  test("while a place can't be read, what is missing at the end is not on its way", () => {
    expect(barsOf(hour, true).map((one) => one.kind)).toEqual(["read", "lost", "read", "lost"]);
  });
});

describe("the large number", () => {
  test("has its period, its counts and the value before, and the failures of the hour", () => {
    const now = leadOf(homeOf(stepOf("deploy-regression", 3)))!;
    expect([now.value, now.counts]).toEqual(["24%", "30 of 124 requests"]);
    expect(now.label).toMatch(/over 10 minutes/);
    expect(now.before).toMatch(/^Before the deploy .* 0%$/);
    expect(now.bars!.reduce((sum, one) => sum + one.failed, 0)).toBeGreaterThanOrEqual(30);
  });

  test("no scene shows bars without a failure in them, or for a problem that counts something else", () => {
    let shown = 0;
    for (const { steps } of TESTED) for (const step of steps) {
      const snapshot = homeOf(step);
      const now = leadOf(snapshot);
      if (now?.bars) shown += 1;
      if (now?.bars) expect(now.bars.some((one) => one.failed > 0)).toBe(true);
      if (now) expect(now.counts ?? now.before).toBeTruthy();
    }
    expect(shown).toBeGreaterThan(0);
  });
});
