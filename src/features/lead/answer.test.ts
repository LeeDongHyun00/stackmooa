import { describe, expect, test } from "vitest";
import type { Finding, HomeSnapshot, PlaceHour, TargetDetail } from "../../../docs/stage1/contracts/screen.ts";
import { speechFor, withNames } from "../../i18n/texts.ts";
import { detailOf, homeOf, TESTED, stepOf } from "../../test/home.ts";
import { answerOf, hourContent, meaningOf, problemContent } from "./answer.ts";
import { minuteChart, sourcesOf } from "./chart.ts";
import { canFold, sortFindings } from "./findings.ts";

const at = (id: string, step: number): HomeSnapshot => homeOf(stepOf(id, step));
const named = (snapshot: HomeSnapshot) => withNames(speechFor("ko"), [...snapshot.groups, ...snapshot.nodes]);
const answer = (snapshot: HomeSnapshot) => answerOf(snapshot, named(snapshot));
const calm = at("normal", 0);
const deploy = at("deploy-regression", 3);

describe("the mark beside the sentence", () => {
  test("a tick stands only beside a calm sentence, and never when hours are missing", () => {
    for (const scene of TESTED) for (const step of scene.steps) {
      const snapshot = homeOf(step);
      expect([scene.id, answer(snapshot).mark === "ok"]).toEqual([scene.id, snapshot.headline.tone === "calm"]);
    }
    const missed = { ...calm, headline: { ...calm.headline, detail: { key: "headline.off_gap", params: { duration: { type: "duration" as const, value: 7200 } } } } };
    expect(answer(missed).mark).toBeNull();
  });

  test("too little to judge is not the same as could not be read", () => {
    expect([answer(at("few-requests", 1)).mark, answer(at("pause-risk", 0)).mark]).toEqual(["undecided", "undecided"]);
    expect([answer(at("lost-connection", 1)).mark, answer(at("lost-connection", 2)).mark]).toEqual(["unknown", "unknown"]);
  });

  test("without any connection the whole field is grey", () => {
    expect(answer(at("lost-connection", 2)).tone).toBe("blind");
  });
});

describe("a problem", () => {
  test("no scene loses a counted problem, a doubt, or a further problem", () => {
    for (const scene of TESTED) for (const step of scene.steps) {
      const snapshot = homeOf(step);
      const { lead, others } = answer(snapshot);
      const open = snapshot.findings.filter((one) => one.status === "open" && one.foldedAt === null);
      const shown = [...(lead ? [lead] : []), ...others];
      expect(new Set(shown.map((one) => one.finding))).toEqual(new Set(open));
      for (const { finding, doubts, number } of shown) {
        expect(doubts.length > 0).toBe(finding.doubt !== null || finding.unconfirmedSince !== null);
        expect(number === null).toBe(finding.evidence.length === 0);
      }
    }
  });

  test("the time of the deploy is said where the value before it is given", () => {
    const { number } = problemContent(deploy, deploy.findings[0]!, named(deploy));
    // The time of the computer that runs the test
    const time = new Intl.DateTimeFormat("ko", { hour: "numeric", minute: "2-digit" }).format(new Date("2026-12-15T06:01:00Z"));
    expect(number?.compare?.label).toBe(`배포(${time}) 전`);
    expect(number?.label).toBe("에러 비율 · 10분 동안");
  });

  test("the gravest comes first, and a problem that ended and came back is another one", () => {
    const [first] = deploy.findings;
    const again: Finding = { ...first!, startedAt: "2026-12-15T06:10:00Z", severity: "warning" };
    const { lead, open } = sortFindings({ ...deploy, findings: [again, first!] });
    expect(lead).toBe(first);
    expect(open).toEqual([first, again]);
  });

  test("a danger or a question cannot be put away", () => {
    const [first] = at("pause-risk", 1).findings;
    expect(canFold(first!)).toBe(true);
    expect(canFold({ ...first!, severity: "critical" })).toBe(false);
    expect(canFold(at("open-table", 2).findings.find((one) => one.severity === "warning")!)).toBe(false);
  });
});

describe("the hour of a place", () => {
  const hour = (change: Partial<PlaceHour>): string => hourContent({ ...calm.glance.hour!, ...change }, named(calm)).line;
  test("says how much of the hour was read, and never calls failures that nobody read none", () => {
    const { requests } = calm.glance.hour!;
    expect(hour({})).toMatch(/1시간 동안 요청 [\d,]+건, 실패 1건$/);
    expect(hour({ requests: requests.map((one, i) => (i < 30 ? null : one)) })).toContain("확인한 30분 동안");
    expect(hour({ requests: requests.map(() => 0) })).toContain("요청이 없었어요");
    expect(hour({ failures: null })).not.toContain("실패");
    const half = hour({ failures: null, requests: requests.map((one, i) => (i < 30 ? null : one)) });
    expect(half).toContain("확인한 30분 동안");
    expect(half).not.toContain("실패");
  });
});

test("another number is no other meaning. Another sentence or a further problem is.", () => {
  const said = meaningOf(deploy);
  expect(meaningOf({ ...deploy, asOf: "2026-12-15T07:00:00Z", edges: [] })).toBe(said);
  expect(meaningOf({ ...deploy, findings: [...deploy.findings, { ...deploy.findings[0]!, id: "x" }] })).not.toBe(said);
  expect(meaningOf(calm)).not.toBe(said);
});

describe("the chart of a problem", () => {
  const [finding] = deploy.findings;
  const details = (change: (detail: TargetDetail) => TargetDetail = (one) => one): TargetDetail[] => sourcesOf(finding!).map(({ target }) => change(detailOf(stepOf("deploy-regression", 3), target)!));

  test("shows the failures as a part of the requests, and the deploy between them", () => {
    const chart = minuteChart(finding!, details(), deploy)!;
    expect(chart.failure).toBe("http.server_errors");
    expect(chart.bars.every((one) => one.failed <= one.count)).toBe(true);
    expect(chart.deployedAt).toBeGreaterThan(chart.from);
    const before = chart.bars.filter((one) => one.at < chart.deployedAt!);
    expect(before.length).toBeGreaterThan(0);
  });

  test("a minute whose failures are unknown stays empty, and too few minutes give no chart", () => {
    const cut = (keep: number) => details((one) => ({ ...one, trends: one.trends.map((trend) => (trend.metric === "http.server_errors" ? { ...trend, values: trend.values.map((value, i) => (i < trend.values.length - keep ? null : value)) } : trend)) }));
    expect(minuteChart(finding!, cut(12), deploy)!.bars.length).toBeLessThanOrEqual(12);
    expect(minuteChart(finding!, cut(3), deploy)).toBeNull();
    expect(minuteChart(finding!, [], deploy)).toBeNull();
  });
});
