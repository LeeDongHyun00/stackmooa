import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import { DEMOS, homeOf, stateOf, stepOf } from "../../test/home.ts";
import { answer, homeFeed, later, refusal, tell } from "../../test/rust.ts";
import { useDemo } from "./useDemo.ts";

test("a demo that was ended before Rust heard of it is never started", async () => {
  const stopped = later<null>();
  const names = () => asked.map((one) => one.name).filter((name) => name.startsWith("demo_"));
  const asked = answer({
    ...homeFeed().answers, demo_stop: () => stopped.promise,
    demo_start: () => stateOf("normal", 0),
  });
  const { result } = renderHook(() => useDemo());
  act(() => result.current.start());
  await waitFor(() => expect(asked.map((one) => one.name)).toContain("home_subscribe"));
  act(() => result.current.stop());
  // This start waits for the stop. It is ended while it waits.
  act(() => result.current.start());
  act(() => result.current.stop());
  await act(async () => stopped.resolve(null));
  expect(names()).toEqual(["demo_start", "demo_stop", "demo_stop"]);
  expect(result.current).toMatchObject({ isOpening: false, shown: null, problem: null });
});

describe("what never comes", () => {
  afterEach(() => { vi.useRealTimers(); });

  const STATE = stateOf("normal", 0);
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
  const fakeTimers = () => vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });

  test.each([
    ["the first picture", {}],
    ["the answer to the start", { demo_start: never }],
    ["the answer to the subscription", { home_subscribe: never }],
  ])("without %s opening ends after 8 seconds, says so and can be tried again", async (_, answers) => {
    fakeTimers();
    const { feed, result, times } = demo(answers);
    act(() => result.current.start());
    await wait(7000);
    expect(result.current).toMatchObject({ isOpening: true, problem: null });
    await wait(1500);
    expect(result.current).toMatchObject({ isOpening: false, shown: null, problem: { code: "internal", retryable: true } });
    expect(times("demo_stop")).toBe(1);
    // It stays that way, and the reason with it.
    const subscribed = times("home_subscribe");
    await wait(15_000);
    expect(result.current.problem).toMatchObject({ code: "internal", retryable: true });
    expect([times("demo_stop"), times("home_subscribe")]).toEqual([1, subscribed]);
    // Rust has ended the demo, so a picture that comes now must not open it.
    if (subscribed > 0 && !("home_subscribe" in answers)) await feed.send("demo", homeOf(stepOf("normal", 0)));
    expect(result.current.shown).toBeNull();
    act(() => result.current.start());
    expect(result.current).toMatchObject({ isOpening: true, problem: null });
  });

  test("a stop that is never answered holds the next start back for 2 seconds only", async () => {
    fakeTimers();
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

  const picture = (id: string, step: number) => homeOf(stepOf(id, step));
  const opened = async (answers: Parameters<typeof answer>[0] = {}) => {
    fakeTimers();
    const all = demo(answers);
    act(() => all.result.current.start());
    await wait(0);
    await all.feed.send("demo", picture("normal", 0));
    /** What the window shows: scene, run, playing, and the moment of the picture */
    const seen = () => {
      const shown = all.result.current.shown;
      return shown && { id: shown.playhead.state.id, caption: shown.playhead.state.caption, playing: shown.playhead.state.playing, asOf: shown.snapshot.asOf };
    };
    const step = (id: string, index: number, playing = true) => ({ id, caption: stepOf(id, index).caption, playing, asOf: stepOf(id, index).asOf });
    return { ...all, seen, step };
  };

  test("a step whose picture got lost keeps the old words too, says so and is asked for again", async () => {
    const { feed, result, times, seen, step } = await opened();
    await wait(10_000);
    expect(times("home_subscribe")).toBe(1);
    await tell("demo-state", stateOf("normal", 1, { picture: 2 }));
    expect(seen()).toEqual(step("normal", 0));
    expect(result.current.isLate).toBe(false);
    await wait(2600);
    expect(times("home_subscribe")).toBe(2);
    expect(result.current).toMatchObject({ isLate: true, problem: null });
    expect(seen()).toEqual(step("normal", 0));
    await feed.send("demo", picture("normal", 1), 2);
    expect(seen()).toEqual(step("normal", 1));
    expect(result.current.isLate).toBe(false);
    expect(times("demo_stop")).toBe(0);
  });

  test("a picture never shows before its words, whichever comes first", async () => {
    const { feed, seen, step } = await opened();
    await feed.send("demo", picture("normal", 1), 2);
    expect(seen()).toEqual(step("normal", 0));
    await tell("demo-state", stateOf("normal", 1, { picture: 2 }));
    expect(seen()).toEqual(step("normal", 1));
  });

  const pickLost = { demo_start: ({ scenarioId }: { scenarioId: string }) => (scenarioId === "normal" ? stateOf("normal", 0) : never()) };

  test("a scene whose answer never comes starts with its event", async () => {
    const { feed, result, seen, step } = await opened(pickLost);
    act(() => result.current.pick("open-table", false));
    expect(result.current.isChanging).toBe(true);
    await feed.send("demo", picture("open-table", 0), 2);
    expect(seen()).toEqual(step("normal", 0));
    await tell("demo-state", stateOf("open-table", 0, { run: 2, picture: 2 }));
    expect(seen()).toEqual(step("open-table", 0));
    expect(result.current.isChanging).toBe(false);
    await wait(9000);
    expect(result.current.refused).toBeNull();
  });

  test("a scene of which only the picture comes is asked about again, without mixing it with the old words", async () => {
    const { feed, result, times, seen, step } = await opened(pickLost);
    act(() => result.current.pick("open-table", false));
    await feed.send("demo", picture("open-table", 0), 2);
    await wait(2600);
    expect([times("home_subscribe"), result.current.isLate]).toEqual([2, true]);
    expect(seen()).toEqual(step("normal", 0));
    // Rust repeats the state when the window asks again.
    await tell("demo-state", stateOf("open-table", 0, { run: 2, picture: 2 }));
    expect(seen()).toEqual(step("open-table", 0));
  });

  test("a scene of which nothing comes ends the wait after 8 seconds and says so", async () => {
    const { result, seen, step } = await opened(pickLost);
    act(() => result.current.pick("open-table", false));
    await wait(7900);
    expect(result.current).toMatchObject({ isChanging: true, refused: null });
    await wait(200);
    expect(result.current).toMatchObject({ isChanging: false, refused: { what: "scene", error: { code: "internal" } } });
    expect(seen()).toEqual(step("normal", 0));
  });

  test("an answer that comes after a newer event changes nothing", async () => {
    const slow = later<ReturnType<typeof stateOf>>();
    const { feed, result, seen, step } = await opened({ demo_start: ({ scenarioId }) => (scenarioId === "normal" ? stateOf("normal", 0) : slow.promise) });
    act(() => result.current.pick("open-table", false));
    await tell("demo-state", stateOf("open-table", 0, { run: 2, picture: 2 }));
    await feed.send("demo", picture("open-table", 0), 2);
    await tell("demo-state", stateOf("open-table", 0, { run: 3, picture: 2, playing: false }));
    await act(async () => slow.resolve(stateOf("open-table", 0, { run: 2, picture: 2 })));
    expect(seen()).toEqual(step("open-table", 0, false));
    await tell("demo-state", stateOf("open-table", 1, { run: 2, picture: 2 }));
    expect(seen()).toEqual(step("open-table", 0, false));
  });

  test("a pause whose event got lost shows through its answer", async () => {
    const { result, seen, step } = await opened({ demo_control: () => stateOf("normal", 0, { run: 2, playing: false }) });
    act(() => result.current.control("pause"));
    await wait(100);
    expect(seen()).toEqual(step("normal", 0, false));
  });

  test("an end that got lost is asked for, because it has no picture of its own that would be missed", async () => {
    const { seen, times } = await opened();
    const { durationMs, steps } = DEMOS.find((one) => one.id === "normal")!;
    await tell("demo-state", stateOf("normal", steps.length - 1, { atMs: durationMs - 1000 }));
    await wait(3000);
    expect(times("home_subscribe")).toBe(1);
    await wait(600);
    expect(times("home_subscribe")).toBe(2);
    await wait(2600);
    expect(times("home_subscribe"), "that answer may get lost too").toBe(3);
    await tell("demo-state", stateOf("normal", steps.length - 1, { run: 2, atMs: durationMs, playing: false }));
    expect(seen()?.playing).toBe(false);
    await wait(10_000);
    expect(times("home_subscribe")).toBe(3);
  });

  test("a window that is seen again asks whether Rust paused meanwhile", async () => {
    const { times } = await opened();
    act(() => { document.dispatchEvent(new Event("visibilitychange")); });
    expect(times("home_subscribe")).toBe(2);
  });

  test("a scene that did not start says so until it is read, also when the window is hidden and the old scene is paused", async () => {
    const { result } = await opened({
      demo_start: ({ scenarioId }) => { if (scenarioId === "normal") return stateOf("normal", 0); throw refusal("error.internal"); },
      demo_control: () => stateOf("normal", 0, { run: 2, playing: false }),
    });
    act(() => result.current.pick("open-table", false));
    await wait(0);
    const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    act(() => { document.dispatchEvent(new Event("visibilitychange")); });
    await wait(0);
    hidden.mockRestore();
    expect(result.current.shown?.playhead.state.playing).toBe(false);
    act(() => result.current.control("pause"));
    await wait(0);
    expect(result.current.refused?.what).toBe("scene");
    act(() => result.current.forgetRefused());
    expect(result.current.refused).toBeNull();
  });
});
