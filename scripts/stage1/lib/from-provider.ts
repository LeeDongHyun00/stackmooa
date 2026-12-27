// Turns rows the providers answered into messages. This is what the parsers named in collectors/*.json have to do in stage 4,
// written down so that nobody has to guess: which requests are the app's own, who asked, and what a complete look-back is.

import type { IsoTime, Label } from "../../../docs/stage1/contracts/common.ts";
import type { Caller, IngestItem, MetricSeries, NodeKind, Provider, SeenCall, SeenPlace, TopologyUpdate } from "../../../docs/stage1/contracts/ingest.ts";
import { TOLERATED_SEC } from "./clock.ts";
import { ROADS } from "./map.ts";

const HEALTH_CHECK = "supabase.health";
/** Where a check may stand in the log, the nearest first. The clocks of this PC and the provider may be this far apart. */
const CLOCK_SLACKS_SEC = [0, TOLERATED_SEC / 2, -TOLERATED_SEC / 2, TOLERATED_SEC, -TOLERATED_SEC];
const iso = (time: number): IsoTime => new Date(time * 1000).toISOString().replace(".000Z", "Z");

/** The project a collector asked about. */
export interface Asked { id: string; provider: Provider; label?: Label; region?: string }
/**
 * One health check of the app and what it got. A check that got a 5xx must not look like a user whose request failed.
 * none: the app gave up before an answer came. What the log says about it is not known, so no failure is put down to it.
 */
export interface HealthCheck { at: number; answer: "ok" | "refused" | "failed" | "none" }
export interface Span { from: number; stepSec: number; steps: number }

const targetOf = (kind: NodeKind, { id }: Asked): string => `${kind.split(".").at(-1)}@${id.split("@").at(-1)}`;

export function seenMessage(collector: string, group: Asked, asOf: number, complete: boolean, places: SeenPlace[] = [], calls: SeenCall[] = []): TopologyUpdate {
  return { type: "topology", collector, group, asOf: iso(asOf), complete, places, calls };
}

/** What a project's list or a deployment says it has. An empty complete list means the project has none. */
export const listed = (collector: string, group: Asked, asOf: number, kinds: NodeKind[], complete = true): TopologyUpdate =>
  seenMessage(collector, group, asOf, complete, kinds.map((kind) => ({ kind, firstSeenAt: iso(asOf), lastSeenAt: iso(asOf) })));

/** First and last step with at least one request, by the start of the step. */
function whenSeen(counts: number[], { from, stepSec }: Span): { firstSeenAt: IsoTime; lastSeenAt: IsoTime } | null {
  const first = counts.findIndex((count) => count > 0);
  return first < 0 ? null : { firstSeenAt: iso(from + first * stepSec), lastSeenAt: iso(from + counts.findLastIndex((count) => count > 0) * stepSec) };
}

const inStep = ({ from, stepSec }: Span, time: number): number => Math.floor((time - from) / stepSec);

/** A request of the app's own that was found in the counts. */
interface Own { step: number; answer: HealthCheck["answer"] }

/** The app's own health checks ask Supabase too. Returns which requests of which step were the app's own. Never more than there were. */
function ownRequests(countedIn: string, place: NodeKind, counts: number[], span: Span, healthChecks: HealthCheck[]): Own[] {
  const each = ROADS.ownChecks.filter((one) => one.by === HEALTH_CHECK && one.countedIn === countedIn && one.place === place).reduce((sum, one) => sum + one.requests, 0);
  return healthChecks.flatMap((check) => Array.from({ length: each }, () => check)).reduce<Own[]>((own, { at, answer }) => {
    // The provider writes its own time. Near the edge of a step the request may be in the next one or the one before.
    const step = CLOCK_SLACKS_SEC.map((slack) => inStep(span, at + slack)).find((i) => i >= 0 && i < counts.length && counts[i]! > own.filter((one) => one.step === i).length);
    return step === undefined ? own : [...own, { step, answer }];
  }, []);
}

const perStepOf = (own: Own[], { steps }: Span): number[] => Array.from({ length: steps }, (_, i) => own.filter((one) => one.step === i).length);

const minus = (a: number[], b: number[]): number[] => a.map((value, i) => value - b[i]!);

const series = (metric: string, target: string, { from, stepSec }: Span, values: (number | null)[], dims?: Record<string, string>): MetricSeries =>
  ({ type: "metric", metric, target, ...(dims ? { dims } : {}), start: iso(from), stepSec, values, quality: "measured" });

/** A step that is not over yet has no count: what is there so far would look like few requests. */
const overOnly = (values: (number | null)[], { from, stepSec }: Span, asOf: number): (number | null)[] =>
  values.map((value, i) => (from + (i + 1) * stepSec > asOf ? null : value));
const withoutUnfinished = (values: MetricSeries[], span: Span, asOf: number): MetricSeries[] => values.map((one) => ({ ...one, values: overOnly(one.values, span, asOf) }));

