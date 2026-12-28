// Small invented services for the map fixtures (docs/stage1/fixtures/map). They go through the same helpers a real answer goes through.

import { ITEM_IDS, type ItemId, type StatusReason } from "../../../docs/stage1/contracts/common.ts";
import type { Caller, CoverageUpdate, IngestItem, MetricSeries, NodeKind } from "../../../docs/stage1/contracts/ingest.ts";
import type { ItemRegistry } from "../../../docs/stage1/contracts/registry.ts";
import type { SignsOfLife } from "../../../docs/stage1/contracts/life.ts";
import { deployed, fact, iso, NODE, SUPABASE, VERCEL } from "./demo-data.ts";
import { fromGatewayLog, fromUsage, listed, type Asked, type GatewayRow } from "./from-provider.ts";
import type { GivenStep } from "./replay.ts";
import { seconds } from "./world.ts";

/** Requests of the fixtures are given for five minutes. */
const STEP_SEC = 300;
const STEPS = 24;
const SPAN_SEC = STEPS * STEP_SEC;
const MINUTE = 60;
const DAY = 86400;
const DAYS = 7;
export const READ_AGO_SEC = 10;
const LONG_AGO_SEC = 30 * DAY;

const ASKED: { vercel: Asked; supabase: Asked } = {
  vercel: { id: VERCEL, provider: "vercel", label: { key: "node.group.vercel" } },
  supabase: { id: SUPABASE, provider: "supabase", label: { key: "node.group.supabase" }, region: "ap-northeast-2" },
};

/** yes and no: the list was read. unread: it could not be read. */
type Listed = "yes" | "no" | "unread";
export interface Call { caller: Caller; to: NodeKind; /** requests in 5 minutes */ requests: number; errors?: number; ms?: number; /** The minutes before now in which one came each, where they are few. `requests` is then their average. */ minutesAgo?: number[] }
export interface Service {
  /** How long the cells of the requests are. A minute, as in the app; longer after a look back in time. */
  stepSec?: 60 | 300;
  /** What people did today, for `expected.life` */
  life?: (now: number, readTo: number) => SignsOfLife;
  vercel?: { functions: Listed; requests?: number };
  supabase?: { edgeFunctions: Listed; edgeRequests?: number; edgeMinutesAgo?: number[]; calls: Call[]; /** false: the logs can't be read. Only the totals of usage are known. */ logs?: boolean };
}

const PROBED_SEC = 1800;
/** Gauge cells of one minute, starting to be measured at `from`. */
const byTheMinute = (metric: string, target: string, value: number, from: number, count: number): MetricSeries =>
  ({ type: "metric", metric, target, start: iso(from + 60), stepSec: 60, values: Array.from({ length: count }, () => value), quality: "measured" });

const flat = (value: number): number[] => Array.from({ length: STEPS }, () => value);

/** So many of the requests of five minutes come in this cell. Whole numbers, and in five minutes as many as given. */
const inCell = (requests: number, step: number, stepSec: number): number => Math.floor(((step + 1) * requests * stepSec) / STEP_SEC) - Math.floor((step * requests * stepSec) / STEP_SEC);
const sparse = (minutesAgo: number[], step: number, stepSec: number): number =>
  minutesAgo.filter((ago) => Math.floor((SPAN_SEC - ago * MINUTE) / stepSec) === step).length;
const cellsOf = (requests: number, stepSec: number): number[] => Array.from({ length: SPAN_SEC / stepSec }, (_, step) => inCell(requests, step, stepSec));
const counted = (metric: string, target: string, now: number, requests: number, stepSec: number): MetricSeries =>
  ({ type: "metric", metric, target, start: iso(now - SPAN_SEC), stepSec, values: cellsOf(requests, stepSec), quality: "measured" });

function series(metric: string, target: string, now: number, value: number, kind: "count" | "gauge", dims?: Record<string, string>): MetricSeries {
  const start = now - STEPS * STEP_SEC + (kind === "count" ? 0 : STEP_SEC);
  return { type: "metric", metric, target, ...(dims ? { dims } : {}), start: iso(start), stepSec: STEP_SEC, values: flat(value), quality: "measured" };
}

