import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, test } from "vitest";
import type { AppStart, Settings, UpdateInfo } from "../docs/stage1/contracts/ipc.ts";
import { App } from "./App.tsx";
import { setMedia } from "./test/media.ts";
import { StrictMode } from "react";
import { answer, later, refusal, SETTINGS, START, tell } from "./test/rust.ts";

const started = (change: Partial<AppStart>) => ({ app_start: () => ({ ...START, ...change }) });
const headline = () => screen.findByRole("heading", { level: 1 });

async function openSettings() {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "설정" }));
  return { user, panel: within(screen.getByRole("dialog", { name: "설정" })) };
}

describe("앱을 켤 때", () => {
  test("연결한 서비스가 없으면 괜찮다고 하지 않고 없다고 말한다", async () => {
    answer();
    render(<App />);
    expect((await headline()).textContent).toBe("아직 지켜보는 서비스가 없어요");
    expect(document.body.textContent).not.toContain("괜찮아요");
    expect(screen.getByText("현재 버전 0.0.1")).toBeTruthy();
  });

  test("첫 화면의 그림은 꾸밈이라 스크린리더가 읽지 않는다", async () => {
    answer();
    const { container } = render(<App />);
    await headline();
    expect(container.querySelector(".welcome-picture")?.getAttribute("aria-hidden")).toBe("true");
  });

  test("설정을 다 읽기 전에는 읽고 있다고 말한다", async () => {
    const start = later<AppStart>();
    answer({ app_start: () => start.promise });
    setMedia({ still: true });
    render(<App />);
    expect(screen.getByText(/설정을 읽고 있어요|Reading your settings/)).toBeTruthy();
    start.resolve(START);
    await headline();
    await waitFor(() => expect(screen.queryByText("설정을 읽고 있어요")).toBeNull());
  });

  test("저장된 언어와 밝기, 움직임을 문서에 적는다", async () => {
    answer(started({ settings: { ...SETTINGS, locale: "en", theme: "dark", motion: "reduced" } }));
    setMedia({ still: false });
    render(<App />);
    expect((await headline()).textContent).toBe("Not watching any service yet");
    expect(document.documentElement.lang).toBe("en");
    expect(document.documentElement.dataset).toMatchObject({ theme: "dark", motion: "reduce" });
  });

  test("시스템을 따르면 운영체제가 바뀔 때 함께 바뀐다", async () => {
    answer();
    render(<App />);
    await headline();
    expect(document.documentElement.dataset["theme"]).toBe("light");
    setMedia({ dark: true });
    expect(document.documentElement.dataset["theme"]).toBe("dark");
  });

  test("자료를 열지 못하면 까닭을 말하고 다시 해 보게 한다", async () => {
    let times = 0;
    answer({ app_start: () => { times += 1; if (times === 1) throw refusal("error.storage_full", { code: "storage_full" }); return START; } });
    render(<App />);
    await waitFor(() => expect(document.body.textContent).toMatch(/디스크가 가득 차서|The disk is full/));
    // 시작 화면이 걷히지 않으면 버튼이 보여도 누를 수 없다.
    await waitFor(() => expect(screen.getByRole("main").closest("[inert]")).toBeNull());
    await userEvent.click(screen.getByRole("button", { name: /다시 시도하기|Try again|Retry/i }));
    await waitFor(() => expect(document.body.textContent).toContain("아직 지켜보는 서비스가 없어요"));
    expect(document.activeElement).toBe(screen.getByRole("main"));
  });

  test("다시 해도 소용없으면 버튼을 두지 않는다", async () => {
    answer({ app_start: () => { throw refusal("error.storage_newer", { code: "storage_newer", retryable: false }); } });
    render(<App />);
    await headline();
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("시작하지 못했을 때", () => {
  const failed = (change: Partial<Parameters<typeof refusal>[1]> = {}) => ({ app_start: () => { throw refusal("error.storage_full", { code: "storage_full", ...change }); } });

  test("두 번 실패해도 다시 시도할 수 있다", async () => {
    const asked = answer(failed());
    render(<App />);
    const retry = await screen.findByRole("button", { name: /다시 시도하기|Try again/ });
    for (const times of [2, 3]) {
      await userEvent.click(retry);
      await waitFor(() => expect(asked.filter((one) => one.name === "app_start")).toHaveLength(times));
      await waitFor(() => expect(retry.getAttribute("aria-busy")).toBe("false"));
    }
  });

  test("다시 시도하는 동안 버튼이 바쁘다고 말하고, 또 눌러도 한 번만 부른다", async () => {
    const again = later<AppStart>();
    let times = 0;
    answer({ app_start: () => { times += 1; if (times === 1) throw refusal("error.storage_full", { code: "storage_full" }); return again.promise; } });
    render(<App />);
    const retry = await screen.findByRole("button", { name: /다시 시도하기|Try again/ });
    await userEvent.click(retry);
    await waitFor(() => expect(retry.getAttribute("aria-busy")).toBe("true"));
    await userEvent.click(retry);
    expect(times).toBe(2);
    again.resolve(START);
    await waitFor(() => expect(document.body.textContent).toContain("아직 지켜보는 서비스가 없어요"));
  });

  test("받아 둔 새 판이 있으면 여기서도 설치할 수 있다", async () => {
    const asked = answer({ ...failed({ retryable: false }), update_check: () => ({ version: "0.0.2", ready: true }), update_install: () => later<null>().promise });
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: /설치하고 다시 켜기|Install/ }));
    expect(asked.map((one) => one.name)).toContain("update_install");
  });
});

describe("창을 닫아도 켜져 있다는 안내", () => {
  const TITLE = "창을 닫아도 StackMooa는 켜져 있어요";

  test("처음 닫은 뒤 다시 열면 보이고, 확인하면 Rust에 적는다", async () => {
    const asked = answer();
    render(<App />);
    await headline();
    expect(screen.queryByText(TITLE)).toBeNull();
    await tell("still-open", {});
    expect(screen.getByText(TITLE)).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "알겠어요" }));
    expect(screen.queryByText(TITLE)).toBeNull();
    expect(asked.map((one) => one.name)).toContain("still_open_seen");
    expect(document.activeElement).toBe(screen.getByRole("main"));
  });

  test("웹뷰가 새로 만들어져도 아직 확인하지 않았으면 보인다", async () => {
    answer(started({ stillOpenNotice: true }));
    render(<App />);
    expect(await screen.findByText(TITLE)).toBeTruthy();
  });
});

