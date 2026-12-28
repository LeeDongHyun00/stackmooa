import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import { homeOf, liveNow, stepOf } from "../test/home.ts";
import { answer, homeFeed, refusal } from "../test/rust.ts";
import { useHome } from "./useHome.ts";

const first = homeOf(stepOf("normal", 0));
const second = homeOf(stepOf("normal", 1));
const now = liveNow(stepOf("normal", 0));
const newer = liveNow(stepOf("normal", 1));

test("구독하고, 올 때마다 새 화면으로 바꾼다", async () => {
  const feed = homeFeed();
  const asked = answer(feed.answers);
  const { result } = renderHook(() => useHome("demo"));
  expect(result.current).toMatchObject({ update: null, error: null, isLate: false });
  await feed.send("demo", first);
  expect(result.current.update?.snapshot).toEqual(first);
  await feed.send("demo", second);
  expect(result.current.update?.snapshot).toEqual(second);
  expect(asked).toMatchObject([{ name: "home_subscribe", args: { serviceId: "demo" } }]);
});

test("서비스를 바꾸면 앞 서비스의 화면을 보이지 않는다", async () => {
  const feed = homeFeed();
  answer(feed.answers);
  const { result, rerender } = renderHook(({ id }) => useHome(id), { initialProps: { id: "demo" } });
  await feed.send("demo", first);
  rerender({ id: "other" });
  expect(result.current.update).toBeNull();
  await feed.send("other", second);
  await feed.send("demo", first);
  expect(result.current.update?.snapshot).toEqual(second);
});

test("다른 서비스에 다녀오면 옛 화면 대신 새로 올 때까지 기다린다", async () => {
  const feed = homeFeed();
  answer(feed.answers);
  const { result, rerender } = renderHook(({ id }) => useHome(id), { initialProps: { id: "demo" } });
  await feed.send("demo", first);
  rerender({ id: "other" });
  rerender({ id: "demo" });
  expect(result.current.update).toBeNull();
});

test("구독하지 못하면 까닭을 준다", async () => {
  const error = refusal("error.internal");
  answer({ home_subscribe: () => { throw error; } });
  const { result } = renderHook(() => useHome("demo"));
  await waitFor(() => expect(result.current.error).toEqual(error));
  expect(result.current.update).toBeNull();
});

test("볼 서비스가 없으면 Rust에 묻지 않고, 생기면 구독한다", async () => {
  const feed = homeFeed();
  const asked = answer(feed.answers);
  const { result, rerender } = renderHook(({ id }) => useHome(id), { initialProps: { id: null as string | null } });
  expect(result.current).toMatchObject({ update: null, error: null, isLate: false });
  expect(asked).toEqual([]);
  rerender({ id: "demo" });
  await feed.send("demo", first);
  rerender({ id: null });
  expect(result.current.update).toBeNull();
});

