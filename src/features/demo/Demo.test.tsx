import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, test, vi } from "vitest";
import texts from "../../../docs/stage1/locales/ko.json";
import type { DemoState, DemoSummary } from "../../../docs/stage1/contracts/ipc.ts";
import { App } from "../../App.tsx";
import { DEMOS, homeOf, stepOf } from "../../test/home.ts";
import { answer, homeFeed, later, refusal, SETTINGS, START, tell } from "../../test/rust.ts";

const first = stepOf("normal", 0);
const STARTED: DemoState = { id: "normal", playing: true, atMs: 0, caption: first.caption };
const SCENES: DemoSummary[] = DEMOS.map(({ id, title, summary, durationMs }) => ({ id, title, summary, durationMs }));
const tryDemo = () => screen.findByRole("button", { name: "데모로 둘러보기" });
/** The words of a scene belong to its file and may change. */
const titleOf = (id: string): string => (texts as Record<string, string>)[`demo.${id}.title`] ?? id;
const sceneOf = (id: string): RegExp => new RegExp(titleOf(id));
const welcome = "아직 지켜보는 서비스가 없어요";

async function openDemo(more: Parameters<typeof answer>[0] = {}) {
  const feed = homeFeed();
  const asked = answer({ ...feed.answers, demo_start: () => STARTED, demo_stop: () => null, demo_list: () => SCENES, demo_control: () => STARTED, ...more });
  render(<App />);
  await waitFor(async () => expect((await tryDemo()).closest("[inert]")).toBeNull());
  await userEvent.click(await tryDemo());
  return { feed, asked, names: () => asked.map((one) => one.name) };
}

describe("opening the demo from the first screen", () => {
  test("one press shows the first step that Rust sends, marked as demo data", async () => {
    const { feed, asked } = await openDemo();
    await feed.send("demo", homeOf(first));
    expect(screen.getByText("데모 데이터")).toBeTruthy();
    expect(screen.queryByText(welcome)).toBeNull();
    expect(asked).toContainEqual({ name: "demo_start", args: { scenarioId: "normal", recording: false } });
    expect(asked).toContainEqual({ name: "home_subscribe", args: expect.objectContaining({ serviceId: "demo" }) });
    expect(document.activeElement).toBe(screen.getByRole("main"));
  });

  test("the first screen no longer says that the demo is still to come", async () => {
    answer();
    render(<App />);
    await tryDemo();
    expect(document.body.textContent).toContain("지금은 데모로 둘러볼 수 있어요");
    expect(document.body.textContent).not.toContain("앱의 뼈대");
  });

  test("the first screen stays, busy and with the keyboard on its button, until the first picture is here", async () => {
    const started = later<DemoState>();
    const { feed, names } = await openDemo({ demo_start: () => started.promise, app_start: () => ({ ...START, stillOpenNotice: true }) });
    const button = await tryDemo();
    const staysOpening = async () => {
      expect(screen.getByText("창을 닫아도 StackMooa는 켜져 있어요")).toBeTruthy();
      expect(button.getAttribute("aria-busy")).toBe("true");
      expect(document.activeElement).toBe(button);
      expect(screen.getByRole("status").textContent).toBe("데모를 여는 중이에요");
      expect(screen.getByText(welcome)).toBeTruthy();
      await userEvent.click(button);
      expect(names().filter((name) => name === "demo_start")).toHaveLength(1);
    };
    await staysOpening();
    await act(async () => started.resolve(STARTED));
    await waitFor(() => expect(names()).toContain("home_subscribe"));
    await staysOpening();
    await feed.send("demo", homeOf(first));
    expect(screen.queryByText(welcome)).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole("main"));
  });

  test.each(["demo_start", "home_subscribe"] as const)("when %s fails the first screen says so, with the reason, and it can be tried again", async (failing) => {
    let times = 0;
    const rust = homeFeed();
    const good = { demo_start: () => STARTED, ...rust.answers };
    const failOnce = (args: never) => { times += 1; if (times === 1) throw refusal("error.internal"); return (good[failing] as (args: never) => unknown)(args); };
    await openDemo({ ...rust.answers, [failing]: failOnce });
    const title = await screen.findByRole("heading", { name: "데모를 열지 못했어요" });
    expect(title.closest(".notice")?.textContent).toContain("앱 안에서 문제가 생겼어요");
    expect(title.closest("[aria-live='polite']")).toBeTruthy();
    expect(screen.getByRole("heading", { level: 1, name: welcome })).toBeTruthy();
    expect(screen.getByRole("status").textContent).toBe("");
    await userEvent.click(screen.getByRole("button", { name: "다시 시도하기" }));
    expect(document.activeElement).toBe(await tryDemo());
    expect(screen.queryByText("데모를 열지 못했어요")).toBeNull();
    await rust.send("demo", homeOf(first));
    expect(screen.getByText("데모 데이터")).toBeTruthy();
  });

  test("the old failure is gone while it is tried again", async () => {
    let times = 0;
    const second = later<DemoState>();
    await openDemo({ demo_start: () => { times += 1; if (times === 1) throw refusal("error.internal"); return second.promise; } });
    await userEvent.click(await screen.findByRole("button", { name: "다시 시도하기" }));
    expect((await tryDemo()).getAttribute("aria-busy")).toBe("true");
    expect(screen.queryByText("데모를 열지 못했어요")).toBeNull();
  });

  test("a failure that will not go away offers no second try", async () => {
    await openDemo({ home_subscribe: () => { throw refusal("error.not_found", { code: "not_found", retryable: false }); } });
    expect(await screen.findByText("데모를 열지 못했어요")).toBeTruthy();
    expect(screen.getByText("데모를 찾지 못했어요")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "다시 시도하기" })).toBeNull();
    expect((await tryDemo()).getAttribute("aria-busy")).toBe("false");
  });

  test("a demo that the window cannot listen to does not run on for nobody", async () => {
    const { names } = await openDemo({ home_subscribe: () => { throw refusal("error.internal"); } });
    await waitFor(() => expect(names().filter((name) => name === "demo_stop")).toHaveLength(1));
    // Nothing plays any more, so hiding the window has nothing to pause and the reason stays.
    vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    await act(async () => { document.dispatchEvent(new Event("visibilitychange")); });
    expect(names()).not.toContain("demo_control");
    expect(screen.getByRole("button", { name: "다시 시도하기" })).toBeTruthy();
  });
});

