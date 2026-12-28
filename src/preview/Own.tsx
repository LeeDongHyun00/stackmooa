import { type ReactNode, useMemo } from "react";
import type { DemoStep } from "../../docs/stage1/contracts/demo.ts";
import type { AppError } from "../../docs/stage1/contracts/ipc.ts";
import { LiveView } from "../features/connect/LiveHome.tsx";
import { liveNow } from "../test/home.ts";

export type OwnState = "own-waiting" | "own-failed" | "own-map" | "own-late";

const LATE_MS = 4 * 60_000;
const SERVICE = { id: "own", name: "my-shop" };
const FAILED: AppError = { code: "read_failed", message: { key: "error.read_failed" }, retryable: true, reason: null };
const nothing = (): void => undefined;

/** The home of the own service with the chosen scene: /preview.html?connect=own-late&demo=open-table&step=2&bar=off */
export function Own({ state, step, tools }: { state: OwnState; step: DemoStep; tools: ReactNode }) {
  const snapshot = useMemo(() => liveNow(step), [step]);
  const isLate = state === "own-late";
  const hasPicture = isLate || state === "own-map";
  const shown = { update: hasPicture ? { picture: 1, snapshot, hasUnreadable: false } : null, error: state === "own-failed" ? FAILED : null, isLate, ageMs: isLate ? LATE_MS : 0 };
  return <LiveView service={SERVICE} tools={tools} notices={null} focusMain={nothing} state={shown} />;
}
