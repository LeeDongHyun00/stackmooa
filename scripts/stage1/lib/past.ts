// Problems that no state points to any more: the same problem came back after more than an hour, or its place is gone.
// They stay in the timeline as they were last shown. The app reads them from the table of findings.

import type { Finding } from "../../../docs/stage1/contracts/screen.ts";
import type { EngineState } from "./engine.ts";
import { atItsWorst, stepKey, type Steps } from "./steps.ts";

export interface Past {
  /** What the last step showed. Only that can become the past: what stood behind another problem was never told. */
  shown: Finding[];
  findings: Finding[];
  steps: Steps;
}

export const NO_PAST: Past = { shown: [], findings: [], steps: {} };

/** Call after every tick. `steps`: those from before it. */
export function rememberPast(past: Past, steps: Steps, state: EngineState, shown: Finding[]): Past {
  const kept = new Set(Object.values(state).flatMap(({ finding }) => (finding ? [stepKey(finding)] : [])));
  const gone = past.shown.filter((finding) => !kept.has(stepKey(finding)));
  if (!gone.length) return { ...past, shown };
  const mine = gone.flatMap((finding) => (steps[stepKey(finding)] ? [[stepKey(finding), steps[stepKey(finding)]!] as const] : []));
  return { shown, findings: [...past.findings, ...gone.map((finding) => atItsWorst(finding, steps))], steps: { ...past.steps, ...Object.fromEntries(mine) } };
}
