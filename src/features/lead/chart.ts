// The minutes behind a problem: requests, and what failed of them, on one scale.

import type { Finding, HomeSnapshot, TargetDetail, Trend } from "../../../docs/stage1/contracts/screen.ts";

const MINUTE = 60_000;
/** Minutes shown: some before the problem, so that one sees what has changed */
const SPAN = { least: 24, most: 64, before: 10 };
/** With fewer values nobody can speak of a shape. */
const LEAST_MINUTES = 8;
const FAILURES = ["http.server_errors", "http.timeouts"] as const;
export type Failure = (typeof FAILURES)[number];

export interface Source { target: string; /** Drawn over the requests, if the problem rests on failures at this place */ failure: Failure | null }
export interface Bar { /** Start of the minute */ at: number; count: number; failed: number }
export interface MinuteChart { target: string; bars: Bar[]; failure: Failure | null; usual: number | null; from: number; to: number; /** The last deploy in it */ deployedAt: number | null }

/** Places whose minutes could explain the problem, in the order of its evidence */
export function sourcesOf({ evidence }: Pick<Finding, "evidence">): Source[] {
  const targets = [...new Set(evidence.flatMap(({ target }) => (target ? [target] : [])))];
  return targets.map((target) => ({ target, failure: FAILURES.find((failure) => evidence.some((one) => one.target === target && one.metric === failure)) ?? null }));
}

/** Value of every minute that could be read */
function minutesOf(trend: Trend): Map<number, number> {
  const start = Date.parse(trend.start);
  return new Map(trend.values.flatMap((value, i): [number, number][] => (value === null ? [] : [[start + i * MINUTE, value]])));
}

const usualOf = ({ usual, windowSec }: Trend): number | null => (typeof usual?.value === "number" && windowSec ? (usual.value * 60) / windowSec : null);

function chartOf({ target, failure }: Source, { trends }: TargetDetail, finding: Finding, { asOf, timeline }: HomeSnapshot): MinuteChart | null {
  const find = (metric: string): Trend | undefined => trends.find((one) => one.metric === metric && one.stepSec === 60);
  const requests = find("http.requests");
  const failures = failure ? find(failure) : undefined;
  if (!requests || (failure && !failures)) return null;
  const end = Date.parse(asOf);
  const minutes = Math.min(SPAN.most, Math.max(SPAN.least, (end - Date.parse(finding.startedAt)) / MINUTE + SPAN.before));
  const failed = failures && minutesOf(failures);
  // A minute whose failures are unknown stays empty. Its requests alone would look like a minute without failures.
  const bars = [...minutesOf(requests)]
    .filter(([at]) => at < end && at >= end - minutes * MINUTE && (!failed || failed.has(at)))
    .map(([at, count]) => ({ at, count, failed: Math.min(failed?.get(at) ?? 0, count) }));
  if (bars.length < LEAST_MINUTES) return null;
  const from = bars[0]!.at;
  const deploys = timeline.filter((one) => one.kind === "deployment.live").map((one) => Date.parse(one.at)).filter((at) => at > from && at <= end);
  return { target, bars, failure, usual: usualOf(requests), from, to: end, deployedAt: deploys.length > 0 ? Math.max(...deploys) : null };
}

/** The first place, in the order of the evidence, that has its minutes */
export function minuteChart(finding: Finding, details: readonly TargetDetail[], snapshot: HomeSnapshot): MinuteChart | null {
  for (const source of sourcesOf(finding)) {
    const detail = details.find((one) => one.target === source.target);
    const chart = detail && chartOf(source, detail, finding, snapshot);
    if (chart) return chart;
  }
  return null;
}
