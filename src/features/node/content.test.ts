import { expect, test } from "vitest";
import type { TargetDetail } from "../../../docs/stage1/contracts/screen.ts";
import { speechFor } from "../../i18n/texts.ts";
import { DEMOS, detailOf, homeOf } from "../../test/home.ts";
import { detailSections } from "./content.ts";

const EVERY = DEMOS.flatMap((demo) => demo.steps.flatMap((step) => {
  const snapshot = homeOf(step);
  return snapshot.nodes.flatMap(({ id }) => {
    const detail = detailOf(step, id);
    return detail ? [{ snapshot, detail }] : [];
  });
}));
const speech = speechFor("ko");
const typesOf = (detail: TargetDetail, asOf: string): string[] => detailSections(detail, { asOf, receivedAt: asOf, isOld: false }, speech).map(({ type }) => type);

test("no trend, list, fact or watched item is dropped", () => {
  for (const { snapshot: { asOf }, detail } of EVERY) {
    const sections = detailSections(detail, { asOf, receivedAt: asOf, isOld: false }, speech);
    const countOf = (type: string): number => sections.reduce((sum, one) => sum + (one.type === type && "rows" in one ? one.rows.length : 0), 0);
    expect([countOf("trends"), countOf("facts"), countOf("watching"), sections.filter(({ type }) => type === "list").length])
      .toEqual([detail.trends.length, detail.facts.length, detail.coverage.length, detail.lists.length]);
  }
});

test("what cannot be read comes first, otherwise the values do", () => {
  const { detail, snapshot: { asOf } } = EVERY.find((one) => one.detail.trends.length > 0 && one.detail.coverage.length > 0 && one.detail.coverage.every(({ capability, reading }) => capability === "on" && reading === "ok"))!;
  const unread = { ...detail, coverage: detail.coverage.map((row) => ({ ...row, reading: "unavailable" as const })) };
  expect(typesOf(unread, asOf)[0]).toBe("watching");
  expect(typesOf(detail, asOf)[0]).toBe("trends");
  expect(typesOf(detail, asOf)).toContain("watching");
});

test("an item that cannot be read now is unknown, whatever was said of it before", () => {
  const { detail, snapshot: { asOf } } = EVERY.find((one) => one.detail.coverage.length > 0)!;
  const coverage = detail.coverage.slice(0, 1).map((row) => ({ ...row, capability: "on" as const, reading: "unavailable" as const, reason: "timeout" as const, verdict: "clear" as const, verdictReason: null }));
  const section = detailSections({ ...detail, coverage }, { asOf, receivedAt: asOf, isOld: false }, speech).find((one) => one.type === "watching")!;
  expect(section.rows[0]).toMatchObject({ isUnread: true, word: speech.t("reading.unavailable") });
  expect(section.rows[0]!.notes[0]).toContain(speech.t("reason.timeout"));
});
