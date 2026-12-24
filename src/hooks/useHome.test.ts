import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import { homeOf, stepOf } from "../test/home.ts";
import { answer, homeFeed, refusal } from "../test/rust.ts";
import { useHome } from "./useHome.ts";

const first = homeOf(stepOf("normal", 0));
const second = homeOf(stepOf("normal", 1));

test("구독하고, 올 때마다 새 화면으로 바꾼다", async () => {
  const feed = homeFeed();
  const asked = answer(feed.answers);
  const { result } = renderHook(() => useHome("demo"));
  expect(result.current).toEqual({ snapshot: null, error: null });
  await feed.send("demo", first);
  expect(result.current.snapshot).toEqual(first);
  await feed.send("demo", second);
  expect(result.current.snapshot).toEqual(second);
  expect(asked).toMatchObject([{ name: "home_subscribe", args: { serviceId: "demo" } }]);
});

test("서비스를 바꾸면 앞 서비스의 화면을 보이지 않는다", async () => {
  const feed = homeFeed();
  answer(feed.answers);
  const { result, rerender } = renderHook(({ id }) => useHome(id), { initialProps: { id: "demo" } });
  await feed.send("demo", first);
  rerender({ id: "other" });
  expect(result.current.snapshot).toBeNull();
  await feed.send("other", second);
  await feed.send("demo", first);
  expect(result.current.snapshot).toEqual(second);
});

test("다른 서비스에 다녀오면 옛 화면 대신 새로 올 때까지 기다린다", async () => {
  const feed = homeFeed();
  answer(feed.answers);
  const { result, rerender } = renderHook(({ id }) => useHome(id), { initialProps: { id: "demo" } });
  await feed.send("demo", first);
  rerender({ id: "other" });
  rerender({ id: "demo" });
  expect(result.current.snapshot).toBeNull();
});

test("구독하지 못하면 까닭을 준다", async () => {
  const error = refusal("error.internal");
  answer({ home_subscribe: () => { throw error; } });
  const { result } = renderHook(() => useHome("demo"));
  await waitFor(() => expect(result.current.error).toEqual(error));
  expect(result.current.snapshot).toBeNull();
});

test("볼 서비스가 없으면 Rust에 묻지 않고, 생기면 구독한다", async () => {
  const feed = homeFeed();
  const asked = answer(feed.answers);
  const { result, rerender } = renderHook(({ id }) => useHome(id), { initialProps: { id: null as string | null } });
  expect(result.current).toEqual({ snapshot: null, error: null });
  expect(asked).toEqual([]);
  rerender({ id: "demo" });
  await feed.send("demo", first);
  rerender({ id: null });
  expect(result.current.snapshot).toBeNull();
});

describe("오다가 사라진 화면", () => {
  afterEach(() => { vi.useRealTimers(); });

  const watch = async (feed = homeFeed()) => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const asked = answer(feed.answers);
    const hook = renderHook(({ news }) => useHome("demo", news), { initialProps: { news: 0 } });
    const wait = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
    await wait(0);
    return { ...hook, feed, wait, times: () => asked.filter((one) => one.name === "home_subscribe").length };
  };

  test("소식이 있었는데 화면이 오지 않으면 앞 화면을 둔 채 다시 묻는다", async () => {
    const { feed, result, rerender, wait, times } = await watch();
    await feed.send("demo", first);
    await wait(60_000);
    expect(times()).toBe(1);
    rerender({ news: 1 });
    await wait(2400);
    expect(times()).toBe(1);
    await wait(200);
    expect(times()).toBe(2);
    expect(result.current).toEqual({ snapshot: first, error: null });
    await feed.send("demo", second);
    expect(result.current.snapshot).toEqual(second);
    await wait(60_000);
    expect(times()).toBe(2);
  });

  test("소식 뒤에 화면이 오면 다시 묻지 않는다", async () => {
    const { feed, rerender, wait, times } = await watch();
    await feed.send("demo", first);
    rerender({ news: 1 });
    await feed.send("demo", second);
    await wait(60_000);
    expect(times()).toBe(1);
  });

  test("다시 물어도 거듭 오지 않으면 옛 화면이라고 말하고, 오면 그 말을 거둔다", async () => {
    const { feed, result, rerender, wait, times } = await watch();
    await feed.send("demo", first);
    rerender({ news: 1 });
    await wait(2500);
    await wait(2500);
    expect(result.current.error).toBeNull();
    await wait(2500);
    expect(times()).toBe(4);
    expect(result.current).toMatchObject({ snapshot: first, error: { code: "internal", retryable: true } });
    await feed.send("demo", second);
    expect(result.current).toEqual({ snapshot: second, error: null });
    rerender({ news: 2 });
    await wait(2500);
    expect(times()).toBe(5);
    expect(result.current.error).toBeNull();
  });

  test("늦게 온 화면은 앞의 채널로 와도 받지만, 더 새로운 채널로 온 뒤에는 받지 않는다", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const channels: number[] = [];
    answer({ home_subscribe: ({ updates }) => { channels.push((updates as unknown as { id: number }).id); return null; } });
    const { result } = renderHook(() => useHome("demo"));
    await act(async () => { await vi.advanceTimersByTimeAsync(2600); });
    const [slow, newer] = channels;
    if (slow === undefined || newer === undefined) throw new Error("두 번 구독한다");
    const { runCallback } = (window as unknown as { __TAURI_INTERNALS__: { runCallback: (id: number, data: unknown) => void } }).__TAURI_INTERNALS__;
    act(() => runCallback(slow, { index: 0, message: first }));
    expect(result.current.snapshot).toEqual(first);
    act(() => runCallback(newer, { index: 0, message: second }));
    act(() => runCallback(slow, { index: 1, message: first }));
    expect(result.current.snapshot).toEqual(second);
  });
});