describe("inside the demo", () => {
  test("ending it goes back to the first screen, tells Rust and keeps the keyboard on the page", async () => {
    const { feed, names } = await openDemo();
    await feed.send("demo", homeOf(first));
    await userEvent.click(screen.getByRole("button", { name: "데모 끝내기" }));
    expect(screen.getByText(welcome)).toBeTruthy();
    expect(screen.queryByText("데모 데이터")).toBeNull();
    expect(names()).toContain("demo_stop");
    expect(document.activeElement).toBe(screen.getByRole("main"));
  });

  test("ending it does not wait for Rust, but the next start does, so that a late stop cannot end it", async () => {
    const stopped = later<null>();
    const { feed, names } = await openDemo({ demo_stop: () => stopped.promise });
    await feed.send("demo", homeOf(first));
    await userEvent.click(screen.getByRole("button", { name: "데모 끝내기" }));
    expect(screen.getByText(welcome)).toBeTruthy();
    await userEvent.click(await tryDemo());
    const starts = () => names().filter((name) => name === "demo_start").length;
    await new Promise((done) => { setTimeout(done, 20); });
    expect(starts()).toBe(1);
    await act(async () => stopped.reject(refusal("error.internal")));
    await waitFor(() => expect(starts()).toBe(2));
  });

  test("the settings and what the app says about itself are still there", async () => {
    const { feed } = await openDemo({ settings_set: ({ change }) => ({ ...SETTINGS, ...change }), app_start: () => ({ ...START, stillOpenNotice: true }) });
    await feed.send("demo", homeOf(first));
    expect(screen.getByText("창을 닫아도 StackMooa는 켜져 있어요")).toBeTruthy();
    await tell("update-ready", { version: "0.0.2", ready: true });
    expect(screen.getByText("0.0.2 버전을 받아 두었어요")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "설정" }));
    await userEvent.click(screen.getByRole("radio", { name: "English" }));
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.getByRole("button", { name: "End the demo" })).toBeTruthy();
    expect(screen.getByText("Demo data")).toBeTruthy();
  });
});

