import { describe, expect, test } from "vitest";
import type { CountedHour, Finding, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { speechFor, withNames } from "../../i18n/texts.ts";
import { homeOf, stepOf, TESTED } from "../../test/home.ts";
import { answerOf } from "../lead/answer.ts";
import { barsOf, nowOf } from "./now.ts";

const START = "2026-12-15T06:00:00Z";
const hourOf = (requests: (number | null)[], failed: (number | null)[], readTo: string): CountedHour =>
  ({ place: "functions@r1", start: START, stepSec: 60, requests, failed, readTo, usualPerMinute: null, isAsUsual: false });
const deploy = homeOf(stepOf("deploy-regression", 3));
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

describe("the hour in bars, further", () => {
  test("requests whose failures weren't read are not told as fine", () => {
    expect(barsOf(hourOf([4, 0], [null, null], "2026-12-15T07:00:00Z"), false).map((one) => one.kind)).toEqual(["unsure", "read"]);
  });
});

/** The same problem, with a change to the finding the headline speaks of */
const changed = (change: (one: Finding) => Finding): HomeSnapshot => {
  const id = answerOf(deploy, speechFor("en")).lead!.finding.id;
  return { ...deploy, findings: deploy.findings.map((one) => (one.id === id ? change(one) : one)) };
};

describe("the bars stand only beside a number they explain", () => {
  const place = answerOf(deploy, speechFor("en")).lead!.finding.targets[0]!;

  test("not where the number counts something else", () => {
    const other = changed((one) => ({ ...one, evidence: one.evidence.map((first, i) => (i === 0 ? { ...first, label: { key: "evidence.before_deploy" } } : first)) }));
    expect(leadOf(deploy)!.bars).not.toBeNull();
    expect(leadOf(other)!.bars).toBeNull();
  });

  test("not where the hour is that of another place", () => {
    expect(leadOf({ ...deploy, glance: { ...deploy.glance, hours: deploy.glance.hours.filter((one) => one.place !== place) } })!.bars).toBeNull();
  });

  test("and what is missing at the end is lost once the place can't be read", () => {
    const cut = { ...deploy.glance, hours: deploy.glance.hours.map((one) => (one.place !== place ? one : { ...one, requests: one.requests.with(-1, null), failed: one.failed.with(-1, null), readTo: new Date(Date.parse(one.start) + 59 * 60_000).toISOString() })) };
    const lastOf = (glance: HomeSnapshot["glance"]) => leadOf({ ...deploy, glance })!.bars!.at(-1)!.kind;
    expect(lastOf(cut)).toBe("later");
    expect(lastOf({ ...cut, unread: [{ place, reason: "network_down", since: null }] })).toBe("lost");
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
