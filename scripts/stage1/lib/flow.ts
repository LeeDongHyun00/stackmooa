// The values of each road (H-2b). A road shows only its own values. Where they come from is data: docs/stage1/registry/roads.json.

import type { Caller, FlowEdge, FlowNode } from "../../../docs/stage1/contracts/ingest.ts";
import type { Vocabulary } from "../../../docs/stage1/contracts/registry.ts";
import type { EdgeFlow, TargetState } from "../../../docs/stage1/contracts/screen.ts";
import { callersFrom, hasTwin, programsFor, ROADS, roadEntry } from "./map.ts";
import { looksBad } from "./seen.ts";
import { unreadable, type VerdictInput } from "./verdict.ts";
import { expireCoverage, readMetric, readUsual, stepOf, type MetricQuery } from "./world.ts";

export const FLOW_WINDOW_SEC = 300;
const SLOW_TIMES = 2;
const SLOW_MS = 500;
/** Failures it takes to paint a road. One or two stay in the ratio only. */
const FAILURES_TO_PAINT = 3;

export type FlowInput = VerdictInput & { vocabulary: Vocabulary };

const UNKNOWN_VALUES = { perMinute: null, errorRatio: null, latencyMs: null, windowSec: FLOW_WINDOW_SEC, failing: false, slow: false, basis: "unknown" as const };

/** Requests and failures on a road. Null means that they can't be told. */
interface Counted { requests: number; errors: number | null; isGuessed: boolean }

function read(input: FlowInput, metric: string, target: string, windowSec: number, caller?: Caller): number | null {
  const query: MetricQuery = { metric, target, ...(caller ? { dims: { caller } } : {}) };
  const agg = metric === "http.latency_ms" ? "avg" : "sum";
  const value = readMetric(input.world, input.vocabulary, query, { agg, windowSec, offsetSec: 0, now: input.now });
  return typeof value === "number" ? value : null;
}

function endsOf(input: FlowInput, edge: FlowEdge): { from: FlowNode; to: FlowNode } {
  const find = (id: string) => input.world.topology.nodes.find((node) => node.id === id)!;
  return { from: find(edge.from), to: find(edge.to) };
}

/** Where the numbers of the road are counted. */
function countedAt(input: FlowInput, edge: FlowEdge): string | null {
  switch (roadEntry(input.world.topology.nodes, edge)?.source) {
    case "callers": case "to": return edge.to;
    case "from": return edge.from;
    // Only the functions of the same project. Another project's visitors are not this site's.
    case "functions": return input.world.topology.nodes.find((node) => node.kind === "vercel.functions" && node.groupId === endsOf(input, edge).to.groupId)?.id ?? null;
    default: return null;
  }
}

/** Is the place read now? If not, values from before the cut are not values of now. */
function isReadable(input: FlowInput, place: string): boolean {
  const node = input.world.topology.nodes.find((one) => one.id === place);
  return node?.presence === "present" && unreadable(input, place, node.kind) === null;
}

/** Totals from the usage counts say how many came, not who. Unless the callers add up to the total, the road's share is not known. */
function sumOfCallers(input: FlowInput, metric: string, target: string, windowSec: number, callers: Caller[]): number | null {
  const total = read(input, metric, target, windowSec);
  const each = ROADS.callers.map(({ caller }) => ({ caller, value: read(input, metric, target, windowSec, caller) ?? 0 }));
  if (total === null || each.reduce((sum, one) => sum + one.value, 0) < total) return null;
  return each.filter(({ caller }) => callers.includes(caller)).reduce((sum, one) => sum + one.value, 0);
}

function countCallers(input: FlowInput, edge: FlowEdge, windowSec: number): Counted | null {
  const { nodes } = input.world.topology;
  const { from, to } = endsOf(input, edge);
  if (hasTwin(nodes, from, to)) return null;
  const callers = callersFrom(nodes, from, to);
  const requests = sumOfCallers(input, "http.requests", edge.to, windowSec, callers);
  if (requests === null) return null;
  const unlabelled = programsFor(nodes, to).includes(from) ? (read(input, "http.requests", edge.to, windowSec, "unknown") ?? 0) : 0;
  // These requests may have come from here or from somewhere else. Nobody knows how many each sent.
  if (!callers.includes("unknown") && unlabelled > 0 && requests === 0) return null;
  return { requests, errors: sumOfCallers(input, "http.server_errors", edge.to, windowSec, callers), isGuessed: unlabelled > 0 };
}

