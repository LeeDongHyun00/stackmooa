// What a problem said when it opened and each time it got worse. A Finding only holds its latest title and highest severity,
// so the timeline (H-5) needs this to say what was true at the time. The app keeps it with the problem (finding.body_json).

import type { Message, Severity } from "../../../docs/stage1/contracts/common.ts";
import type { Finding } from "../../../docs/stage1/contracts/screen.ts";
import { SEVERITY_RANK, type EngineState } from "./engine.ts";

export interface Step { at: string; severity: Severity; title: Message }
/** The key is the problem and when it first opened, because the same problem can come back later (9-5). */
export type Steps = Record<string, Step[]>;

export const stepKey = ({ id, startedAt }: Pick<Finding, "id" | "startedAt">): string => `${id}@${startedAt}`;

function withStep(steps: Step[] | undefined, { severity, title, startedAt, updatedAt }: Finding): Step[] {
  if (!steps) return [{ at: startedAt, severity, title }];
  // Only a new highest severity counts. A problem that wavers between two severities does not fill the timeline.
  const isWorse = steps.every((step) => SEVERITY_RANK[step.severity] < SEVERITY_RANK[severity]);
  return isWorse ? [...steps, { at: updatedAt, severity, title }] : steps;
}

/** Call after every tick. Returns new steps and leaves the given ones as they are. */
export function remember(steps: Steps, state: EngineState): Steps {
  const findings = Object.values(state).flatMap(({ finding }) => (finding ? [finding] : []));
  return Object.fromEntries(findings.map((finding) => {
    const mine = steps[stepKey(finding)];
    return [stepKey(finding), finding.status === "open" || !mine ? withStep(mine, finding) : mine];
  }));
}
