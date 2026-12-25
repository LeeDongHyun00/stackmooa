import { useEffect, useState } from "react";
import type { Playhead } from "./useDemo.ts";

const TICK_MS = 250;

/** Rust speaks up only when something changes. In between, the bar counts on by itself, never past the end. */
export function usePosition({ state, heardAt }: Playhead, durationMs: number): number {
  const [now, setNow] = useState(heardAt);
  const { playing, atMs } = state;
  useEffect(() => {
    if (!playing) return undefined;
    const timer = setInterval(() => setNow(performance.now()), TICK_MS);
    return () => clearInterval(timer);
  }, [playing]);
  const passed = playing ? Math.max(0, now - heardAt) : 0;
  return Math.min(atMs + passed, durationMs);
}
