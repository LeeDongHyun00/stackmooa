// What a problem said when it opened and each time it got worse. A Finding only holds its latest title and highest severity,
// so the timeline (H-5) needs this to say what was true at the time. The app keeps it with the problem (finding.body_json).

import type { Message, Severity } from "../../../docs/stage1/contracts/common.ts";
import type { Evidence, Finding } from "../../../docs/stage1/contracts/screen.ts";
import { SEVERITY_RANK, type EngineState } from "./engine.ts";

/** The title and the numbers of one moment. They are kept together so that they never contradict each other. */
export interface Told { title: Message; evidence: Evidence[] }

export interface Step {
  at: string;
  severity: Severity;
  title: Message;
  /** What was said when it was at its worst at this severity. A finished problem is remembered by it. */
  worst: Told;
}
/** The key is the problem and when it first opened, because the same problem can come back later (9-5). */
export type Steps = Record<string, Step[]>;

export const stepKey = ({ id, startedAt }: Pick<Finding, "id" | "startedAt">): string => `${id}@${startedAt}`;

/** The less of these is left, the worse. */
const BETTER_WHEN_HIGH = ["evidence.memory_free"];

/** How bad it is, by the number in the title or else by the first evidence. Only "times" and "percent" in a title say so: a smaller number of days is worse. */
function sizeOf({ title, evidence }: Told): number {
  const inTitle = Object.values(title.params ?? {}).flatMap((one) => (one.type === "times" || one.type === "percent" ? [one.value] : []));
  if (inTitle.length) return Math.max(...inTitle);
  const [first] = evidence;
  if (!first || !["count", "ms", "percent"].includes(first.value.type)) return -Infinity;
  const [now, before] = [Number(first.value.value), first.compare && Number(first.compare.value.value)];
  const isFalling = BETTER_WHEN_HIGH.includes(first.label.key) || (before !== undefined && now < before);
  return isFalling ? -now : now;
}

/** A finished problem says how bad it got, not how it looked just before the end. */
export function atItsWorst(finding: Finding, steps: Steps): Finding {
  const worst = steps[stepKey(finding)]?.at(-1)?.worst;
  return finding.status === "resolved" && worst ? { ...finding, severity: finding.peakSeverity, ...worst } : finding;
}

function withStep(steps: Step[] | undefined, { severity, title, evidence, startedAt, updatedAt }: Finding): Step[] {
  const told: Told = { title, evidence };
  if (!steps) return [{ at: startedAt, severity, title, worst: told }];
  // Only a new highest severity counts. A problem that wavers between two severities does not fill the timeline.
  const isWorse = steps.every((step) => SEVERITY_RANK[step.severity] < SEVERITY_RANK[severity]);
  if (isWorse) return [...steps, { at: updatedAt, severity, title, worst: told }];
  const last = steps.at(-1)!;
  // From two moments that were equally bad the later one is kept. Without a number to compare, that is the last thing it said.
  const isAsBad = last.severity === severity && (last.worst.title.key !== title.key || sizeOf(told) >= sizeOf(last.worst));
  return isAsBad ? [...steps.slice(0, -1), { ...last, worst: told }] : steps;
}

/** Call after every tick. Returns new steps and leaves the given ones as they are. */
export function remember(steps: Steps, state: EngineState): Steps {
  const findings = Object.values(state).flatMap(({ finding }) => (finding ? [finding] : []));
  return Object.fromEntries(findings.map((finding) => {
    const mine = steps[stepKey(finding)];
    return [stepKey(finding), finding.status === "open" || !mine ? withStep(mine, finding) : mine];
  }));
}