function fromVercel({ functions, requests = 0 }: NonNullable<Service["vercel"]>, now: number, stepSec: number): IngestItem[] {
  return [
    listed("vercel.projects", ASKED.vercel, now, []),
    ...(functions === "unread" ? [] : [listed("vercel.deployment_detail", ASKED.vercel, now, functions === "yes" ? ["vercel.functions"] : [])]),
    deployed("fixture-1", now - LONG_AGO_SEC), fact("dns.status", NODE.site, "ok", now), byTheMinute("probe.ok", NODE.site, 1, now - PROBED_SEC, PROBED_SEC / 60), byTheMinute("probe.total_ms", NODE.site, 130, now - PROBED_SEC, PROBED_SEC / 60),
    ...(functions === "yes" ? [counted("http.requests", NODE.functions, now, requests, stepSec), ...["http.server_errors", "http.client_errors", "http.timeouts"].map((metric) => counted(metric, NODE.functions, now, 0, stepSec))] : []),
  ];
}

/** Totals of a week, one number a day. The callers are not known. */
function weekOf(calls: Call[], now: number): Partial<Record<NodeKind, number[]>> {
  const perDay = (kind: NodeKind) => calls.filter((one) => one.to === kind).reduce((sum, one) => sum + one.requests, 0) * (DAY / STEP_SEC);
  return Object.fromEntries([...new Set(calls.map((one) => one.to))].map((kind) => [kind, Array.from({ length: DAYS + 1 }, (_, day) => Math.round(day < DAYS ? perDay(kind) : perDay(kind) * ((now % DAY) / DAY)))]));
}

const REQUEST_PLACES: NodeKind[] = ["supabase.data_api", "supabase.auth", "supabase.storage", "supabase.realtime"];

function fromSupabase({ edgeFunctions, edgeRequests = 0, edgeMinutesAgo, calls, logs = true }: NonNullable<Service["supabase"]>, now: number, stepSec: number): IngestItem[] {
  const group = ASKED.supabase;
  const span = { from: now - SPAN_SEC, stepSec, steps: SPAN_SEC / stepSec };
  const rowsOf = ({ to, caller, requests, minutesAgo, errors = 0, ms }: Call): GatewayRow[] => Array.from({ length: span.steps }, (_, step): GatewayRow => {
    const came = minutesAgo ? sparse(minutesAgo, step, stepSec) : inCell(requests, step, stepSec);
    return { step, place: to, caller, requests: came, serverErrors: inCell(errors, step, stepSec), ...(ms && came ? { p95Ms: ms } : {}) };
  });
  const rows = calls.flatMap(rowsOf);
  const toFunctions = edgeFunctions === "yes" && (edgeRequests > 0 || edgeMinutesAgo)
    ? rowsOf({ to: "supabase.edge_functions", caller: "browser", requests: edgeRequests, ms: 210, ...(edgeMinutesAgo ? { minutesAgo: edgeMinutesAgo } : {}) }) : [];
  const minutes = { from: now - 3600, stepSec: 60, steps: 60 };
  const perMinute = Object.fromEntries(REQUEST_PLACES.filter((kind) => calls.some((one) => one.to === kind))
    .map((kind) => [kind, Array.from({ length: 60 }, () => Math.round(calls.filter((one) => one.to === kind).reduce((sum, one) => sum + one.requests, 0) / 5))]));
  const day = Math.floor(now / DAY) * DAY;
  return [
    listed("supabase.projects", group, now, []),
    ...(edgeFunctions === "unread" ? [] : [listed("supabase.functions", group, now, edgeFunctions === "yes" ? ["supabase.edge_functions"] : [])]),
    ...fromUsage("supabase.usage_daily", { group, asOf: now, span: { from: day - DAYS * DAY, stepSec: DAY, steps: DAYS + 1 }, rows: weekOf(calls, now), healthChecks: [], complete: true }),
    ...(logs ? fromGatewayLog({ group, asOf: now, span, rows: [...rows, ...toFunctions], complete: true })
      : fromUsage("supabase.usage_recent", { group, asOf: now, span: minutes, rows: perMinute, healthChecks: [], complete: true })),
    fact("supabase.project_status", SUPABASE, "ACTIVE_HEALTHY", now),
    ...[NODE.api, NODE.auth, NODE.storage, NODE.database, NODE.realtime].map((target) => series("service.healthy", target, now, 1, "gauge")),
    series("disk.used_ratio", NODE.database, now, 0.19, "gauge"), series("db.connection_ratio", NODE.database, now, 0.2, "gauge"), series("host.cpu_ratio", NODE.database, now, 0.1, "gauge"),
    series("host.memory_free_ratio", NODE.database, now, 0.5, "gauge"), series("host.io_busy_ratio", NODE.database, now, 0.05, "gauge"), series("db.errors", NODE.database, now, 0, "count"),
  ];
}