describe("the play bar", () => {
  afterEach(() => { vi.useRealTimers(); });

  const bar = () => screen.getByRole("region", { name: "데모 재생" });
  const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));
  const progress = () => screen.findByRole("progressbar", { name: "지난 시간" });
  const said = (step: number, change: Partial<DemoState> = {}): DemoState => {
    const { atMs, caption } = stepOf("normal", step);
    return { id: "normal", playing: true, atMs, caption, ...change };
  };

  test("follows what Rust says, not what was pressed", async () => {
    const { feed, asked } = await openDemo({ demo_control: () => ({ ...STARTED, playing: false }) });
    await feed.send("demo", homeOf(first));
    expect(bar().textContent).toContain("사용자의 요청이 사이트를 지나");
    await press("잠시 멈추기");
    expect(asked).toContainEqual({ name: "demo_control", args: { action: "pause" } });
    expect(screen.getByRole("button", { name: "잠시 멈추기" })).toBe(document.activeElement);
    await tell("demo-state", said(1, { playing: false, atMs: 9000 }));
    expect(screen.getByRole("button", { name: "재생하기" })).toBe(document.activeElement);
    expect(bar().textContent).toContain("새 배포가 연결돼도");
    expect((await progress()).getAttribute("aria-valuetext")).toBe("0:09 / 0:24");
    await press("재생하기");
    await press("처음부터 보기");
    expect(asked.filter((one) => one.name === "demo_control").map((one) => one.args)).toEqual([{ action: "pause" }, { action: "play" }, { action: "restart" }]);
  });

  test("time goes on between two words from Rust, stops with a pause and never passes the end", async () => {
    const { feed } = await openDemo();
    await feed.send("demo", homeOf(first));
    await progress();
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "performance"] });
    const at = async (state: DemoState, waitMs: number) => {
      await tell("demo-state", { ...state, playing: false });
      await tell("demo-state", state);
      await act(async () => { vi.advanceTimersByTime(waitMs); });
      return (await progress()).getAttribute("aria-valuetext");
    };
    expect(await at(said(1), 3000)).toBe("0:11 / 0:24");
    expect(await at(said(1), 90_000)).toBe("0:24 / 0:24");
    expect(await at(said(1, { playing: false }), 3000)).toBe("0:08 / 0:24");
  });

  test("a press that Rust refuses says why, and an event about another scene is ignored", async () => {
    const { feed } = await openDemo({ demo_control: () => { throw refusal("error.not_found", { code: "not_found" }); } });
    await feed.send("demo", homeOf(first));
    await press("처음부터 보기");
    expect(await screen.findByText("데모를 찾지 못했어요")).toBeTruthy();
    await tell("demo-state", { ...said(1), id: "open-table" });
    expect(bar().textContent).toContain("사용자의 요청이 사이트를 지나");
  });

  test("hiding the page pauses a running scene once", async () => {
    const { feed, asked } = await openDemo();
    await feed.send("demo", homeOf(first));
    const hide = async (isHidden: boolean) => {
      vi.spyOn(document, "hidden", "get").mockReturnValue(isHidden);
      await act(async () => { document.dispatchEvent(new Event("visibilitychange")); });
    };
    const pauses = () => asked.filter((one) => one.name === "demo_control").length;
    await hide(false);
    expect(pauses()).toBe(0);
    await hide(true);
    expect(pauses()).toBe(1);
    await tell("demo-state", said(0, { playing: false }));
    await hide(true);
    expect(pauses()).toBe(1);
  });

  test("a page that was hidden while the demo opened does not play on unseen", async () => {
    vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    const { asked } = await openDemo();
    await waitFor(() => expect(asked).toContainEqual({ name: "demo_control", args: { action: "pause" } }));
  });

  test("an event that comes after the demo ended does not open it again", async () => {
    const { feed } = await openDemo();
    await feed.send("demo", homeOf(first));
    await press("데모 끝내기");
    await tell("demo-state", said(1));
    expect(screen.getByText(welcome)).toBeTruthy();
  });
});

