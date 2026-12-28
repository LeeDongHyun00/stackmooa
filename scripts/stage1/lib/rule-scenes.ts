// 규칙마다 그 규칙이 열려야 하는 장면 하나. 규칙을 지우거나 읽는 값의 이름이 바뀌면 그 장면이 떨어진다(7-2).
// 0분에 그 일이 시작되고 60분 안에 열려야 한다. 평소 7일이 필요한 규칙은 past를 준다.

import type { IngestItem, InventoryObject, MonitorEvent } from "../../../docs/stage1/contracts/ingest.ts";
import { seenMessage } from "./from-provider.ts";
import { coverage, daily, fact, gaugeNow, NODE, SUPABASE, topology, VERCEL } from "./demo-data.ts";
import { count, deploy, design, http, stamp, timeOf, traffic, worldOf, type Setup, type Traffic } from "./scenes.ts";
import type { World } from "./world.ts";

const [FROM, TO] = [-240, 61];
const LENGTH = TO - FROM;
const SCENE_AT = 0;

/** 0분부터 달라지는 값. 그전에는 before다. */
function turns(metric: string, target: string, value: number, before = 0, dims?: Record<string, string>): IngestItem {
  return count(metric, target, FROM, Array.from({ length: LENGTH }, (_, i) => (FROM + i >= SCENE_AT ? value : before)), dims);
}
const becomes = (name: string, target: string, value: string | boolean | null): IngestItem => fact(name, target, value, timeOf(SCENE_AT));
const databaseErrors = (sqlstate: string, perMinute: number): IngestItem[] =>
  [turns("db.errors", NODE.database, perMinute), turns("db.errors", NODE.database, perMinute, 0, { sqlstate })];

function listed(set: string, target: string, level: InventoryObject["level"], groupKey: string): IngestItem {
  return { type: "objects", set, target, asOf: stamp(SCENE_AT), complete: true, objects: [{ key: `${groupKey}:orders`, groupKey, label: "orders", level }] };
}

function happened(kind: MonitorEvent["kind"], target: string, itemId: MonitorEvent["itemId"], endAt: string | null): IngestItem {
  return { type: "event", id: `${kind}:1`, kind, sourceId: "1", at: stamp(SCENE_AT), endAt, target, itemId, severity: "info", confidence: "confirmed", message: { key: `event.${kind}` } };
}

/** 이 항목들을 0분부터 읽지 못한다. */
function unread(itemIds: string[], reason: "provider_error" | "missing_permission" | "token_invalid"): IngestItem[] {
  return coverage(design.registry, timeOf(SCENE_AT), false).filter((row) => itemIds.includes(row.itemId)).map((row) => ({ ...row, reading: "unavailable" as const, reason, lastSuccessAt: stamp(FROM) }));
}

const failing = (perHour: number, ratio: number): Traffic => traffic(perHour, { ratio, from: SCENE_AT });
const steady = (perMinute: number): Traffic => (minute) => ({ requests: minute < SCENE_AT ? 20 : perMinute, errors: 0 });
/** 지난 9일 동안 30분마다 600건 */
const past: IngestItem = { type: "metric", metric: "http.requests", target: NODE.api, start: stamp(FROM - 9 * 1440), stepSec: 1800, values: Array.from({ length: 9 * 48 }, () => 600), quality: "measured" };

type Scene = Pick<Setup, "functions" | "api" | "isUp" | "more">;
const DOWN = (minute: number): boolean => minute < SCENE_AT;