const PLACE_OF: Record<string, string> = {
  "vercel.site": NODE.site, "vercel.functions": NODE.functions, "supabase.data_api": NODE.api, "supabase.auth": NODE.auth,
  "supabase.edge_functions": NODE.edgeFunctions, "supabase.database": NODE.database, "group.supabase": SUPABASE, "group.vercel": VERCEL,
};

type Reading = Pick<CoverageUpdate, "capability" | "reading" | "reason">;
const fine: Reading = { capability: "on", reading: "ok", reason: null };
const unused = (reason: StatusReason): Reading => ({ capability: "not_applicable", reading: null, reason });

function readingOf(service: Service, itemId: ItemId): Reading {
  const functions = service.vercel?.functions;
  const edge = service.supabase?.edgeFunctions;
  if (itemId === "AP-4") return functions === "no" ? unused("no_functions") : functions === "unread" ? { capability: "on", reading: "unavailable", reason: "provider_error" } : fine;
  if (itemId === "SB-6") return edge === "no" ? unused("no_edge_functions") : edge === "unread" || service.supabase?.logs === false ? { capability: "needs_setup", reading: null, reason: "missing_permission" } : fine;
  // Everything the gateway log tells: the Data API, login and errors in the database.
  if (service.supabase?.logs === false && ["SB-4", "SB-5", "DB-5"].includes(itemId)) return { capability: "needs_setup", reading: null, reason: "missing_permission" };
  return fine;
}

/** What can be read. A provider that isn't connected has no rows. */
function coverageOf(registry: ItemRegistry, service: Service, now: number): CoverageUpdate[] {
  const isConnected = (kind: string) => (kind.includes("vercel") ? service.vercel !== undefined : service.supabase !== undefined);
  const read = iso(now - READ_AGO_SEC);
  return ITEM_IDS.flatMap((itemId): CoverageUpdate[] => {
    const kind = registry.items.find((item) => item.id === itemId)!.coverageOn;
    if (!isConnected(kind)) return [];
    const reading = readingOf(service, itemId);
    return [{ type: "coverage", itemId, target: PLACE_OF[kind]!, ...reading, lastSuccessAt: reading.reading === "ok" ? read : null, lastAttemptAt: read, staleAfter: null }];
  });
}

export function stepOf(registry: ItemRegistry, service: Service, now: number): GivenStep {
  return {
    atMs: 0, asOf: iso(now), caption: { key: "demo.fixture.title" },
    ingest: [...(service.vercel ? fromVercel(service.vercel, now, service.stepSec ?? MINUTE) : []), ...(service.supabase ? fromSupabase(service.supabase, now, service.stepSec ?? MINUTE) : []), ...coverageOf(registry, service, now)],
  };
}

const AFTER_MS = 5000;
const FIRST_AFTER_SEC = 300;
/** The same service 5 minutes later, when one call came for the first time. */
export function firstCall(registry: ItemRegistry, before: Service, now: number, call: Call): GivenStep[] {
  const later = now + FIRST_AFTER_SEC;
  const span = { from: now, stepSec: 60, steps: FIRST_AFTER_SEC / 60 };
  const rows = [
    ...before.supabase!.calls.flatMap((one) => Array.from({ length: span.steps }, (_, step): GatewayRow => ({ step, place: one.to, caller: one.caller, requests: Math.round(one.requests / span.steps), ...(one.ms ? { p95Ms: one.ms } : {}) }))),
    { step: 2, place: call.to, caller: call.caller, requests: call.requests },
  ];
  const { functions, requests = 0 } = before.vercel ?? { functions: "no" };
  const minute = (metric: string, target: string, value: number, start: number): MetricSeries => ({ type: "metric", metric, target, start: iso(start), stepSec: 60, values: Array.from({ length: span.steps }, () => value), quality: "measured" });
  const site = before.vercel ? [byTheMinute("probe.ok", NODE.site, 1, now, span.steps), byTheMinute("probe.total_ms", NODE.site, 130, now, span.steps)] : [];
  const lines = functions === "yes" ? [minute("http.requests", NODE.functions, Math.round(requests / span.steps), now), minute("http.server_errors", NODE.functions, 0, now), minute("http.client_errors", NODE.functions, 0, now), minute("http.timeouts", NODE.functions, 0, now)] : [];
  return [
    stepOf(registry, before, now),
    { atMs: AFTER_MS, asOf: iso(later), caption: { key: "demo.fixture.title" }, ingest: [...fromGatewayLog({ group: ASKED.supabase, asOf: later, span, rows, complete: true }), ...site, ...lines, ...coverageOf(registry, before, later)] },
  ];
}

export const START = seconds("2026-12-15T06:00:00Z");
