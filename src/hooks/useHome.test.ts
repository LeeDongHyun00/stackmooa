import { renderHook, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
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
