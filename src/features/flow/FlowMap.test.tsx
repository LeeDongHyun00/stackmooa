import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { SpeechContext, speechFor, withNames } from "../../i18n/texts.ts";
import { DEMOS, homeOf, stepOf } from "../../test/home.ts";
import { FlowMap } from "./FlowMap.tsx";

const calm = homeOf(stepOf("normal", 0));
const broken = homeOf(stepOf("deploy-regression", 3));
const page = (snapshot: HomeSnapshot, onPick: (id: string) => void = () => undefined) => (
  <SpeechContext value={withNames(speechFor("ko"), [...snapshot.groups, ...snapshot.nodes])}><FlowMap snapshot={snapshot} picked={null} onPick={onPick} /></SpeechContext>
);

describe("돌", () => {
  test("Tab으로 물이 흐르는 순서대로 옮겨 가고 Enter와 Space로 고른다", async () => {
    const user = userEvent.setup();
    const picked: string[] = [];
    render(page(calm, (id) => picked.push(id)));
    await user.tab();
    await user.tab();
    const order: string[] = [];
    for (let i = 0; i < 7; i += 1) {
      await user.tab();
      order.push(document.activeElement?.getAttribute("data-node") ?? "");
    }
    expect(order.map((id) => id.split("@")[0])).toEqual(["client", "site", "functions", "data_api", "auth", "storage", "database"]);
    await user.keyboard("{Enter} ");
    expect(picked).toEqual([order.at(-1), order.at(-1)]);
  });

  test("새 자료가 와도 초점이 남고, 돌이 사라지면 그림으로 옮긴다", () => {
    const { rerender } = render(page(calm));
    act(() => screen.getByRole("button", { name: /^데이터베이스/ }).focus());
    rerender(page(broken));
    expect(document.activeElement?.getAttribute("aria-label")).toMatch(/^데이터베이스/);
    rerender(page({ ...calm, nodes: calm.nodes.filter((node) => node.kind !== "supabase.database") }));
    expect(document.activeElement).toBe(screen.getByRole("region", { name: "요청이 흐르는 그림" }));
  });

  test("문제가 난 돌은 이름, 상태, 한 문장을 읽어 준다", () => {
    render(page(broken));
    expect(screen.getByRole("button", { name: "서버 함수, 위험. 방금 배포한 뒤부터 에러가 늘었어요" })).toBeTruthy();
  });
});

describe("그림", () => {
  test.each(DEMOS.flatMap((demo) => demo.steps.map((step, i) => ({ name: `${demo.id} ${i + 1}`, home: homeOf(step) }))))("$name: 실패로 정한 길만 빨갛고, 짐작한 길만 점선이다", ({ home }) => {
    const { container } = render(page(home));
    const routes = [...container.querySelectorAll(".flow-route")];
    expect(routes.map((route) => route.getAttribute("data-failing"))).toEqual(home.edges.map(({ id }) => String(home.flows.find((flow) => flow.edge === id)!.failing)));
    expect(routes.map((route) => route.getAttribute("data-assumed"))).toEqual(home.edges.map(({ evidence }) => String(evidence === "assumed")));
    const red = home.flows.filter(({ failing, edge }) => failing && !edge.includes(">database"));
    expect(container.querySelectorAll('.flow-volume[data-failing="true"]')).toHaveLength(red.length);
  });

  test("위험은 표시로, 미리 챙길 일은 작은 점으로도 보인다", () => {
    const { container, rerender } = render(page(broken));
    expect(container.querySelector('[data-node^="functions"] .mark-critical')).not.toBeNull();
    rerender(page(homeOf(stepOf("pause-risk", 0))));
    expect(container.querySelector('[data-node^="database"] .flow-todo')).not.toBeNull();
  });
});