describe("설정", () => {
  test("열면 첫 초점이 닫기 버튼에 있다", async () => {
    answer();
    const { panel } = await openSettings();
    expect(document.activeElement).toBe(panel.getByRole("button", { name: "닫기" }));
  });

  test("언어를 바꾸면 화면이 바로 바뀐다", async () => {
    const asked = answer();
    const { user } = await openSettings();
    await user.click(screen.getByRole("radio", { name: "English" }));
    expect(screen.getByRole("dialog", { name: "Settings" })).toBeTruthy();
    await waitFor(() => expect(asked).toContainEqual({ name: "settings_set", args: { change: { locale: "en" } } }));
  });

  test.each([["로그인하면 켜기", "autostart"], ["운영체제 알림", "osNotifications"], ["화면 구석의 작은 창", "edgeWindow"]] as const)("%s 스위치는 제 칸만 바꾼다", async (name, field) => {
    const asked = answer();
    const { user, panel } = await openSettings();
    const one = panel.getByRole<HTMLInputElement>("switch", { name });
    for (const value of [false, true]) {
      await user.click(one);
      await waitFor(() => expect(asked.filter(({ name }) => name === "settings_set").at(-1)?.args).toEqual({ change: { [field]: value } }));
      expect(one.checked).toBe(value);
    }
  });

  test("앱 밖에서 끈 자동 실행을 설정을 열 때와 창으로 돌아올 때 다시 읽는다", async () => {
    let autostart = true;
    answer({ app_start: () => ({ ...START, settings: { ...SETTINGS, autostart } }) });
    render(<App />);
    const open = await screen.findByRole("button", { name: "설정" });
    autostart = false;
    await userEvent.click(open);
    const one = screen.getByRole<HTMLInputElement>("switch", { name: "로그인하면 켜기" });
    await waitFor(() => expect(one.checked).toBe(false));
    autostart = true;
    window.dispatchEvent(new Event("focus"));
    await waitFor(() => expect(one.checked).toBe(true));
  });

  test("다시 읽는 사이에 바꾼 것은 옛 값으로 덮지 않는다", async () => {
    const old = later<AppStart>();
    let times = 0;
    answer({ app_start: () => { times += 1; return times === 1 ? START : old.promise; } });
    const { user, panel } = await openSettings();
    const dark = panel.getByRole<HTMLInputElement>("radio", { name: "어둡게" });
    await user.click(dark);
    await waitFor(() => expect(document.documentElement.dataset["theme"]).toBe("dark"));
    old.resolve(START);
    await new Promise((done) => { setTimeout(done, 20); });
    expect(times).toBe(2);
    expect(dark.checked).toBe(true);
  });

  test("저장이 늦을 때 창으로 돌아와도 누른 것을 옛 값으로 되돌리지 않는다", async () => {
    const save = later<Settings>();
    const asked = answer({ settings_set: () => save.promise });
    const { user, panel } = await openSettings();
    const reads = () => asked.filter((one) => one.name === "app_start").length;
    const autostart = panel.getByRole<HTMLInputElement>("switch", { name: "로그인하면 켜기" });
    await user.click(autostart);
    const before = reads();
    window.dispatchEvent(new Event("focus"));
    await new Promise((done) => { setTimeout(done, 20); });
    expect(autostart.checked).toBe(false);
    expect(reads()).toBe(before);
    save.resolve({ ...SETTINGS, autostart: false });
    // 저장이 끝나면 다시 읽는다. 읽지 않는 것이 그동안뿐인지 본다.
    await waitFor(() => { window.dispatchEvent(new Event("focus")); expect(reads()).toBeGreaterThan(before); });
  });

  test("다시 읽은 뒤의 저장이 실패하면 다시 읽은 값으로 되돌린다", async () => {
    let autostart = true;
    answer({ app_start: () => ({ ...START, settings: { ...SETTINGS, autostart } }), settings_set: () => { throw refusal("error.storage_full"); } });
    render(<App />);
    const open = await screen.findByRole("button", { name: "설정" });
    autostart = false;
    await userEvent.click(open);
    const one = screen.getByRole<HTMLInputElement>("switch", { name: "로그인하면 켜기" });
    await waitFor(() => expect(one.checked).toBe(false));
    await userEvent.click(screen.getByRole("radio", { name: "어둡게" }));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(one.checked).toBe(false);
    expect(screen.getByRole<HTMLInputElement>("radio", { name: "어둡게" }).checked).toBe(false);
  });

  test("저장하지 못하면 되돌리고 그 자리에 까닭을 적는다", async () => {
    answer({ settings_set: () => { throw refusal("settings.autostart_turned_off", { code: "invalid_input" }); }, ...started({ settings: { ...SETTINGS, autostart: false } }) });
    const { user, panel } = await openSettings();
    const autostart = panel.getByRole<HTMLInputElement>("switch", { name: "로그인하면 켜기" });
    await user.click(autostart);
    expect((await panel.findByRole("alert")).textContent).toBe("시스템 설정에서 꺼져 있어 켜지 못했어요");
    expect(autostart.checked).toBe(false);
  });

  test("잇달아 바꾸면 차례로 저장하고, 앞의 답이 뒤에 누른 것을 되돌리지 않는다", async () => {
    const first = later<Settings>();
    const asked = answer({ settings_set: ({ change }) => (change.theme === "dark" ? first.promise : { ...SETTINGS, theme: "dark", ...change }) });
    const { user, panel } = await openSettings();
    const still = panel.getByRole<HTMLInputElement>("radio", { name: "줄이기" });
    await user.click(panel.getByRole("radio", { name: "어둡게" }));
    await user.click(still);
    const saves = () => asked.filter((one) => one.name === "settings_set").length;
    expect(saves()).toBe(1);
    first.resolve({ ...SETTINGS, theme: "dark" });
    await waitFor(() => expect(saves()).toBe(2));
    expect(still.checked).toBe(true);
    await waitFor(() => expect(document.documentElement.dataset["theme"]).toBe("dark"));
  });

  test("하나를 저장한 뒤 다음 것이 실패하면 저장된 데까지만 되돌리고, 다시 열면 까닭은 없다", async () => {
    answer({ settings_set: ({ change }) => { if (change.motion) throw refusal("error.storage_full"); return { ...SETTINGS, ...change }; } });
    const { user, panel } = await openSettings();
    await user.click(panel.getByRole("radio", { name: "어둡게" }));
    await user.click(panel.getByRole("radio", { name: "줄이기" }));
    expect(await panel.findByRole("alert")).toBeTruthy();
    expect(panel.getByRole<HTMLInputElement>("radio", { name: "어둡게" }).checked).toBe(true);
    expect(panel.getByRole<HTMLInputElement>("radio", { name: "줄이기" }).checked).toBe(false);
    await user.click(panel.getByRole("button", { name: "닫기" }));
    await user.click(await screen.findByRole("button", { name: "설정" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  test("닫으면 판이 사라진다", async () => {
    answer();
    const { user, panel } = await openSettings();
    await user.click(panel.getByRole("button", { name: "닫기" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });
});

describe("새 버전", () => {
  const found: UpdateInfo = { version: "0.0.2", ready: true };

  test("받아 두면 알리고, 거둬들이면 알림도 거둔다", async () => {
    answer();
    render(<App />);
    await headline();
    await tell("update-ready", found);
    expect(screen.getByText("0.0.2 버전을 받아 두었어요")).toBeTruthy();
    await tell("update-withdrawn", { version: "0.0.2" });
    expect(screen.queryByText("0.0.2 버전을 받아 두었어요")).toBeNull();
  });

  test("설치하는 동안 다시 눌러도 한 번만 부른다", async () => {
    const asked = answer({ update_check: () => found, update_install: () => later<null>().promise });
    render(<App />);
    const install = await screen.findByRole("button", { name: "설치하고 다시 켜기" });
    await userEvent.click(install);
    await userEvent.click(install);
    expect(asked.filter((one) => one.name === "update_install")).toHaveLength(1);
    expect(install.getAttribute("aria-busy")).toBe("true");
  });

  test("설치하지 못하면 까닭을 말하고 다시 누를 수 있다", async () => {
    answer({ update_check: () => found, update_install: () => { throw refusal("error.update_not_verified", { code: "update_unavailable" }); } });
    render(<App />);
    const install = await screen.findByRole("button", { name: "설치하고 다시 켜기" });
    await userEvent.click(install);
    expect(await screen.findByText(/진짜 새 버전인지 확인하지 못해/)).toBeTruthy();
    expect(install.getAttribute("aria-busy")).toBe("false");
  });

  test("그사이 거둬들였으면 설치할 것이 없다고 말한다", async () => {
    answer({ update_check: () => found, update_install: () => { throw refusal("update.nothing_to_install", { code: "not_found", retryable: false }); } });
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: "설치하고 다시 켜기" }));
    expect(await screen.findByText("지금은 설치할 새 버전이 없어요")).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByRole("main"));
    expect(screen.queryByRole("button", { name: "설치하고 다시 켜기" })).toBeNull();
  });

  test("설치하지 못한 판을 거둬들이면 그 까닭도 함께 거둔다", async () => {
    answer({ update_check: () => found, update_install: () => { throw refusal("error.update_not_verified", { code: "update_unavailable" }); } });
    render(<StrictMode><App /></StrictMode>);
    await userEvent.click(await screen.findByRole("button", { name: "설치하고 다시 켜기" }));
    await screen.findByText(/진짜 새 버전인지 확인하지 못해/);
    await tell("update-withdrawn", { version: "0.0.2" });
    expect(screen.queryByText(/진짜 새 버전인지 확인하지 못해/)).toBeNull();
  });

  test("켤 때 저절로 확인하다 실패한 것은 말하지 않고, 눌러서 확인한 것은 말한다", async () => {
    answer({ update_check: () => { throw refusal("update.not_set_up", { code: "not_found", retryable: false }); } });
    const { user, panel } = await openSettings();
    const words = "이 버전에는 자동 업데이트가 아직 들어 있지 않아요";
    expect(screen.queryByText(words)).toBeNull();
    await user.click(panel.getByRole("button", { name: "새 버전 확인하기" }));
    expect(await panel.findByText(words)).toBeTruthy();
  });

  test("서명이 맞지 않아 거절한 것은 묻지 않아도 다시 설치하라고 말한다", async () => {
    answer({ update_check: () => { throw refusal("error.update_not_verified", { code: "update_unavailable" }); } });
    render(<App />);
    expect(await screen.findByText(/배포 페이지에서 받아 다시 설치해 주세요/)).toBeTruthy();
  });

  test("최신 버전이면 버튼 위에서 그렇다고 말한다", async () => {
    answer();
    const { user, panel } = await openSettings();
    const check = panel.getByRole("button", { name: "새 버전 확인하기" });
    await user.click(check);
    const words = await panel.findByText("지금 최신 버전을 쓰고 있어요");
    // 작은 창에서는 버튼 아래가 잘린다.
    expect(words.compareDocumentPosition(check) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});
