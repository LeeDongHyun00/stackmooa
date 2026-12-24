import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { stepOf } from "../../test/home.ts";
import { answer, homeFeed, later } from "../../test/rust.ts";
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