describe("오다가 사라진 화면", () => {
  afterEach(() => { vi.useRealTimers(); });

  const watch = async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const feed = homeFeed();
    const asked = answer(feed.answers);
    const hook = renderHook(({ wanted }) => useHome("demo", wanted), { initialProps: { wanted: 1 } });
    const wait = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
    await wait(0);
    return { ...hook, feed, wait, times: () => asked.filter((one) => one.name === "home_subscribe").length };
  };

  test("있어야 할 화면이 오지 않으면 앞 화면을 둔 채 다시 묻고, 옛 화면일 수 있다고 말한다", async () => {
    const { feed, result, rerender, wait, times } = await watch();
    await feed.send("demo", first);
    await wait(60_000);
    expect(times()).toBe(1);
    rerender({ wanted: 2 });
    await wait(2400);
    expect([times(), result.current.isLate]).toEqual([1, false]);
    await wait(200);
    expect(times()).toBe(2);
    expect(result.current).toMatchObject({ update: { picture: 1, snapshot: first }, error: null, isLate: true });
    await feed.send("demo", second);
    expect(result.current).toMatchObject({ update: { picture: 2, snapshot: second }, error: null, isLate: false });
    await wait(60_000);
    expect(times()).toBe(2);
    // 다음에 또 빠지면 처음부터 다시 잰다.
    rerender({ wanted: 3 });
    await wait(100);
    expect(result.current.isLate).toBe(false);
  });

  test("화면은 왔는데 번호를 알리는 소식이 없어도 다시 묻는다", async () => {
    const { feed, result, wait, times } = await watch();
    await feed.send("demo", first);
    await feed.send("demo", second);
    await wait(2600);
    expect([times(), result.current.isLate]).toEqual([2, true]);
  });

  test("소식이 잇달아 와도 처음 빠진 때부터 잰다", async () => {
    const { feed, rerender, wait, times } = await watch();
    await feed.send("demo", first);
    for (const wanted of [2, 3, 4]) {
      rerender({ wanted });
      await wait(1000);
    }
    expect(times()).toBe(2);
  });

  test("보이는 화면이 있으면 그만두지 않고, 없으면 세 번 뒤에 그만둔다", async () => {
    const { feed, result, rerender, wait, times } = await watch();
    await feed.send("demo", first);
    rerender({ wanted: 2 });
    for (let turn = 0; turn < 6; turn += 1) await wait(2500);
    expect(times()).toBe(7);
    expect(result.current).toMatchObject({ update: { snapshot: first }, error: null, isLate: true });

    const other = await watch();
    for (let turn = 0; turn < 6; turn += 1) await other.wait(2500);
    expect(other.times()).toBe(3);
    expect(other.result.current).toMatchObject({ update: null, error: { code: "internal", retryable: true }, isLate: false });
  });

  test("어느 채널로 오든 더 새로운 화면만 받는다", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const channels: number[] = [];
    answer({ home_subscribe: ({ updates }) => { channels.push((updates as unknown as { id: number }).id); return null; } });
    const { result } = renderHook(() => useHome("demo"));
    await act(async () => { await vi.advanceTimersByTimeAsync(2600); });
    const [slow, newer] = channels;
    if (slow === undefined || newer === undefined) throw new Error("두 번 구독한다");
    const { runCallback } = (window as unknown as { __TAURI_INTERNALS__: { runCallback: (id: number, data: unknown) => void } }).__TAURI_INTERNALS__;
    act(() => runCallback(slow, { index: 0, message: { picture: 1, snapshot: first } }));
    expect(result.current.update?.snapshot).toEqual(first);
    act(() => runCallback(newer, { index: 0, message: { picture: 3, snapshot: second } }));
    act(() => runCallback(slow, { index: 1, message: { picture: 2, snapshot: first } }));
    expect(result.current.update?.snapshot).toEqual(second);
  });
});