export interface UsageAnswer { group: Asked; asOf: number; span: Span; /** Requests of each step, by place. */ rows: Partial<Record<NodeKind, number[]>>; healthChecks: HealthCheck[]; complete: boolean }

/** usage.api-counts: one number for each place, nobody knows who asked. */
export function fromUsage(collector: "supabase.usage_recent" | "supabase.usage_daily", { group, asOf, span, rows, healthChecks, complete }: UsageAnswer): IngestItem[] {
  const read = Object.entries(rows).map(([name, counts]) => {
    const kind = name as NodeKind;
    const own = perStepOf(ownRequests(collector, kind, counts, span, healthChecks), span);
    return { kind, own, real: minus(counts, own) };
  });
  const isDaily = collector === "supabase.usage_daily";
  const places = read.flatMap(({ kind, real }): SeenPlace[] => {
    const seen = whenSeen(real, span);
    if (!seen || !isDaily) return seen ? [{ kind, ...seen }] : [];
    // A daily total does not say when on that day. The time that is true is when the app saw it. The log knows better.
    return [{ kind, firstSeenAt: iso(asOf), lastSeenAt: iso(asOf) }];
  });
  const total = Array.from({ length: span.steps }, (_, i) => read.reduce((sum, { real }) => sum + real[i]!, 0));
  // The total of today is meant to grow.
  const values = isDaily ? [series("usage.daily_requests", group.id, span, total)]
    : withoutUnfinished(read.flatMap(({ kind, own, real }) => [series("http.requests", targetOf(kind, group), span, real), ...(own.some(Boolean) ? [series("http.own_checks", targetOf(kind, group), span, own)] : [])]), span, asOf);
  return [seenMessage(collector, group, asOf, complete && isDaily, places), ...values];
}

/** One line of the gateway query: requests of one step, one place and one caller. */
export interface GatewayRow { step: number; place: NodeKind; caller: Caller; requests: number; serverErrors?: number; clientErrors?: number; rateLimited?: number; p95Ms?: number }
export interface GatewayAnswer { group: Asked; asOf: number; span: Span; rows: GatewayRow[]; healthChecks: HealthCheck[]; /** The whole look-back of one day has been read. */ complete: boolean }

const GATEWAY_PLACES = ROADS.places.filter((one) => one.decidedBy === "request").map((one) => one.kind);
const CALLERS = ROADS.callers.map((one) => one.caller);
type Counted = "requests" | "serverErrors" | "clientErrors" | "rateLimited";
type Counts = Record<Counted, number[]>;
/** The places whose limits a rule watches (vocabulary.json). */
const LIMITED_PLACES: NodeKind[] = ["supabase.data_api", "supabase.auth"];

const atMost = (values: number[], limits: number[]): number[] => values.map((value, i) => Math.min(value, limits[i]!));

/**
 * Takes the app's own checks out, with what they got. What is left never has more failures than requests.
 * A failure is taken only from the step the request was taken from. Any other failure is left to the users: better one too many than one hidden.
 */
function withoutOwn(counts: Counts, own: Own[], span: Span): Counts {
  const without = (values: number[], answer: HealthCheck["answer"]) => minus(values, perStepOf(own.filter((one) => one.answer === answer), span)).map((value) => Math.max(0, value));
  const requests = minus(counts.requests, perStepOf(own, span));
  const serverErrors = atMost(without(counts.serverErrors, "failed"), requests);
  const clientErrors = atMost(without(counts.clientErrors, "refused"), minus(requests, serverErrors));
  return { requests, serverErrors, clientErrors, rateLimited: atMost(counts.rateLimited, clientErrors) };
}

