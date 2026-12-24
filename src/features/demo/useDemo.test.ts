import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import { homeOf, stepOf } from "../../test/home.ts";
import { answer, homeFeed, later, tell } from "../../test/rust.ts";
import { useDemo } from "./useDemo.ts";

test("a demo that was ended before Rust heard of it is never started", async () => {
  const stopped = later<null>();
  const names = () => asked.map((one) => one.name).filter((name) => name.startsWith("demo_"));
  const asked = answer({
    ...homeFeed().answers, demo_stop: () => stopped.promise,
    demo_start: () => ({ id: "normal", playing: true, atMs: 0, caption: stepOf("normal", 0).caption }),
  });
  const { result } = renderHook(() => useDemo());
  act(() => result.current.start());
  await waitFor(() => expect(result.current.playhead).not.toBeNull());
  act(() => result.current.stop());
  // This start waits for the stop. It is ended while it waits.
  act(() => result.current.start());
  act(() => result.current.stop());
  await act(async () => stopped.resolve(null));
  expect(names()).toEqual(["demo_start", "demo_stop", "demo_stop"]);
  expect(result.current).toMatchObject({ isOpening: false, playhead: null, problem: null });
});

describe("what never comes", () => {
  afterEach(() => { vi.useRealTimers(); });

  const STATE = { id: "normal", playing: true, atMs: 0, caption: stepOf("normal", 0).caption };
  const never = () => new Promise<never>(() => undefined);
  // In small steps: React runs its effects, and with them starts the next timer, only between two of them.
  const wait = async (ms: number) => {
    for (let passed = 0; passed <= ms; passed += 100) await act(async () => { await vi.advanceTimersByTimeAsync(passed === 0 ? 0 : 100); });
  };
  const demo = (answers: Parameters<typeof answer>[0] = {}) => {
    const feed = homeFeed();
    const asked = answer({ ...feed.answers, demo_start: () => STATE, demo_stop: () => null, ...answers });
    const { result } = renderHook(() => useDemo());
    return { feed, result, times: (name: string) => asked.filter((one) => one.name === name).length };
  };
  const useFakeTimers = () => vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });

  test.each([
    ["the first picture", {}],
    ["the answer to the start", { demo_start: never }],
    ["the answer to the subscription", { home_subscribe: never }],
  ])("without %s opening ends after 8 seconds, says so and can be tried again", async (_, answers) => {
    useFakeTimers();
    const { feed, result, times } = demo(answers);
    act(() => result.current.start());
    await wait(7000);
    expect(result.current).toMatchObject({ isOpening: true, problem: null });
    await wait(1500);
    expect(result.current).toMatchObject({ isOpening: false, snapshot: null, problem: { code: "internal", retryable: true } });
    expect(times("demo_stop")).toBe(1);
    // It stays that way, and the reason with it.
    const subscribed = times("home_subscribe");
    await wait(15_000);
    expect(result.current.problem).toMatchObject({ code: "internal", retryable: true });
    expect([times("demo_stop"), times("home_subscribe")]).toEqual([1, subscribed]);
    // Rust has ended the demo, so a picture that comes now must not open it.
    if (subscribed > 0 && !("home_subscribe" in answers)) await feed.send("demo", homeOf(stepOf("normal", 0)));
    expect(result.current.snapshot).toBeNull();
    act(() => result.current.start());
    expect(result.current).toMatchObject({ isOpening: true, problem: null });
  });

  test("a stop that is never answered holds the next start back for 2 seconds only", async () => {
    useFakeTimers();
    const { feed, result, times } = demo({ demo_stop: never });
    act(() => result.current.start());
    await wait(0);
    await feed.send("demo", homeOf(stepOf("normal", 0)));
    act(() => result.current.stop());
    act(() => result.current.start());
    await wait(1900);
    expect(times("demo_start")).toBe(1);
    await wait(200);
    expect(times("demo_start")).toBe(2);
  });

  test("a step whose picture got lost is asked for again, and the old picture stays until then", async () => {
    useFakeTimers();
    const { feed, result, times } = demo();
    act(() => result.current.start());
    await wait(0);
    const [first, second] = [0, 1].map((index) => homeOf(stepOf("normal", index)));
    if (!first || !second) throw new Error("two steps");
    await feed.send("demo", first);
    await wait(10_000);
    expect(times("home_subscribe")).toBe(1);
    await tell("demo-state", { ...STATE, atMs: 8000, caption: stepOf("normal", 1).caption });
    await wait(2600);
    expect(times("home_subscribe")).toBe(2);
    expect(result.current).toMatchObject({ snapshot: first, problem: null });
    await feed.send("demo", second);
    expect(result.current.snapshot).toEqual(second);
    expect(times("demo_stop")).toBe(0);
  });
});
