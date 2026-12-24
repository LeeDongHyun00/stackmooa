import { act, render, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Finding, HomeSnapshot, TargetDetail, Trend } from "../../../docs/stage1/contracts/screen.ts";
import { homeOf, stepOf } from "../../test/home.ts";
import { answer, later } from "../../test/rust.ts";
import { barsOf, MinuteBars, seriesOf } from "./MinuteBars.tsx";

const snapshot = homeOf(stepOf("deploy-regression", 3));
const finding = snapshot.findings[0]!;
const end = Date.parse(snapshot.asOf);
const at = (minutes: number): string => new Date(end + minutes * 60_000).toISOString();

const trend = (metric: string, values: (number | null)[], change: Partial<Trend> = {}): Trend =>
  ({ metric, label: { key: `metric.${metric}` }, current: null, windowSec: null, usual: null, start: at(-values.length), stepSec: 60, values, perDay: null, quality: "measured", ...change });
const detail = (trends: Trend[]): TargetDetail =>
  ({ target: "functions@r1", label: { text: "함수" }, state: snapshot.states[0]!, trends, facts: [], lists: [], findings: [], coverage: [], consoleUrl: null });
const requests = Array.from({ length: 30 }, () => 10);
const errors = requests.map((_, i) => (i >= 25 ? 4 : 0));
const both = detail([trend("http.requests", requests), trend("http.server_errors", errors)]);
const show = (one: Finding = finding, home: HomeSnapshot = snapshot) => <MinuteBars serviceId="demo" finding={one} snapshot={home} />;

test("근거의 곳을 물어 1분마다 온 요청과 실패를 그리고, 배포한 때를 표시한다", async () => {
  const asked = answer({ target_detail: () => both });
  const { container } = render(show(finding, { ...snapshot, timeline: [{ ...snapshot.timeline[0]!, kind: "deployment.live", at: at(-6) }] }));
  await screen.findByText("1분마다 온 요청");
  expect(asked[0]).toEqual({ name: "target_detail", args: { serviceId: "demo", target: "functions@r1" } });
  expect(container.querySelectorAll(".lead-bar-fail").length).toBe(5);
  expect(screen.getByText("서버 에러")).toBeTruthy();
  expect(screen.getByText("배포")).toBeTruthy();
});

test("자료가 없거나 읽지 못하면 막대를 그리지 않는다", async () => {
  const asked = answer({ target_detail: () => { throw new Error("없음"); } });
  const { container } = render(show());
  await waitFor(() => expect(asked).toHaveLength(1));
  expect(container.innerHTML).toBe("");
});

test("요청을 근거로 들지 않은 문제는 묻지도 않는다", () => {
  const asked = answer();
  render(show({ ...finding, evidence: [] }));
  expect(asked).toHaveLength(0);
});

test("새 화면이 오면 다시 묻고, 답이 올 때까지 그리던 막대를 지우지 않는다", async () => {
  const next = later<TargetDetail>();
  const replies = [Promise.resolve(both), next.promise];
  const asked = answer({ target_detail: () => replies.shift()! });
  const { rerender } = render(show());
  await screen.findByText("1분마다 온 요청");
  rerender(show(finding, { ...snapshot, asOf: at(1) }));
  await waitFor(() => expect(asked).toHaveLength(2));
  expect(screen.getByText("1분마다 온 요청")).toBeTruthy();
});

test("답이 다음 화면보다 늦어도 그리고, 순서가 뒤바뀐 답은 버린다", async () => {
  const [first, second] = [later<TargetDetail>(), later<TargetDetail>()];
  const replies = [first.promise, second.promise];
  answer({ target_detail: () => replies.shift()! });
  const { rerender, container } = render(show());
  rerender(show(finding, { ...snapshot, asOf: at(1) }));
  await act(async () => second.resolve(both));
  expect(container.querySelectorAll(".lead-bar-fail").length).toBe(5);
  await act(async () => first.resolve(detail([])));
  expect(container.querySelectorAll(".lead-bar-fail").length).toBe(5);
});

test("1분 칸이 아니거나 읽은 값이 너무 적으면 그리지 않는다", () => {
  const source = seriesOf(finding)!;
  expect(barsOf(detail([trend("http.requests", requests, { stepSec: 300 })]), source, finding, snapshot)).toBeNull();
  expect(barsOf(detail([trend("http.requests", [null, null, ...requests.slice(0, 5)])]), source, finding, snapshot)).toBeNull();
});

test("읽지 못한 1분은 0이 아니라 빈칸이고, 화면의 지금보다 뒤의 값은 그리지 않는다", () => {
  const gappy = detail([trend("http.requests", [...requests, null, 10, 10, 10], { start: at(-32) }), trend("http.server_errors", errors.map((_, i) => (i === 3 ? null : 0)), { start: at(-32) })]);
  const chart = barsOf(gappy, seriesOf(finding)!, finding, snapshot)!;
  expect(chart.bars.some((one) => one.count === 0)).toBe(false);
  expect(Math.max(...chart.bars.map((one) => one.at))).toBeLessThan(end);
});