describe("이어진 곳", () => {
  const nearIn = (container: HTMLElement): string[] => [...container.querySelectorAll('.flow-stone[data-near="true"]')].map((one) => one.getAttribute("data-node")!.split("@")[0]!);

  test("돌에 올리면 바로 이어진 돌과 길만 도드라지고, 하는 일을 말한다", async () => {
    const user = userEvent.setup();
    const { container } = render(page(calm));
    const stone = screen.getByRole("button", { name: /^서버 함수/ });
    await user.hover(stone);
    expect(nearIn(container)).toEqual(["site", "functions", "data_api"]);
    expect(container.querySelectorAll('.flow-route[data-near="true"]')).toHaveLength(calm.edges.filter(({ from, to }) => [from, to].includes(stone.getAttribute("data-node")!)).length);
    expect([...container.querySelectorAll('.flow-volume[data-near="true"]')]).toHaveLength(2);
    expect(container.querySelector(".flow-hint")!.textContent).toBe("서버 함수 화면 뒤에서 일을 처리하는 코드예요.");
    await user.unhover(stone);
    expect(nearIn(container)).toEqual([]);
    expect(container.querySelector(".flow-hint")!.textContent).toContain("내 서비스가");
  });

  test("키보드로 옮겨 가도 같고, 돌이 사라지면 처음으로 돌아간다", () => {
    const { container, rerender } = render(page(calm));
    act(() => screen.getByRole("button", { name: /^데이터베이스/ }).focus());
    expect(nearIn(container)).toEqual(["data_api", "auth", "storage", "database"]);
    act(() => (document.activeElement as HTMLElement).blur());
    expect(nearIn(container)).toEqual([]);
    act(() => screen.getByRole("button", { name: /^데이터베이스/ }).focus());
    rerender(page({ ...calm, nodes: calm.nodes.filter((node) => node.kind !== "supabase.database") }));
    expect(nearIn(container)).toEqual([]);
  });

  test("마우스가 다른 돌을 지나가면 초점이 남은 돌로 돌아간다", async () => {
    const user = userEvent.setup();
    const { container } = render(page(calm));
    act(() => screen.getByRole("button", { name: /^데이터베이스/ }).focus());
    await user.hover(screen.getByRole("button", { name: /^사이트/ }));
    expect(nearIn(container)).toEqual(["client", "site", "functions"]);
    await user.unhover(screen.getByRole("button", { name: /^사이트/ }));
    expect(nearIn(container)).toEqual(["data_api", "auth", "storage", "database"]);
  });

  test("모든 돌이 두 언어로 하는 일을 말하고, 처음 보는 종류는 지어내지 않는다", () => {
    for (const locale of ["ko", "en"] as const) {
      const { container, unmount } = render(<SpeechContext value={speechFor(locale)}><FlowMap snapshot={calm} picked={null} onPick={() => undefined} /></SpeechContext>);
      expect(container.querySelectorAll(".flow-stone-role")).toHaveLength(container.querySelectorAll(".flow-stone").length);
      for (const stone of container.querySelectorAll(".flow-stone")) expect(document.getElementById(stone.getAttribute("aria-describedby")!)!.textContent).toBe(stone.querySelector(".flow-stone-role")!.textContent);
      unmount();
    }
    const strange = { ...calm, nodes: calm.nodes.map((node) => (node.kind === "client" ? { ...node, kind: "later.kind" as never } : node)) };
    const { container } = render(page(strange));
    expect(container.querySelector('[data-node="client"] .flow-stone-role')).toBeNull();
    expect(container.textContent).not.toContain("node_role");
  });
});

describe("그림의 설명", () => {
  test("표에는 모든 단계의 모든 길이 있고, 추정과 짐작을 밝힌다", async () => {
    const user = userEvent.setup();
    const { rerender } = render(page(calm));
    await user.click(screen.getByRole("button", { name: "표로 보기" }));
    for (const demo of DEMOS) for (const step of demo.steps) {
      const home = homeOf(step);
      rerender(page(home));
      expect(within(screen.getByRole("table")).getAllByRole("row")).toHaveLength(home.edges.length + 1);
    }
    const text = screen.getByRole("table").textContent;
    expect(text).toContain("최근 5분 동안의 값이에요");
    expect(text).toContain("(추정)");
    expect(text).toContain("(짐작한 연결)");
    expect(text).toContain("모름");
  });

  test("느린 길은 표에서도 느리다고 말한다", async () => {
    render(page(homeOf(stepOf("duplicate-requests", 2))));
    await userEvent.click(screen.getByRole("button", { name: "표로 보기" }));
    expect(screen.getByRole("table").textContent).toContain("평소보다 느려요");
  });

  test("하나를 열면 다른 것은 닫히고, Esc로 닫으면 누른 단추로 돌아간다", async () => {
    const user = userEvent.setup();
    render(page(calm));
    await user.click(screen.getByRole("button", { name: "표로 보기" }));
    const legend = screen.getByRole("button", { name: "그림 읽는 법" });
    await user.click(legend);
    expect(screen.queryByRole("table")).toBeNull();
    expect(within(screen.getByRole("region", { name: "그림 읽는 법" })).getAllByRole("listitem")).toHaveLength(5);
    await user.tab();
    await user.tab();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("list")).toBeNull();
    expect(document.activeElement).toBe(legend);
  });
});

test("설명을 연 채 돌로 옮겨 가면 설명이 닫히고, 초점이 다른 데 있어도 Esc로 닫힌다", async () => {
  const user = userEvent.setup();
  render(page(calm));
  const table = screen.getByRole("button", { name: "표로 보기" });
  await user.click(table);
  await user.tab();
  await user.tab();
  expect(document.activeElement?.getAttribute("data-node")).toBe("client");
  expect(screen.queryByRole("table")).toBeNull();
  await user.click(table);
  act(() => table.blur());
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("table")).toBeNull();
});