export function fromGatewayLog({ group, asOf, span, rows, healthChecks, complete }: GatewayAnswer): IngestItem[] {
  const steps = Array.from({ length: span.steps }, (_, i) => i);
  const perStep = (kind: NodeKind, caller: Caller, field: Counted) =>
    steps.map((step) => rows.filter((row) => row.step === step && row.place === kind && row.caller === caller).reduce((sum, row) => sum + (row[field] ?? 0), 0));
  const read = GATEWAY_PLACES.map((kind) => {
    const byCaller = CALLERS.map((caller) => ({
      caller, requests: perStep(kind, caller, "requests"), serverErrors: perStep(kind, caller, "serverErrors"), clientErrors: perStep(kind, caller, "clientErrors"), rateLimited: perStep(kind, caller, "rateLimited"),
    }));
    // The app's own check carries no label.
    const own = ownRequests("supabase.logs.edge", kind, byCaller.find((one) => one.caller === "unknown")!.requests, span, healthChecks);
    return { kind, own: perStepOf(own, span), byCaller: byCaller.map((one) => (one.caller === "unknown" ? { caller: one.caller, ...withoutOwn(one, own, span) } : one)) };
  });
  const sum = (lists: number[][]) => steps.map((i) => lists.reduce((total, list) => total + list[i]!, 0));
  // Weighted by what is left without the app's own checks. A minute with nothing but a check has no time.
  const latency = (kind: NodeKind, byCaller: { caller: Caller; requests: number[] }[]) => steps.map((step) => {
    const mine = rows.filter((row) => row.step === step && row.place === kind && row.p95Ms !== undefined)
      .flatMap((row) => byCaller.filter((one) => one.caller === row.caller).map((one) => ({ ms: row.p95Ms!, requests: one.requests[step]! })));
    const requests = mine.reduce((total, one) => total + one.requests, 0);
    return requests ? Math.round(mine.reduce((total, one) => total + one.ms * one.requests, 0) / requests) : null;
  });
  // A gauge carries the time it was measured, the end of its step.
  const measured = { ...span, from: span.from + span.stepSec };
  const values = read.flatMap(({ kind, own, byCaller }): MetricSeries[] => {
    const target = targetOf(kind, group);
    const heard = byCaller.filter((one) => one.requests.some(Boolean));
    const timed = (caller?: Caller) => latency(kind, byCaller.filter((one) => !caller || one.caller === caller));
    return [
      series("http.requests", target, span, sum(byCaller.map((one) => one.requests))), series("http.server_errors", target, span, sum(byCaller.map((one) => one.serverErrors))),
      series("http.client_errors", target, span, sum(byCaller.map((one) => one.clientErrors))),
      ...(LIMITED_PLACES.includes(kind) ? [series("http.rate_limited", target, span, sum(byCaller.map((one) => one.rateLimited)))] : []),
      ...(own.some(Boolean) ? [series("http.own_checks", target, span, own)] : []),
      ...heard.flatMap(({ caller, requests, serverErrors }) => [series("http.requests", target, span, requests, { caller }), ...(serverErrors.some(Boolean) ? [series("http.server_errors", target, span, serverErrors, { caller })] : [])]),
      ...(kind !== "supabase.realtime" && timed().some((one) => one !== null)
        ? [series("http.latency_ms", target, measured, timed(), { stat: "p95" }), ...heard.map(({ caller }) => series("http.latency_ms", target, measured, timed(caller), { stat: "p95", caller }))] : []),
    ];
  });
  const calls = read.flatMap(({ kind, byCaller }) => byCaller.flatMap(({ caller, requests }): SeenCall[] => {
    const seen = whenSeen(requests, span);
    return seen ? [{ caller, to: kind, ...seen }] : [];
  }));
  const places = read.flatMap(({ kind, byCaller }): SeenPlace[] => {
    const seen = whenSeen(sum(byCaller.map((one) => one.requests)), span);
    return seen ? [{ kind, ...seen }] : [];
  });
  return [seenMessage("supabase.logs.edge", group, asOf, complete, places, calls), ...withoutUnfinished(values, span, asOf)];
}

/** Statistics of one Edge Function. */
export interface FunctionStats { requests: number[]; serverErrors: number[]; clientErrors: number[]; averageMs: (number | null)[] }

/**
 * All functions together are one place. A function that is called more weighs more in the time.
 * null: this function could not be read. A sum without it would say "no failures" of something nobody saw, so there is no sum.
 */
export function fromFunctionStats(group: Asked, asOf: number, span: Span, answers: (FunctionStats | null)[]): IngestItem[] {
  const functions = answers.filter((one) => one !== null);
  const isWhole = functions.length === answers.length;
  const target = targetOf("supabase.edge_functions", group);
  const steps = Array.from({ length: span.steps }, (_, i) => i);
  const sum = (field: "requests" | "serverErrors" | "clientErrors") => steps.map((i) => functions.reduce((total, one) => total + one[field][i]!, 0));
  const averages = steps.map((i) => {
    const timed = functions.filter((one) => one.averageMs[i] !== null && one.requests[i]! > 0);
    const requests = timed.reduce((total, one) => total + one.requests[i]!, 0);
    return requests ? Math.round(timed.reduce((total, one) => total + one.averageMs[i]! * one.requests[i]!, 0) / requests) : null;
  });
  const seen = whenSeen(sum("requests"), span);
  const values = [
    series("http.requests", target, span, sum("requests")), series("http.server_errors", target, span, sum("serverErrors")), series("http.client_errors", target, span, sum("clientErrors")),
    ...(averages.some((one) => one !== null) ? [series("http.latency_ms", target, { ...span, from: span.from + span.stepSec }, averages, { stat: "avg" })] : []),
  ];
  return [
    seenMessage("supabase.function_stats", group, asOf, false, seen ? [{ kind: "supabase.edge_functions", ...seen }] : []),
    ...(isWhole ? withoutUnfinished(values, span, asOf) : values.map((one) => ({ ...one, values: one.values.map(() => null) }))),
  ];
}
