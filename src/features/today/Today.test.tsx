import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { SpeechContext, speechFor, withNames } from "../../i18n/texts.ts";
import { DEMOS, homeOf, stepOf } from "../../test/home.ts";
import { Today } from "./Today.tsx";

const page = (snapshot: HomeSnapshot, onPick: (id: string) => void = () => undefined) => (
  <SpeechContext value={withNames(speechFor("ko"), [...snapshot.groups, ...snapshot.nodes])}><Today snapshot={snapshot} onPick={onPick} /></SpeechContext>
);
const over = homeOf(stepOf("deploy-regression", 4));
const marksIn = (container: HTMLElement): string[] => [...container.querySelectorAll(".mark")].map((one) => one.getAttribute("class")!);

test("기록이 없으면 없다고 말한다", () => {
  render(page(homeOf(stepOf("normal", 0))));
  expect(screen.getByText("아직 기록이 없어요")).toBeTruthy();
});

test("모든 데모의 기록을 받은 순서대로 빠짐없이 보인다", () => {
  for (const demo of DEMOS) for (const step of demo.steps) {
    const { container, unmount } = render(page(homeOf(step)));
    expect([...container.querySelectorAll("time")].map((one) => one.getAttribute("datetime"))).toEqual(step.expected.timeline.map(({ at }) => at));
    unmount();
  }
});

test("정상으로 돌아온 것을 확인한 일만 정상의 표시를 단다", () => {
  const ended = over.timeline.findIndex(({ kind }) => kind === "finding.resolved");
  expect(marksIn(render(page(over)).container)[ended]).toContain("mark-ok");
  const unsure = { ...over, findings: over.findings.map((finding) => ({ ...finding, recovery: null })) };
  expect(marksIn(render(page(unsure)).container)[ended]).toContain("closed");
  const again = { ...over, findings: over.findings.map((finding) => ({ ...finding, startedAt: "2026-12-15T09:00:00Z" })) };
  expect(marksIn(render(page(again)).container)[ended]).toContain("closed");
});

test("누르면 그 돌을 고르고, 화면에 없는 곳의 기록은 누를 수 없다", async () => {
  const picked: string[] = [];
  const { rerender } = render(page(over, (id) => picked.push(id)));
  await userEvent.click(screen.getAllByRole("button")[0]!);
  expect(picked).toEqual([over.timeline[0]!.target]);
  rerender(page({ ...over, nodes: [] }));
  expect(screen.queryByRole("button")).toBeNull();
  rerender(page({ ...over, nodes: over.nodes.map((node) => ({ ...node, presence: "absent" as const })) }));
  expect(screen.queryByRole("button")).toBeNull();
});

test("생긴 일은 위험도를 글자로도 읽어 준다", () => {
  const { container } = render(page(over));
  const spoken = [...container.querySelectorAll(".today-entry")].map((one) => one.querySelector(".today-state")?.textContent ?? null);
  const words = { critical: "위험. ", warning: "주의. ", info: "정보. " };
  expect(spoken).toEqual(over.timeline.map(({ kind, severity }) => (kind === "finding.resolved" ? null : words[severity])));
});
