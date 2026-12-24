import { act, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { Finding, HomeSnapshot, TargetDetail, Trend } from "../../../docs/stage1/contracts/screen.ts";
import { homeOf, stepOf } from "../../test/home.ts";
import { answer, later } from "../../test/rust.ts";
import { barsOf, MinuteBars, sourcesOf } from "./MinuteBars.tsx";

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
/** 문제가 시작되기 조금 전부터 그려, 읽은 30분 가운데 이만큼만 보인다. */
const SHOWN = 24;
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

test("곳을 근거로 들지 않은 문제는 묻지도 않는다", () => {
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

describe("근거가 여러 곳일 때", () => {
  /** 중복 요청 장면의 근거. 맨 앞의 데이터베이스에는 1분마다의 값이 없다. */
  const cited = [["db.errors", "database@r2"], ["repeat.same_posts", "data_api@r2"], ["repeat.after_timeout", "functions@r1"]] as const;
  const repeated: Finding = { ...finding, evidence: cited.map(([metric, target]) => ({ ...finding.evidence[1]!, metric, target })) };
  const reply = (having: string[]) => ({ target }: { target: string }): TargetDetail => ({ ...(having.includes(target) ? both : detail([trend("db.errors", errors, { stepSec: 300 })])), target });
  const caption = async (): Promise<string | null | undefined> => (await screen.findByText("1분마다 온 요청")).closest("figcaption")?.textContent;

  test("1분마다의 값이 있는 첫 곳을 그리고, 어느 곳인지 적는다", async () => {
    answer({ target_detail: reply(["data_api@r2", "functions@r1"]) });
    const { container } = render(show(repeated));
    expect(await caption()).toBe("data_api@r2 1분마다 온 요청");
    // 실패를 근거로 들지 않았으므로 요청만 그린다.
    expect(container.querySelector(".lead-bar-fail")).toBeNull();
  });

  test("한 곳을 읽지 못해도 다음 곳을 그린다", async () => {
    answer({ target_detail: (args) => { if (args.target === "data_api@r2") throw new Error("없음"); return reply(["functions@r1"])(args); } });
    render(show(repeated));
    expect(await caption()).toBe("functions@r1 1분마다 온 요청");
  });

  test("값이 있는 곳이 없으면 그리지 않는다", async () => {
    const asked = answer({ target_detail: reply([]) });
    const { container } = render(show(repeated));
    await waitFor(() => expect(asked).toHaveLength(3));
    await act(async () => undefined);
    expect(container.innerHTML).toBe("");
  });

  test("겹쳐 그리는 실패는 그곳의 근거로 든 것이다", () => {
    const evidence = [["http.requests", "data_api@r2"], ["http.timeouts", "functions@r1"]].map(([metric, target]) => ({ ...finding.evidence[1]!, metric: metric!, target: target! }));
    expect(sourcesOf({ evidence })).toEqual([{ target: "data_api@r2", failure: null }, { target: "functions@r1", failure: "http.timeouts" }]);
  });
});

describe("막대의 약속", () => {
  const source = sourcesOf(finding)[0]!;
  const asks = trend("http.requests", requests);
  const fails = trend("http.server_errors", errors);
  const barsFor = (trends: Trend[]) => barsOf(detail(trends), source, finding, snapshot);
  const tail = (length: number): (number | null)[] => requests.map((value, i) => (i >= requests.length - length ? value : null));

  test("모두 갖추면 그린다. 아래의 시험은 여기에서 하나씩만 뺀다", () => {
    expect(source.failure).toBe("http.server_errors");
    expect(barsFor([asks, fails])?.bars).toHaveLength(SHOWN);
  });

  test("읽은 1분이 8개보다 적으면 그리지 않는다", () => {
    expect(barsFor([trend("http.requests", tail(7)), fails])).toBeNull();
    expect(barsFor([trend("http.requests", tail(8)), fails])?.bars).toHaveLength(8);
  });

  test("실패의 추세가 없으면 요청만 그리지 않는다", () => {
    expect(barsFor([asks])).toBeNull();
  });

  test.each(["http.requests", "http.server_errors"])("%s가 1분 칸이 아니면 그리지 않는다", (metric) => {
    expect(barsFor([asks, fails].map((one) => (one.metric === metric ? { ...one, stepSec: 300 } : one)))).toBeNull();
  });

  test("요청을 읽지 못한 1분은 0이 아니라 빈칸이고, 0건을 읽은 1분은 막대다", () => {
    const { bars } = barsFor([trend("http.requests", requests.map((value, i) => (i === 20 ? null : i === 21 ? 0 : value))), fails])!;
    expect(bars.map((one) => one.at)).not.toContain(Date.parse(at(-10)));
    expect(bars.filter((one) => one.count === 0).map((one) => one.at)).toEqual([Date.parse(at(-9))]);
  });

  test("실패를 읽지 못한 1분은 요청을 읽었어도 비운다", () => {
    const { bars } = barsFor([asks, trend("http.server_errors", errors.map((value, i) => (i === 20 ? null : value)))])!;
    expect(bars).toHaveLength(SHOWN - 1);
    expect(bars.map((one) => one.at)).not.toContain(Date.parse(at(-10)));
  });

  test("화면의 지금보다 뒤의 값은 그리지 않는다", () => {
    const later = [asks, fails].map((one) => ({ ...one, start: at(-28) }));
    expect(Math.max(...barsFor(later)!.bars.map((one) => one.at))).toBe(Date.parse(at(-1)));
  });

  test.each([["요청", "http.requests"], ["실패", "http.server_errors"]])("%s가 추정한 값이면 추정이라고 적는다", async (_, metric) => {
    answer({ target_detail: () => detail([asks, fails].map((one) => (one.metric === metric ? { ...one, quality: "estimated" } : one))) });
    const { container } = render(show());
    await screen.findByText("1분마다 온 요청");
    expect(container.querySelector("figcaption")?.textContent).toContain("(추정)");
  });

  test("잰 값에는 추정이라고 적지 않는다", async () => {
    answer({ target_detail: () => both });
    const { container } = render(show());
    await screen.findByText("1분마다 온 요청");
    expect(container.textContent).not.toContain("추정");
  });

  test("물은 곳이 바뀌면 다른 곳의 막대를 두지 않는다", async () => {
    const next = later<TargetDetail>();
    const replies = [Promise.resolve(both), next.promise];
    const asked = answer({ target_detail: () => replies.shift()! });
    const { rerender, container } = render(show());
    await screen.findByText("1분마다 온 요청");
    rerender(show({ ...finding, evidence: finding.evidence.map((one) => ({ ...one, target: "data_api@r2" })) }));
    await waitFor(() => expect(asked).toHaveLength(2));
    expect(container.innerHTML).toBe("");
    await act(async () => next.resolve({ ...both, target: "data_api@r2" }));
    expect(screen.getByText("1분마다 온 요청")).toBeTruthy();
  });
});
