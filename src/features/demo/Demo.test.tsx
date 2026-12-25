import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, test, vi } from "vitest";
import texts from "../../../docs/stage1/locales/ko.json";
import type { DemoState } from "../../../docs/stage1/contracts/ipc.ts";
import { App } from "../../App.tsx";
import { DEMOS, homeOf, SCENES, stateOf, stepOf } from "../../test/home.ts";
import { answer, homeFeed, later, refusal, SETTINGS, START, tell } from "../../test/rust.ts";

const first = stepOf("normal", 0);
const STARTED = stateOf("normal", 0);
/** Another scene, started after the first one */
const newScene = (id: string, change: Partial<DemoState> = {}) => stateOf(id, 0, { run: 2, picture: 2, ...change });
const tryDemo = () => screen.findByRole("button", { name: "데모로 둘러보기" });
/** The words of a scene belong to its file and may change. */
const titleOf = (id: string): string => (texts as Record<string, string>)[`demo.${id}.title`] ?? id;
const sceneOf = (id: string): RegExp => new RegExp(titleOf(id));
const sitePlace = () => [...document.querySelectorAll(".flow-place")].find((one) => one.querySelector(".flow-name")?.textContent === "사이트")!;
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
  /** The picture stays the first one: these tests are about the bar. */
  const said = (step: number, change: Partial<DemoState> = {}): DemoState => stateOf("normal", step, change);

  test("follows what Rust says, not what was pressed", async () => {
    const { feed, asked } = await openDemo({ demo_control: () => ({ ...STARTED, playing: false }) });
    await feed.send("demo", homeOf(first));
    expect(bar().textContent).toContain("사용자의 요청이 사이트를 지나");
    await press("잠시 멈추기");
    expect(asked).toContainEqual({ name: "demo_control", args: { action: "pause" } });
    expect(screen.getByRole("button", { name: "잠시 멈추기" })).toBe(document.activeElement);
    await tell("demo-state", said(1, { playing: false, atMs: 9000 }));
    expect(screen.getByRole("button", { name: "재생하기" })).toBe(document.activeElement);
    expect(bar().textContent).toContain("새 배포가 연결되면");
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

  test("a press that Rust refuses says so at the bar, with the reason, until it is read, and an event of an earlier run is ignored", async () => {
    const { feed } = await openDemo({ demo_control: () => { throw refusal("error.not_found", { code: "not_found" }); } });
    await feed.send("demo", homeOf(first));
    await press("처음부터 보기");
    await waitFor(() => expect(bar().textContent).toContain("방금 누른 것이 되지 않았어요 데모를 찾지 못했어요"));
    expect(screen.getByText(/방금 누른 것이/).closest("[aria-live='polite']")).toBeTruthy();
    await press("알겠어요");
    expect(document.activeElement).toBe(bar().querySelector(".play-buttons button"));
    expect(bar().textContent).not.toContain("방금 누른 것이");
    await tell("demo-state", stateOf("open-table", 1, { run: 0 }));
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

  test("a scene that starts after the demo was ended does not open it again", async () => {
    const slow = later<DemoState>();
    const { feed, names } = await openDemo({ demo_start: ({ scenarioId }) => (scenarioId === "normal" ? STARTED : slow.promise) });
    await feed.send("demo", homeOf(first));
    await pick(sceneOf("open-table"));
    await userEvent.click(screen.getByRole("button", { name: "데모 끝내기" }));
    await act(async () => slow.resolve(newScene("open-table")));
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
    const { feed } = await openDemo({ demo_start: ({ scenarioId }) => (scenarioId === "open-table" ? slow.promise : scenarioId === "normal" ? STARTED : newScene(scenarioId, { run: 3, picture: 3 })) });
    await feed.send("demo", homeOf(first));
    await pick(sceneOf("open-table"));
    await pick(sceneOf("traffic-surge"));
    const bar = () => screen.getByRole("region", { name: "데모 재생" }).textContent;
    await feed.send("demo", homeOf(stepOf("traffic-surge", 0)), 3);
    await waitFor(() => expect(bar()).toContain(titleOf("traffic-surge")));
    await act(async () => slow.resolve(newScene("open-table")));
    expect(bar()).toContain(titleOf("traffic-surge"));
  });
});

describe("choosing a scene", () => {
  const open = async () => {
    await userEvent.click(screen.getByRole("button", { name: "장면 고르기" }));
    return screen.findByRole("dialog", { name: "장면 고르기" });
  };

  test("shows every scene, marks the current one and starts the one that is picked", async () => {
    const { feed, asked } = await openDemo({ demo_start: ({ scenarioId }) => (scenarioId === "normal" ? STARTED : newScene(scenarioId)) });
    await feed.send("demo", homeOf(first));
    const list = await open();
    await waitFor(() => expect(list.querySelectorAll("li")).toHaveLength(DEMOS.length));
    expect(list.querySelector("[aria-current='true']")?.textContent).toContain(titleOf("normal"));
    await userEvent.click(screen.getByRole("button", { name: sceneOf("open-table") }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(asked).toContainEqual({ name: "demo_start", args: { scenarioId: "open-table", recording: false } });
    await feed.send("demo", homeOf(stepOf("open-table", 0)));
    await waitFor(() => expect(screen.getByRole("region", { name: "데모 재생" }).textContent).toContain("겉으로는 아무 문제가"));
    expect(screen.getByText("데모 데이터")).toBeTruthy();
  });

  test("only the recording scene asks for its own window size, and the demo badge stays", async () => {
    const { feed, asked } = await openDemo({ demo_start: ({ scenarioId }) => (scenarioId === "normal" ? STARTED : newScene(scenarioId)) });
    await feed.send("demo", homeOf(first));
    const list = await open();
    await waitFor(() => expect(list.querySelectorAll("ul")).toHaveLength(2));
    const [ordinary, forRecording] = list.querySelectorAll("ul");
    expect(ordinary?.textContent).not.toContain(titleOf("recording"));
    expect(ordinary?.textContent).not.toContain("1280×800");
    expect(screen.getByRole("heading", { name: "화면을 녹화할 때" })).toBeTruthy();
    expect(forRecording?.textContent).toContain("고르면 창이 1280×800 크기로 바뀌어요");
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
    await waitFor(() => expect(screen.getByRole("region", { name: "데모 재생" }).textContent).toContain("장면을 바꾸지 못했어요 앱 안에서 문제가 생겼어요"));
    expect(screen.getByRole("region", { name: "데모 재생" }).textContent).toContain(titleOf("normal"));
  });

  test("a list that cannot be read says so and can be read again, and the bar keeps the title and the time", async () => {
    let times = 0;
    const second = later<typeof SCENES>();
    const { feed } = await openDemo({ demo_list: () => { times += 1; if (times === 1) throw refusal("error.internal"); return second.promise; } });
    await feed.send("demo", homeOf(first));
    expect(screen.getByRole("progressbar")).toBeTruthy();
    expect(screen.getByRole("region", { name: "데모 재생" }).textContent).toContain(titleOf("normal"));
    const list = await open();
    expect((await screen.findByRole("heading", { name: "장면 목록을 불러오지 못했어요" })).closest(".notice")?.textContent).toContain("앱 안에서 문제가 생겼어요");
    const retry = screen.getByRole("button", { name: "다시 시도하기" });
    await userEvent.click(retry);
    expect(retry.getAttribute("aria-busy")).toBe("true");
    expect(list.textContent).toContain("장면 목록을 불러오는 중이에요");
    await act(async () => second.resolve(SCENES));
    await waitFor(() => expect(document.querySelectorAll(".scene")).toHaveLength(SCENES.length));
    expect(document.activeElement).toBe(document.querySelector(".scene"));
    expect(list.textContent).not.toContain("장면 목록을 불러오");
  });

  test("a list that never comes does not stay empty without a word", async () => {
    const { feed } = await openDemo({ demo_list: () => new Promise(() => undefined) });
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    await feed.send("demo", homeOf(first));
    screen.getByRole("button", { name: "장면 고르기" }).click();
    expect((await screen.findByRole("dialog")).textContent).toContain("장면 목록을 불러오는 중이에요");
    await act(async () => { await vi.advanceTimersByTimeAsync(8100); });
    expect(screen.getByRole("dialog").textContent).toContain("장면 목록을 불러오지 못했어요");
    vi.useRealTimers();
  });
});

describe("the end of a scene", () => {
  const bar = () => screen.getByRole("region", { name: "데모 재생" });
  const over = (id: string, change: Partial<DemoState> = {}) => {
    const { steps, durationMs } = DEMOS.find((one) => one.id === id)!;
    return stateOf(id, steps.length - 1, { playing: false, atMs: durationMs, ...change });
  };

  test("leads on to the next scene by its name, with starting over in second place", async () => {
    const { feed, asked } = await openDemo({ demo_start: ({ scenarioId }) => (scenarioId === "normal" ? STARTED : newScene(scenarioId)) });
    await feed.send("demo", homeOf(first));
    screen.getByRole("button", { name: "잠시 멈추기" }).focus();
    await tell("demo-state", stateOf("normal", 1, { playing: false }));
    expect(bar().querySelector(".main"), "a pause is no end").toBeNull();
    await tell("demo-state", over("normal"));
    const names = [...bar().querySelectorAll("button")].map((one) => one.textContent);
    expect(names).toEqual([`다음 장면: ${titleOf("deploy-regression")}`, "처음부터 보기", "장면 고르기"]);
    expect(bar().querySelector(".main")?.textContent).toBe(names[0]);
    expect(bar().textContent).toContain("장면이 끝났어요");
    expect(document.activeElement, "the keyboard stays where it was").toBe(bar().querySelector(".main"));
    await userEvent.keyboard("{Enter}");
    expect(asked).toContainEqual({ name: "demo_start", args: { scenarioId: "deploy-regression", recording: false } });
    await feed.send("demo", homeOf(stepOf("deploy-regression", 0)));
    await waitFor(() => expect(bar().textContent).toContain(titleOf("deploy-regression")));
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "잠시 멈추기" }));
  });

  test.each([["the last scene", "lost-connection"], ["the scene for recording", "recording"]])("%s leads to the first one", async (_, id) => {
    const { feed } = await openDemo();
    await feed.send("demo", homeOf(first));
    await tell("demo-state", over(id, { run: 2, picture: 2 }));
    await feed.send("demo", homeOf(stepOf(id, 0)));
    expect(await screen.findByRole("button", { name: `다음 장면: ${titleOf("normal")}` })).toBeTruthy();
  });

  test("without the list of scenes the way on is the list itself", async () => {
    const { feed } = await openDemo({ demo_list: () => { throw refusal("error.internal"); } });
    await feed.send("demo", homeOf(first));
    screen.getByRole("button", { name: "장면 고르기" }).focus();
    await tell("demo-state", over("normal"));
    expect(bar().querySelector(".main")?.textContent).toBe("장면 고르기");
    expect(screen.getAllByRole("button", { name: "장면 고르기" })).toHaveLength(1);
    expect(document.activeElement).toBe(bar().querySelector(".main"));
  });
});

describe("what the window says about itself", () => {
  test("a picture that may be old is called old, next to the headline", async () => {
    const { feed } = await openDemo();
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    await feed.send("demo", homeOf(first));
    await tell("demo-state", stateOf("normal", 1, { picture: 2 }));
    await act(async () => { await vi.advanceTimersByTimeAsync(2600); });
    expect(screen.getByRole("main").textContent).toContain("지금 보이는 화면은 조금 전 것일 수 있어요");
    await feed.send("demo", homeOf(stepOf("normal", 1)));
    expect(screen.getByRole("main").textContent).not.toContain("조금 전 것일 수");
    vi.useRealTimers();
  });

  test("a screen without room for the recording is told, and the scene plays all the same", async () => {
    const { feed } = await openDemo();
    await feed.send("demo", homeOf(first));
    await tell("demo-state", newScene("recording", { tooSmallFor: { width: 1280, height: 800 } }));
    await feed.send("demo", homeOf(stepOf("recording", 0)));
    expect(screen.getByRole("region", { name: "데모 재생" }).textContent).toContain("화면이 작아 창 크기를 바꾸지 않았어요. 녹화용 크기는 1280×800이에요.");
  });

  test("the demo mark stands on the left of the header, and what is opened stands beside the map and leaves it alone", async () => {
    const { feed } = await openDemo();
    await feed.send("demo", homeOf(first));
    const mark = screen.getByText("데모 데이터");
    expect(mark.compareDocumentPosition(screen.getByRole("button", { name: "데모 끝내기" }))).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(mark.closest(".appbar")).toBeTruthy();
    await userEvent.click(sitePlace());
    expect((await screen.findByRole("complementary", { name: "사이트" })).closest("main")).toBe(screen.getByRole("main"));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByText("데모 데이터")).toBe(mark);
  });

  test("a new scene starts with nothing opened from the old one", async () => {
    const { feed } = await openDemo();
    await feed.send("demo", homeOf(first));
    await userEvent.click(sitePlace());
    expect(await screen.findByRole("complementary", { name: "사이트" })).toBeTruthy();
    await tell("demo-state", newScene("traffic-surge"));
    await feed.send("demo", homeOf(stepOf("traffic-surge", 0)), 2);
    expect(screen.getByRole("region", { name: "데모 재생" }).textContent).toContain(titleOf("traffic-surge"));
    expect(screen.queryByRole("complementary")).toBeNull();
  });

  test("a scene about another service shows the name of that service", async () => {
    const service = DEMOS.find((one) => one.id === "pause-risk")!.service!;
    const { feed } = await openDemo();
    await feed.send("demo", homeOf(first));
    expect(document.querySelector(".home-service")?.textContent).toBe(texts["demo.service"]);
    await tell("demo-state", newScene("pause-risk"));
    await feed.send("demo", homeOf(stepOf("pause-risk", 0)), 2);
    expect(document.querySelector(".home-service")?.textContent).toBe((texts as Record<string, string>)[service.key]);
  });

  test("the caption is read out when it changes", async () => {
    const { feed } = await openDemo();
    await feed.send("demo", homeOf(first));
    const caption = screen.getByText("사용자의 요청이 사이트를 지나 데이터베이스까지 흘러요");
    expect(caption.getAttribute("aria-live")).toBe("polite");
    await tell("demo-state", stateOf("normal", 1, { picture: 2 }));
    await feed.send("demo", homeOf(stepOf("normal", 1)), 2);
    expect(caption.textContent).toContain("새 배포가 연결되면");
  });
});
