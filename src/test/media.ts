import { act } from "@testing-library/react";
import { vi } from "vitest";

const listeners = new Set<() => void>();
let now = { dark: false, still: true };

/** 운영체제의 밝기와 움직임. jsdom에는 matchMedia가 없다. */
export function setMedia(change: Partial<typeof now>): void {
  now = { ...now, ...change };
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query.includes("dark") ? now.dark : now.still,
    addEventListener: (_: string, work: () => void) => listeners.add(work),
    removeEventListener: (_: string, work: () => void) => listeners.delete(work),
  }));
  act(() => listeners.forEach((work) => work()));
}
