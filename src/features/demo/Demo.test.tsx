import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, test } from "vitest";
import type { DemoState } from "../../../docs/stage1/contracts/ipc.ts";
import { App } from "../../App.tsx";
import { homeOf, stepOf } from "../../test/home.ts";
import { answer, homeFeed, later, refusal, SETTINGS, START, tell } from "../../test/rust.ts";

const first = stepOf("normal", 0);
const STARTED: DemoState = { id: "normal", playing: false, atMs: 0, caption: first.caption };
const tryDemo = () => screen.findByRole("button", { name: "데모로 둘러보기" });
const welcome = "아직 지켜보는 서비스가 없어요";

async function openDemo(more: Parameters<typeof answer>[0] = {}) {
  const feed = homeFeed();
  const asked = answer({ ...feed.answers, demo_start: () => STARTED, demo_stop: () => null, ...more });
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
    expect(screen.getByText("찾지 못했어요")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "다시 시도하기" })).toBeNull();
    expect((await tryDemo()).getAttribute("aria-busy")).toBe("false");
  });

  test("a demo that the window cannot listen to does not run on for nobody", async () => {
    const { names } = await openDemo({ home_subscribe: () => { throw refusal("error.internal"); } });
    await waitFor(() => expect(names().filter((name) => name === "demo_stop")).toHaveLength(1));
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