function count(input: FlowInput, edge: FlowEdge, place: string, windowSec: number): Counted | null {
  const road = roadEntry(input.world.topology.nodes, edge)!;
  if (road.source === "callers") return countCallers(input, edge, windowSec);
  const requests = read(input, "http.requests", place, windowSec);
  return requests === null ? null : { requests, errors: read(input, "http.server_errors", place, windowSec), isGuessed: false };
}

/**
 * The road's own time, or the place's if the log does not split it. Each compared with its own usual.
 * While that is still being learned the road is not called slow: the place may be slow because of somebody else.
 */
function timeOf(input: FlowInput, edge: FlowEdge, windowSec: number): { latency: number | null; slow: boolean } {
  const road = roadEntry(input.world.topology.nodes, edge)!;
  const isSlow = (latency: number, dims?: Record<string, string>): boolean | null => {
    const usual = readUsual(input.world, input.vocabulary, { metric: "http.latency_ms", target: edge.to, dims }, { windowSec: FLOW_WINDOW_SEC, now: input.now });
    return usual === "learning" ? null : latency >= SLOW_MS && latency >= SLOW_TIMES * usual.value;
  };
  const whole = read(input, "http.latency_ms", edge.to, windowSec);
  const wholeSlow = whole !== null && (isSlow(whole) ?? false);
  if (road.source !== "callers") return { latency: whole, slow: wholeSlow };
  const { from, to } = endsOf(input, edge);
  const parts = callersFrom(input.world.topology.nodes, from, to).flatMap((caller) => {
    const [ms, requests] = [read(input, "http.latency_ms", edge.to, windowSec, caller), read(input, "http.requests", edge.to, windowSec, caller) ?? 0];
    return ms !== null && requests > 0 ? [{ caller, ms, requests }] : [];
  });
  if (!parts.length) return { latency: whole, slow: wholeSlow };
  const all = parts.reduce((sum, one) => sum + one.requests, 0);
  return { latency: parts.reduce((sum, one) => sum + one.ms * one.requests, 0) / all, slow: parts.some(({ caller, ms }) => isSlow(ms, { caller }) ?? false) };
}

const thousandth = (value: number): number => Math.round(value * 1000) / 1000;

/** states: what was decided about each place. If the place that gave the values has a problem going on, one or two failures paint the road too. */
export function flowOf(given: FlowInput, edge: FlowEdge, states: TargetState[]): EdgeFlow {
  const input = { ...given, world: expireCoverage(given.world, given.now) };
  const road = roadEntry(input.world.topology.nodes, edge);
  const none: EdgeFlow = { edge: edge.id, ...UNKNOWN_VALUES, ...(road?.lasting ? { lasting: true } : {}) };
  const place = countedAt(input, edge);
  if (!road || !place || !isReadable(input, place)) return none;
  const windowSec = Math.max(FLOW_WINDOW_SEC, stepOf(input.world, input.vocabulary, { metric: "http.requests", target: place }, input.now) ?? 0);
  const counted = count(input, edge, place, windowSec);
  if (!counted) return none;
  const { requests, errors, isGuessed } = counted;
  const isFiring = states.some((state) => state.target === place && state.verdict === "firing");
  const failing = road.failures !== "unknown" && errors !== null && looksBad(requests, errors) && (errors >= FAILURES_TO_PAINT || isFiring);
  if (road.lasting) return { ...none, windowSec, failing, basis: "measured" };
  // Without requests there is nothing to measure. "0%" or a time from before would say that all is fine.
  const hasShare = road.failures === "counted" && errors !== null && requests > 0;
  const timeouts = road.failures === "counted" && requests > 0 ? read(input, "http.timeouts", place, windowSec) : null;
  const time = road.hasTime && requests > 0 && isReadable(input, edge.to) ? timeOf(input, edge, windowSec) : { latency: null, slow: false };
  return {
    edge: edge.id,
    perMinute: Math.round((requests * 600) / windowSec) / 10,
    errorRatio: hasShare ? thousandth(errors / requests) : null,
    latencyMs: time.latency === null ? null : Math.round(time.latency),
    windowSec, failing, slow: time.slow,
    basis: road.measured && !isGuessed ? "measured" : "estimated",
    ...(timeouts === null ? {} : { timeoutRatio: thousandth(timeouts / requests) }),
  };
}
