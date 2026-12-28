import { act, renderHook } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { SignsOfLife } from "../../docs/stage1/contracts/life.ts";
import { answer } from "../test/rust.ts";
import { useLife } from "./useLife.ts";

const LIFE: SignsOfLife = { dayStart: "2026-12-15T00:00:00Z", readTo: null, isWhole: false, someMissing: false, saves: { kind: "unknown", reason: "timeout" }, acts: [], table: null };

test("asks again with every new picture, and forgets what it knew when the question fails", async () => {
  let works = true;
  const asked = answer({ life_today: () => { if (!works) throw new Error("no"); return LIFE; } });
  const { result, rerender } = renderHook(({ id, asOf }: { id: string | null; asOf: string }) => useLife(id, asOf), { initialProps: { id: "a" as string | null, asOf: "1" } });
  await vi.waitFor(() => expect(result.current).toEqual(LIFE));
  works = false;
  rerender({ id: "a", asOf: "2" });
  await vi.waitFor(() => expect(result.current).toBeNull());
  expect(asked).toHaveLength(2);
});

test("says nothing of one service about another, and asks nothing without one", async () => {
  const asked = answer({ life_today: ({ serviceId }) => (serviceId === "a" ? LIFE : null) });
  const { result, rerender } = renderHook(({ id }: { id: string | null }) => useLife(id, "1"), { initialProps: { id: "a" as string | null } });
  await vi.waitFor(() => expect(result.current).toEqual(LIFE));
  rerender({ id: "b" });
  expect(result.current).toBeNull();
  await act(async () => rerender({ id: null }));
  expect(asked).toHaveLength(2);
});
