import { expect, test } from "vitest";
import type { TargetDetail } from "../../../docs/stage1/contracts/screen.ts";
import { speechFor, withNames } from "../../i18n/texts.ts";
import { DEMOS, detailOf, homeOf } from "../../test/home.ts";
import { cardContent, detailSections } from "./content.ts";

const EVERY = DEMOS.flatMap((demo) => demo.steps.flatMap((step) => {
  const snapshot = homeOf(step);
  return snapshot.nodes.flatMap(({ id, kind }) => {
    const detail = detailOf(step, id);
    return detail ? [{ snapshot, id, kind, detail }] : [];
  });
}));
const speech = speechFor("ko");
const typesOf = (detail: TargetDetail, asOf: string): string[] => detailSections(detail, { asOf, receivedAt: asOf, isOld: false }, speech).map(({ type }) => type);

test("첫눈에는 상태의 말이나 값이 늘 있고, 사용자에게는 표시도 말도 까닭도 일도 없다", () => {
  expect(EVERY.length).toBeGreaterThan(100);
  for (const { snapshot, id, kind } of EVERY) {
    const { now, problems } = cardContent(snapshot, id, withNames(speech, snapshot.nodes));
    expect(now.summary).toBeTruthy();
    if (kind === "client") expect([now.mark, now.word, now.reason, now.cause, problems]).toEqual([null, null, null, null, []]);
    else expect(now.word).toBeTruthy();
  }
});

test("받은 추세, 목록, 상태, 항목이 하나도 빠지지 않는다", () => {
  for (const { snapshot: { asOf }, detail } of EVERY) {
    const sections = detailSections(detail, { asOf, receivedAt: asOf, isOld: false }, speech);
    const countOf = (type: string): number => sections.reduce((sum, one) => sum + (one.type === type && "rows" in one ? one.rows.length : 0), 0);
    expect([countOf("trends"), countOf("facts"), countOf("watching"), sections.filter(({ type }) => type === "list").length])
      .toEqual([detail.trends.length, detail.facts.length, detail.coverage.length, detail.lists.length]);
  }
});

test("읽지 못하는 항목이 있으면 맨 앞에, 다 읽고 있으면 값 뒤에 둔다", () => {
  const { detail, snapshot: { asOf } } = EVERY.find((one) => one.detail.trends.length > 0 && one.detail.coverage.length > 0 && one.detail.coverage.every(({ capability, reading }) => capability === "on" && reading === "ok"))!;
  const unread = { ...detail, coverage: detail.coverage.map((row) => ({ ...row, reading: "unavailable" as const })) };
  expect(typesOf(unread, asOf)[0]).toBe("watching");
  expect(typesOf(detail, asOf)[0]).toBe("trends");
  expect(typesOf(detail, asOf)).toContain("watching");
});

test("지금 읽지 못하는 항목은 앞선 판단이 괜찮았어도 확인 불가라고만 한다", () => {
  const { detail, snapshot: { asOf } } = EVERY.find((one) => one.detail.coverage.length > 0)!;
  const coverage = detail.coverage.slice(0, 1).map((row) => ({ ...row, capability: "on" as const, reading: "unavailable" as const, reason: "timeout" as const, verdict: "clear" as const, verdictReason: null }));
  const section = detailSections({ ...detail, coverage }, { asOf, receivedAt: asOf, isOld: false }, speech).find((one) => one.type === "watching")!;
  expect(section.rows[0]).toMatchObject({ isUnread: true, word: speech.t("reading.unavailable") });
  expect(section.rows[0]!.notes[0]).toContain(speech.t("reason.timeout"));
});
