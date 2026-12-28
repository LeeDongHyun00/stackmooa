import { describe, expect, test } from "vitest";
import type { Finding, HomeSnapshot, UnreadPlace } from "../../../docs/stage1/contracts/screen.ts";
import { speechFor, withNames } from "../../i18n/texts.ts";
import { homeOf, stepOf, TESTED } from "../../test/home.ts";
import { problemContent } from "../lead/answer.ts";
import { readRow, calmRows, furtherRow, unreadRows } from "./facts.ts";

const at = (demo: string, step: number): HomeSnapshot => homeOf(stepOf(demo, step - 1));
const speechOf = (snapshot: HomeSnapshot, locale: "ko" | "en" = "en") => withNames(speechFor(locale), [...snapshot.groups, ...snapshot.nodes]);
const lost = at("lost-connection", 2);
const unreadOf = (change: (one: UnreadPlace, i: number) => UnreadPlace) => {
  const snapshot = { ...lost, glance: { ...lost.glance, unread: lost.glance.unread.map(change) } };
  return unreadRows(snapshot, speechOf(snapshot)).map((one) => one.text);
};

describe("places that can't be read", () => {
  test("share a row when they say the same, with the reason and since when", () => {
    const [row, meaning, ...more] = unreadOf((one) => one);
    expect(row).toMatch(/^Data API, .*No answer\. Unknown since \d+:59/);
    expect(meaning).toBe("We can't tell yet whether those places are broken");
    expect(more).toEqual([]);
  });

  test("nobody invents since when, and an earlier day is named", () => {
    expect(unreadOf((one) => ({ ...one, since: null }))[0]).toMatch(/No answer$/);
    expect(unreadOf((one, i) => (i === 0 ? { ...one, since: "2026-12-10T10:00:00Z" } : one))[0]).toMatch(/^Data API\. No answer\. Unknown since December 10, \d+:00.[AP]M$/);
  });

  test("every scene with one says so, and no other does", () => {
    for (const locale of ["ko", "en"] as const) for (const { steps } of TESTED) for (const step of steps) {
      const snapshot = homeOf(step);
      const rows = unreadRows(snapshot, speechOf(snapshot, locale));
      expect(rows.length > 0).toBe(snapshot.glance.unread.length > 0);
      for (const { place } of snapshot.glance.unread) expect(rows.map((one) => one.text).join()).toContain(speechOf(snapshot, locale).nameOf(place));
    }
  });
});

describe("when each provider was last read in full", () => {
  test("is told for each of them, and one that was never read whole says so", () => {
    expect(readRow(lost, speechOf(lost))[0]?.text).toMatch(/^Vercel 10 seconds ago · Supabase 5 minutes/);
    const unknown = at("places-unknown", 1);
    expect(readRow(unknown, speechOf(unknown))[0]?.text).toMatch(/^Vercel never · /);
    const now = { ...lost, monitor: { ...lost.monitor, providers: [{ provider: "vercel" as const, lastCheckedAt: lost.asOf }] } };
    expect(readRow(now, speechOf(now))[0]?.text).toBe("Vercel just now");
    expect(readRow({ ...lost, monitor: { ...lost.monitor, providers: [] } }, speechOf(lost))).toEqual([]);
  });
});

test("a calm day names its last deployment, with its day if that is not today, and calls a rollback one", () => {
  const calm = at("normal", 3);
  const live = calm.timeline.find((one) => one.kind === "deployment.live")!;
  const textOf = (timeline: HomeSnapshot["timeline"]) => calmRows({ ...calm, timeline }, null, speechOf(calm)).map((one) => one.text);
  expect(textOf([{ ...live, at: "2026-12-14T06:00:00Z" }, live])).toEqual([expect.stringMatching(/^\d+:01.[AP]M · A new deploy went live$/)]);
  expect(textOf([{ ...live, at: "2026-12-10T06:00:00Z", message: { key: "event.deployment.rolled_back" } }])).toEqual([expect.stringMatching(/^December 10, \d+:00.[AP]M · Rolled back to an earlier deploy$/)]);
  expect(textOf([])).toEqual([]);
});

test("a token that ends says what ends with it. Other problems keep to their title", () => {
  const snapshot = at("deploy-regression", 4);
  const speech = speechOf(snapshot);
  const node = { type: "node", value: snapshot.groups[1]!.id } as const;
  const token: Finding = {
    ...snapshot.findings[0]!, ruleId: "a-6.token-expiring", nature: "preventive", severity: "info",
    title: { key: "rule.a-6.token-expiring.title", params: { node, days: { type: "duration", value: 6 * 86_400 } } }, impact: { key: "rule.a-6.token-expiring.impact" }, evidence: [],
  };
  expect(furtherRow(problemContent(snapshot, token, speech)).text).toMatch(/^The Supabase token expires in 6 days\. After that we can't tell you about problems here/);
  const other = problemContent(snapshot, snapshot.findings[0]!, speech);
  expect(furtherRow(other).text).toBe(other.title);
});

test("a calm service says how long the usual is still being learnt, and nothing once it is", () => {
  const calm = at("normal", 1);
  const usualOf = (learningDaysLeft: number | null) => calmRows({ ...calm, monitor: { ...calm.monitor, learningDaysLeft } }, null, speechOf(calm)).find((one) => one.name === "Usual")?.text;
  expect(usualOf(6)).toMatch(/^Still learning\. It takes at least 6 days more/);
  expect(usualOf(null)).toBeUndefined();
});