export const RULE_SCENES: Record<string, Scene> = {
  "pc-5.duplicate-requests": { more: [...databaseErrors("23505", 2), turns("repeat.same_posts", NODE.api, 1), turns("repeat.after_timeout", NODE.functions, 0)] },
  "pc-7.deploy-regression": { functions: failing(720, 0.4), more: [deploy(SCENE_AT)] },
  "pc-10.open-data": { more: [listed("advisor.security", SUPABASE, "ERROR", "rls_disabled_in_public")] },
  "pc-14.no-backup": { more: [becomes("supabase.plan", SUPABASE, "free")] },
  "pc-14.backup-late": { more: [gaugeNow("backup.age_hours", SUPABASE, 30, timeOf(SCENE_AT))] },
  "pc-14.backup-failed": { more: [becomes("backup.last_status", SUPABASE, "failed")] },
  "pc-15.pause-risk": { more: [becomes("supabase.plan", SUPABASE, "free"), daily("usage.daily_requests", SUPABASE, [3, 0, 4, 2, 0, 1, 3], timeOf(SCENE_AT)), turns("db.commits", NODE.database, 0)] },
  "db-5.connections-refused": { more: databaseErrors("53300", 2) },
  "db-5.query-timeouts": { more: databaseErrors("57014", 2) },
  "db-5.deadlocks": { more: databaseErrors("40P01", 1) },
  "db-6.read-only": { more: [becomes("db.read_only", NODE.database, true)] },
  "db-6.disk-filling": { more: [gaugeNow("disk.used_ratio", NODE.database, 0.85, timeOf(SCENE_AT))] },
  "db-6.free-quota": { more: [becomes("supabase.plan", SUPABASE, "free"), turns("db.size_bytes", NODE.database, 450_000_000, 100_000_000)] },
  "db-7.cpu": { more: [turns("host.cpu_ratio", NODE.database, 0.95, 0.1)] },
  "db-7.memory": { more: [turns("host.memory_free_ratio", NODE.database, 0.05, 0.5)] },
  "db-7.io": { more: [turns("host.io_busy_ratio", NODE.database, 0.95, 0.1)] },
  "db-7.connections": { more: [turns("db.connection_ratio", NODE.database, 0.85, 0.2)] },
  "in-1.site-down": { isUp: DOWN },
  "in-1.health-failing": { more: [becomes("probe.has_health_url", NODE.site, true), turns("probe.health_ok", NODE.site, 0, 1)] },
  "in-1.site-flapping": { isUp: (minute) => DOWN(minute) || minute % 2 === 0 },
  "in-1.health-flapping": { more: [becomes("probe.has_health_url", NODE.site, true), count("probe.health_ok", NODE.site, FROM + 1, Array.from({ length: TO - FROM }, (_, i) => Number(DOWN(FROM + i) || (FROM + i) % 2 === 0)))] },
  "in-1.wrong-content": { isUp: DOWN, more: [becomes("probe.failure", NODE.site, "keyword")] },
  "in-1.slow": { more: [turns("probe.total_ms", NODE.site, 6000, 130)] },
  "in-2.cert-expiring": { more: [turns("tls.days_left", NODE.site, 10, 60)] },
  "in-2.cert-problem": { more: [becomes("tls.problem", NODE.site, "expired")] },
  "in-3.dns-problem": { more: [becomes("dns.status", NODE.site, "failed")] },
  "se-5.exposed-file": { more: [listed("exposed.files", NODE.site, "ERROR", "env")] },
  "sb-1.project-stopped": { more: [becomes("supabase.project_status", SUPABASE, "INACTIVE")] },
  "sb-1.project-unhealthy": { more: [becomes("supabase.project_status", SUPABASE, "ACTIVE_UNHEALTHY")] },
  "sb-1.service-down": { more: [turns("service.healthy", NODE.auth, 0, 1)] },
  "sb-3.review": { more: [listed("advisor.security", SUPABASE, "WARN", "function_search_path_mutable")] },
  "sb-3.health": { more: [listed("advisor.health", SUPABASE, "WARN", "high_error_rate")] },
  "sb-5.login-failures": { more: [turns("auth.login_failures", NODE.auth, 5)] },
  "sb-5.rate-limited": { more: [turns("http.rate_limited", NODE.auth, 3)] },
  "sb-5.refresh-storm": { more: [turns("auth.token_refreshes", NODE.auth, 200, 2)] },
  "sb-6.boot-errors": { more: [turns("fn.boot_errors", NODE.edgeFunctions, 1)] },
  "sb-7.provider-incident": { more: [happened("provider.incident", SUPABASE, "SB-7", null)] },
  "a-6.reconnect": { more: unread(["OP-1", "AP-4"], "token_invalid") },
  "a-6.no-data": { more: unread(["SB-1", "SB-4"], "provider_error") },
  "a-6.permission-lost": { more: unread(["OP-1", "AP-4"], "missing_permission") },
  "a-6.token-expiring": { more: [gaugeNow("token.days_left", VERCEL, 3, timeOf(SCENE_AT))] },
  "a-10.errors-up": { functions: failing(3600, 0.03) },
  "a-10.failing-now": { functions: failing(60, 0.5) },
  "sb-4.slow": { api: steady(20), more: [turns("http.latency_ms", NODE.api, 4000, 140, { stat: "p95" })] },
  "sb-4.traffic-up": { api: steady(120) },
  "sb-4.traffic-down": { api: steady(1), more: [past] },
  "ap-4.timeouts": { more: [turns("http.timeouts", NODE.functions, 1)] },
  "op-1.deploy-failed": { more: [happened("deployment.failed", NODE.site, "OP-1", stamp(SCENE_AT))] },
  "a-11.vercel-incident": { more: [happened("provider.incident", VERCEL, "SB-7", null)] },
};

