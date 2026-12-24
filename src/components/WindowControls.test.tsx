import { mockWindows } from "@tauri-apps/api/mocks";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { App } from "../App.tsx";
import { ErrorBoundary } from "../ErrorBoundary.tsx";
import type { AppStart } from "../../docs/stage1/contracts/ipc.ts";
import { answer, later, refusal } from "../test/rust.ts";

const WINDOWS = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)";
const on = (system: string) => vi.spyOn(navigator, "userAgent", "get").mockReturnValue(system);
const windowCalls = (asked: { name: string }[]) => asked.map(({ name }) => name).filter((name) => /minimize|toggle_maximize|\|close/.test(name));

beforeEach(() => { on(WINDOWS); });
afterEach(() => { vi.restoreAllMocks(); });
const dragged = (selector: string) => document.querySelector(selector)?.getAttribute("data-tauri-drag-region");

function start(isMaximized = () => false) {
  const asked = answer({}, isMaximized);
  mockWindows("main");
  render(<App />);
  return asked;
}

describe("창 버튼", () => {
  test("누르면 창을 최소화하고, 최대화하고, 닫는다", async () => {
    const user = userEvent.setup();
    const asked = start();
    await user.click(await screen.findByRole("button", { name: "최소화" }));
    await user.click(screen.getByRole("button", { name: "최대화" }));
    await user.click(screen.getByRole("button", { name: "창 닫기" }));
    expect(windowCalls(asked)).toEqual(["plugin:window|minimize", "plugin:window|toggle_maximize", "plugin:window|close"]);
  });

  test("최대화한 창에서는 이전 크기로 되돌린다고 말한다", async () => {
    let isMaximized = false;
    start(() => isMaximized);
    await screen.findByRole("button", { name: "최대화" });
    isMaximized = true;
    window.dispatchEvent(new Event("resize"));
    expect(await screen.findByRole("button", { name: "이전 크기로" })).toBeTruthy();
  });

  test("설정을 열어 두어도 그 안에서 창을 다룰 수 있고, 창 버튼이 설정을 닫지 않는다", async () => {
    const user = userEvent.setup();
    const asked = start();
    await user.click(await screen.findByRole("button", { name: "설정" }));
    const drawer = screen.getByRole("dialog", { name: "설정" });
    await user.click(within(drawer).getByRole("button", { name: "최소화" }));
    expect(windowCalls(asked)).toEqual(["plugin:window|minimize"]);
    expect(screen.getByRole("dialog", { name: "설정" })).toBeTruthy();
    // 설정을 열면 첫 초점은 창 버튼이 아니라 설정의 것으로 간다.
    expect(within(drawer).getAllByRole("button")[0]?.textContent).toBe("닫기");
  });

  test("화면이 고장 나도 창은 닫을 수 있다", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    answer();
    mockWindows("main");
    const Broken = () => { throw new Error("고장"); };
    render(<ErrorBoundary><Broken /></ErrorBoundary>);
    await waitFor(() => expect(screen.getByRole("button", { name: /창 닫기|Close window/ })).toBeTruthy());
  });

  test("macOS에서는 운영체제의 버튼을 쓰므로 그리지 않는다", async () => {
    on(MAC);
    start();
    await screen.findByRole("button", { name: "설정" });
    expect(screen.queryByRole("button", { name: "창 닫기" })).toBeNull();
  });

  test.each([["ko-KR", ["최소화", "최대화", "창 닫기"]], ["en-US", ["Minimize", "Maximize", "Close window"]]])("시작하지 못한 화면에도 셋이 있다(%s)", async (language, names) => {
    vi.spyOn(navigator, "language", "get").mockReturnValue(language);
    answer({ app_start: () => { throw refusal("error.storage_full", { code: "storage_full" }); } });
    mockWindows("main");
    // 저장된 언어를 못 읽었으므로 컴퓨터의 언어를 쓴다. 그것은 파일을 읽을 때 한 번 정해진다.
    vi.resetModules();
    const { App: Fresh } = await import("../App.tsx");
    render(<Fresh />);
    await waitFor(() => expect(screen.getByRole("main").closest("[inert]")).toBeNull());
    for (const name of names) expect(screen.getByRole("button", { name })).toBeTruthy();
  });
});

describe("창을 끌 수 있는 자리", () => {
  test("앱 머리와 설정의 위쪽", async () => {
    start();
    await userEvent.click(await screen.findByRole("button", { name: "설정" }));
    expect(dragged(".appbar")).toBe("deep");
    expect(document.querySelector<HTMLElement>(".appbar")?.dataset["ownFrame"]).toBe("true");
    expect(dragged(".drawer-bar")).toBe("true");
  });

  test("시작 화면", () => {
    answer({ app_start: () => later<AppStart>().promise });
    mockWindows("main");
    render(<App />);
    expect(dragged(".splash")).toBe("deep");
  });

  test("고장 난 화면", () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    answer();
    mockWindows("main");
    const Broken = () => { throw new Error("고장"); };
    render(<ErrorBoundary><Broken /></ErrorBoundary>);
    expect(dragged(".broken")).toBe("true");
  });
});

test("흉내 낸 Rust도 권한을 주지 않은 창 명령은 거절한다", async () => {
  answer();
  mockWindows("main");
  await expect(getCurrentWindow().setFullscreen(true)).rejects.toThrow("set_fullscreen");
  await expect(getCurrentWindow().startDragging()).resolves.toBeNull();
});