describe("흐르는 물", () => {
  let frames: Map<number, FrameRequestCallback>;
  let context: Record<string, ReturnType<typeof vi.fn>>;
  let isHidden = false;
  let now = 0;
  let width = 784;
  let resized: () => void;

  /** 화면이 seconds초 동안 그린다. */
  const pass = (seconds: number): void => {
    for (let i = 0; i < seconds * 60; i += 1) {
      now += 1000 / 60;
      const due = [...frames.values()];
      frames.clear();
      due.forEach((work) => work(now));
    }
  };
  const look = async (motion: "full" | "reduce", theme = "light"): Promise<void> => {
    await act(async () => { Object.assign(document.documentElement.dataset, { motion, theme }); });
  };
  const hide = (value: boolean): void => {
    isHidden = value;
    document.dispatchEvent(new Event("visibilitychange"));
  };

  beforeEach(() => {
    frames = new Map();
    now = 0;
    width = 784;
    isHidden = false;
    let id = 0;
    context = Object.fromEntries(["setTransform", "clearRect", "beginPath", "moveTo", "lineTo", "closePath", "arc", "fill", "stroke"].map((name) => [name, vi.fn()]));
    vi.spyOn(performance, "now").mockImplementation(() => now);
    vi.stubGlobal("requestAnimationFrame", (work: FrameRequestCallback) => { id += 1; frames.set(id, work); return id; });
    vi.stubGlobal("cancelAnimationFrame", (one: number) => frames.delete(one));
    vi.spyOn(document, "hidden", "get").mockImplementation(() => isHidden);
    vi.spyOn(Element.prototype, "clientWidth", "get").mockImplementation(() => width);
    vi.stubGlobal("ResizeObserver", class {
      constructor(work: () => void) { resized = work; }
      observe() { /* 시험이 resized로 알린다 */ }
      disconnect() { /* 시험이 resized로 알린다 */ }
    });
    vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(598);
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(context as never);
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    delete document.documentElement.dataset["motion"];
    delete document.documentElement.dataset["theme"];
  });

  test("점이 흐르고, 실패한 길에는 마름모도 흐른다", () => {
    render(page({ ...broken, flows: broken.flows.map((flow) => ({ ...flow, errorRatio: flow.failing ? 1 : 0 })) }));
    pass(3);
    expect(context["arc"]).toHaveBeenCalled();
    expect(context["closePath"]).toHaveBeenCalled();
  });

  test("요청 수를 모르면 앱의 확인 신호 말고는 아무것도 그리지 않는다", () => {
    render(page({ ...calm, flows: [] }));
    pass(1);
    expect(context["stroke"]).toHaveBeenCalled();
    context["arc"]!.mockClear();
    now = 3000;
    pass(1);
    expect(context["arc"]).not.toHaveBeenCalled();
  });

  test("창이 숨으면 그리기를 멈추고, 보이면 다시 그린다", () => {
    render(page(calm));
    pass(0.5);
    hide(true);
    expect(frames.size).toBe(0);
    hide(false);
    expect(frames.size).toBe(1);
  });

  test("움직임을 줄이면 멈춘 그림 한 장만 그리고, 밝기가 바뀌면 다시 칠한다", async () => {
    render(page(calm));
    await look("reduce");
    expect(frames.size).toBe(0);
    expect(context["arc"]).toHaveBeenCalled();
    context["clearRect"]!.mockClear();
    await look("reduce", "dark");
    expect(context["clearRect"]).toHaveBeenCalledTimes(1);
    act(() => { dispatchEvent(new Event("resize")); });
    expect(context["clearRect"]).toHaveBeenCalledTimes(2);
  });

  test("새 자료가 와도 흐르던 점은 그 자리에서 이어 간다", () => {
    const { rerender } = render(page(calm));
    pass(4);
    context["moveTo"]!.mockClear();
    rerender(page({ ...calm, flows: calm.flows.map((flow) => ({ ...flow })) }));
    pass(1 / 60);
    expect(context["moveTo"]!.mock.calls.length).toBeGreaterThan(3);
  });

  test("창 크기가 바뀌면 돌을 다시 놓고 캔버스도 맞춘다", () => {
    const { container } = render(page(calm));
    const database = screen.getByRole("button", { name: /^데이터베이스/ });
    const before = parseFloat(database.style.left);
    width = 1200;
    act(() => resized());
    pass(0.1);
    expect(parseFloat(database.style.left)).toBeGreaterThan(before + 300);
    expect(container.querySelector("canvas")!.width).toBe(1200);
  });

  test("화면 배율이 바뀌면 캔버스의 화소를 맞춘다", () => {
    const { container } = render(page(calm));
    vi.stubGlobal("devicePixelRatio", 2);
    pass(0.1);
    expect(container.querySelector("canvas")!.width).toBe(1568);
    expect(context["setTransform"]).toHaveBeenLastCalledWith(2, 0, 0, 2, 0, 0);
  });

  test("화면에서 사라지면 그리기를 그만둔다", () => {
    const { unmount } = render(page(calm));
    unmount();
    expect(frames.size).toBe(0);
  });
});