/** The places the demo shop does not have, seen here all the same. */
function unusedPlaces(): IngestItem[] {
  const seen = { firstSeenAt: stamp(FROM), lastSeenAt: stamp(FROM) };
  return [seenMessage("supabase.logs.edge", { id: SUPABASE, provider: "supabase" }, timeOf(FROM), true, [{ kind: "supabase.realtime", ...seen }, { kind: "supabase.edge_functions", ...seen }])];
}

/** 안 쓰는 곳까지 모두 있는 서비스. Edge Functions와 실시간 규칙도 돌게 한다. */
function everything(): IngestItem[] {
  const rows = coverage(design.registry, timeOf(FROM), false).map((row) => ({ ...row, capability: "on" as const, reading: "ok" as const, reason: null, lastSuccessAt: stamp(FROM) }));
  return [...topology(timeOf(FROM)), ...unusedPlaces(), ...rows, fact("supabase.has_edge_functions", SUPABASE, true, timeOf(FROM)),
    ...http(NODE.edgeFunctions, FROM, TO, steady(20)), ...http(NODE.auth, FROM, TO, steady(20))];
}

export function sceneWorld(scene: Scene = {}): World {
  return worldOf({ from: FROM, to: TO, functions: steady(20), api: steady(20), ...scene, more: [...everything(), ...(scene.more ?? [])] });
}
/** 그 일이 시작된 뒤 몇 분 안에 열려야 하는가. 적지 않은 규칙은 5분이다. 자료가 늦게 오는 만큼은 뺀 값이고 모두 가정이다. 5xx 규칙의 목표는 lib/timing.ts에 따로 있다. */
export const OPENS_WITHIN: Record<string, number> = {
  "a-6.no-data": 35, "a-10.errors-up": 45, "a-10.failing-now": 15, "db-7.cpu": 10, "db-7.memory": 10, "db-7.io": 15, "db-7.connections": 10,
  "in-1.slow": 20, "in-1.site-flapping": 8, "in-1.health-flapping": 8, "in-3.dns-problem": 10, "sb-4.slow": 15, "sb-4.traffic-up": 30, "sb-4.traffic-down": 30, "sb-1.service-down": 15,
  "sb-5.login-failures": 10, "sb-5.refresh-storm": 10, "sb-6.boot-errors": 10, "ap-4.timeouts": 10,
};
export const DEFAULT_WITHIN = 5;
export const SCENE_SPAN = { from: SCENE_AT, to: TO - 1 };