describe("the own service, where nobody says which picture is due", () => {
  afterEach(() => { vi.useRealTimers(); });

  const watch = async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const feed = homeFeed();
    const asked = answer(feed.answers);
    const hook = renderHook(() => useHome("own"));
    const wait = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
    await wait(0);
    return { ...hook, feed, wait, times: () => asked.filter((one) => one.name === "home_subscribe").length };
  };

  test("a picture that got lost comes with the next question, and meanwhile the old one may not count as new", async () => {
    const { feed, result, wait, times } = await watch();
    await feed.send("own", now);
    await wait(2600);
    await feed.send("own", now, 1);
    const before = times();
    // The second picture is lost, and the channel holds back everything after it.
    await wait(15_100);
    expect([times(), result.current.isLate]).toEqual([before + 1, false]);
    await wait(15_100);
    expect(result.current.isLate, "one answer may get lost").toBe(false);
    await wait(15_100);
    expect(result.current).toMatchObject({ update: { picture: 1 }, isLate: true, error: null });
    await feed.send("own", newer, 4);
    expect(result.current).toMatchObject({ update: { picture: 4, snapshot: newer }, isLate: false });
  });

  test("a picture that Rust only repeats grows old, however often it comes", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    let picture = 1;
    const made = Date.now();
    answer({ home_subscribe: ({ updates }) => {
      const { id } = updates as unknown as { id: number };
      (window as unknown as { __TAURI_INTERNALS__: { runCallback: (id: number, data: unknown) => void } }).__TAURI_INTERNALS__.runCallback(id, { index: 0, message: { picture, snapshot: { ...now, asOf: new Date(picture === 1 ? made : Date.now()).toISOString() } } });
      return null;
    } });
    const { result } = renderHook(() => useHome("own"));
    const wait = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
    for (let turn = 0; turn < 10; turn += 1) await wait(15_100);
    expect(result.current).toMatchObject({ update: { picture: 1 }, isLate: false });
    for (let turn = 0; turn < 3; turn += 1) await wait(15_100);
    expect(result.current.isLate).toBe(true);
    picture = 2;
    await wait(15_100);
    expect(result.current).toMatchObject({ update: { picture: 2 }, isLate: false });
  });

  test("whoever wakes the PC or opens the window doesn't read the old picture as new", async () => {
    const { feed, result } = await watch();
    await feed.send("own", now);
    expect(result.current.isLate).toBe(false);
    const clock = vi.spyOn(Date, "now").mockReturnValue(Date.now() + 3_600_000);
    act(() => { window.dispatchEvent(new Event("focus")); });
    expect(result.current.isLate).toBe(true);
    expect(result.current.ageMs).toBeGreaterThanOrEqual(3_600_000);
    clock.mockRestore();
  });

  test("a picture that was made long ago is old in the moment it comes, unless only the clock is wrong", async () => {
    const madeAgo = (ms: number, clockSkewSec: number | null = null) => ({ ...now, asOf: new Date(Date.now() - ms).toISOString(), monitor: { ...now.monitor, clockSkewSec } });
    const { feed, result } = await watch();
    await feed.send("own", madeAgo(8 * 3_600_000));
    expect(result.current.isLate).toBe(true);
    expect(result.current.ageMs).toBeGreaterThanOrEqual(8 * 3_600_000);
    await feed.send("own", madeAgo(8 * 3_600_000, 8 * 3600));
    expect(result.current.isLate).toBe(false);
  });

  test("why Rust says no stays the same while it is asked again", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const error = refusal("error.not_found", { code: "not_found" });
    answer({ home_subscribe: () => { throw error; } });
    const codes = new Set<string | undefined>();
    const { result } = renderHook(() => { const state = useHome("own"); codes.add(state.error?.code); return state; });
    for (let turn = 0; turn < 8; turn += 1) await act(async () => { await vi.advanceTimersByTimeAsync(15_100); });
    expect(result.current.error).toEqual(error);
    expect([...codes]).toEqual([undefined, "not_found"]);
  });

  test("that there is no first picture yet is no failure for the first seconds", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    answer({ home_subscribe: () => { throw refusal("error.not_found", { code: "not_found" }); } });
    const codes = new Set<string | undefined>();
    const { result } = renderHook(() => { const state = useHome("own"); codes.add(state.error?.code); return state; });
    const wait = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
    for (const ms of [0, 2600, 2600]) {
      await wait(ms);
      expect(result.current).toMatchObject({ update: null, error: null });
    }
    await wait(2600);
    expect(result.current.error?.code).toBe("not_found");
    answer({ home_subscribe: () => { throw refusal("error.internal", { code: "internal" }); } });
    await wait(15_100);
    codes.clear();
    await wait(15_100);
    await wait(15_100);
    expect([...codes].filter((code) => code !== "internal"), "the older answer doesn't come back in between").toEqual([]);
  });

  test("the first picture may take as long as it wants", async () => {
    const { feed, result, wait } = await watch();
    for (let turn = 0; turn < 4; turn += 1) await wait(2600);
    expect(result.current).toMatchObject({ update: null, error: { code: "internal" } });
    await wait(60_000);
    await feed.send("own", now);
    expect(result.current).toMatchObject({ update: { snapshot: now }, error: null });
  });
});
