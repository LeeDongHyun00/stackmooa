import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import type { TargetState } from "../../../docs/stage1/contracts/screen.ts";
import { homeOf, stepOf } from "../../test/home.ts";
import { NodeDrawer } from "./NodeDrawer.tsx";

const calm = homeOf(stepOf("normal", 0));
const id = calm.nodes.find(({ kind }) => kind === "vercel.functions")!.id;
const open = (change: Partial<TargetState> = {}) => render(<NodeDrawer serviceId="demo" target={id} onClose={() => undefined} snapshot={{ ...calm, states: calm.states.map((one) => (one.target === id ? { ...one, ...change } : one)) }} />).container;

test("무엇을 하는 곳인지와 지금 상태를 말한다", () => {
  const container = open();
  expect(screen.getByText("화면 뒤에서 일을 처리하는 코드예요.")).toBeTruthy();
  expect(container.querySelector(".mark-ok")).not.toBeNull();
});

test.each([
  [{ health: "critical" }, "mark-critical"],
  [{ health: "unknown", verdict: "unavailable", reason: "timeout" }, "mark-unknown"],
  [{ health: "ok", verdict: "not_applicable", reason: null }, null],
] as [Partial<TargetState>, string | null][])("%o인 곳에는 정상의 표시를 달지 않는다", (change, mark) => {
  expect(open(change).querySelector(".mark")?.getAttribute("class") ?? null).toEqual(mark && expect.stringContaining(mark));
});

test("상태를 받지 못한 곳은 확인하지 못했다고 말한다", () => {
  const { container } = render(<NodeDrawer serviceId="demo" target={id} onClose={() => undefined} snapshot={{ ...calm, states: [] }} />);
  expect(screen.getByText("확인 불가")).toBeTruthy();
  expect(container.querySelector(".mark-unknown")).not.toBeNull();
});