describe("answers that come late", () => {
  const pick = async (name: RegExp) => {
    await userEvent.click(screen.getByRole("button", { name: "장면 고르기" }));
    await userEvent.click(await screen.findByRole("button", { name }));
  };
  const stateOf = (id: string): DemoState => ({ ...STARTED, id, caption: stepOf(id, 0).caption });

  test("a scene that starts after the demo was ended does not open it again", async () => {
    const slow = later<DemoState>();
    const { feed, names } = await openDemo({ demo_start: ({ scenarioId }) => (scenarioId === "normal" ? STARTED : slow.promise) });
    await feed.send("demo", homeOf(first));
    await pick(sceneOf("open-table"));
    await userEvent.click(screen.getByRole("button", { name: "데모 끝내기" }));
    await act(async () => slow.resolve(stateOf("open-table")));
    expect(screen.getByText(welcome)).toBeTruthy();
    expect((await tryDemo()).getAttribute("aria-busy")).toBe("false");
    expect(names().at(-1)).toBe("demo_stop");
  });

  test("a refusal that comes after the end is not shown on the first screen", async () => {
    const [scene, press] = [later<DemoState>(), later<DemoState>()];
    const { feed } = await openDemo({ demo_start: ({ scenarioId }) => (scenarioId === "normal" ? STARTED : scene.promise), demo_control: () => press.promise });
    await feed.send("demo", homeOf(first));
    await userEvent.click(screen.getByRole("button", { name: "처음부터 보기" }));
    await pick(sceneOf("open-table"));
    await userEvent.click(screen.getByRole("button", { name: "데모 끝내기" }));
    await act(async () => { scene.reject(refusal("error.internal")); press.reject(refusal("error.internal")); });
    expect(screen.queryByText("데모를 열지 못했어요")).toBeNull();
  });

  test("of two scenes picked quickly the last one stays, whichever answer comes first", async () => {
    const slow = later<DemoState>();
    const { feed } = await openDemo({ demo_start: ({ scenarioId }) => (scenarioId === "open-table" ? slow.promise : stateOf(scenarioId)) });
    await feed.send("demo", homeOf(first));
    await pick(sceneOf("open-table"));
    await pick(sceneOf("traffic-surge"));
    const bar = () => screen.getByRole("region", { name: "데모 재생" }).textContent;
    await waitFor(() => expect(bar()).toContain(titleOf("traffic-surge")));
    await act(async () => slow.resolve(stateOf("open-table")));
    expect(bar()).toContain(titleOf("traffic-surge"));
  });
});

describe("choosing a scene", () => {
  const open = async () => {
    await userEvent.click(screen.getByRole("button", { name: "장면 고르기" }));
    return screen.findByRole("dialog", { name: "장면 고르기" });
  };

  test("shows every scene, marks the current one and starts the one that is picked", async () => {
    const { feed, asked } = await openDemo({ demo_start: ({ scenarioId }) => ({ ...STARTED, id: scenarioId, caption: stepOf(scenarioId, 0).caption }) });
    await feed.send("demo", homeOf(first));
    const list = await open();
    await waitFor(() => expect(list.querySelectorAll("li")).toHaveLength(DEMOS.length));
    expect(list.querySelector("[aria-current='true']")?.textContent).toContain(titleOf("normal"));
    await userEvent.click(screen.getByRole("button", { name: sceneOf("open-table") }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(asked).toContainEqual({ name: "demo_start", args: { scenarioId: "open-table", recording: false } });
    await waitFor(() => expect(screen.getByRole("region", { name: "데모 재생" }).textContent).toContain("겉으로는 아무 문제가"));
    await feed.send("demo", homeOf(stepOf("open-table", 1)));
    expect(screen.getByText("데모 데이터")).toBeTruthy();
  });

  test("only the recording scene asks for its own window size, and the demo badge stays", async () => {
    const { feed, asked } = await openDemo({ demo_start: ({ scenarioId }) => ({ ...STARTED, id: scenarioId }) });
    await feed.send("demo", homeOf(first));
    await open();
    await userEvent.click(await screen.findByRole("button", { name: sceneOf("recording") }));
    expect(asked).toContainEqual({ name: "demo_start", args: { scenarioId: "recording", recording: true } });
    await feed.send("demo", homeOf(stepOf("recording", 1)));
    expect(screen.getByText("데모 데이터")).toBeTruthy();
  });

  test("a scene that does not start leaves the running one and says why", async () => {
    const { feed } = await openDemo({ demo_start: ({ scenarioId }) => { if (scenarioId !== "normal") throw refusal("error.internal"); return STARTED; } });
    await feed.send("demo", homeOf(first));
    await open();
    await userEvent.click(await screen.findByRole("button", { name: sceneOf("traffic-surge") }));
    expect(await screen.findByText("앱 안에서 문제가 생겼어요")).toBeTruthy();
    expect(screen.getByRole("region", { name: "데모 재생" }).textContent).toContain(titleOf("normal"));
  });

  test("a list that cannot be read says so and can be read again", async () => {
    let times = 0;
    const { feed } = await openDemo({ demo_list: () => { times += 1; if (times === 1) throw refusal("error.internal"); return SCENES; } });
    await feed.send("demo", homeOf(first));
    expect(screen.queryByRole("progressbar")).toBeNull();
    await open();
    expect(await screen.findByText("앱 안에서 문제가 생겼어요")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "다시 시도하기" }));
    await waitFor(() => expect(document.querySelectorAll(".scene")).toHaveLength(SCENES.length));
    expect(document.activeElement).toBe(document.querySelector(".scene"));
    expect(screen.queryByText("앱 안에서 문제가 생겼어요")).toBeNull();
  });
});
