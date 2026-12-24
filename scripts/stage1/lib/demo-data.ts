// 데모 서비스 "데모 가게"의 가짜 자료를 만든다. 실제 수집기가 내보내는 것과 같은 형식(IngestItem)만 쓴다.
// 같은 씨앗이면 늘 같은 값이 나온다(DM-3).

import { ITEM_IDS, type IsoTime, type ItemId } from "../../../docs/stage1/contracts/common.ts";
import type { Caller, CoverageUpdate, EventKind, IngestItem, InventoryObject, MetricSeries, MonitorEvent, NodeKind, TopologyUpdate } from "../../../docs/stage1/contracts/ingest.ts";
import type { ItemRegistry } from "../../../docs/stage1/contracts/registry.ts";
import { listed, seenMessage } from "./from-provider.ts";
import { seconds, USUAL_STEP_SEC } from "./world.ts";

const HOUR = 3600;
const DAY = 86400;
/** The usual response time. One number, so that problems that open at different times compare with the same one. */
const USUAL_LATENCY_MS = 135;
const HISTORY_DAYS = 8;
/** 최근 15분과 재생이 시작된 뒤는 1분 칸, 최근 3시간은 5분 칸, 그 전은 30분 칸이다. */
const RECENT_SEC = 3 * HOUR;
const RECENT_STEP = 300;
const FINE_SEC = 900;
/** 평소에도 드물게 나는 5xx의 몫 */
const RARE = 0.0003;
/** 요청이 늘 때 로그인은 늘어난 몫의 이만큼만 따라 는다. */
const SIGN_INS_FOLLOW = 0.15;
const AUTH_MS = 95;
const STORAGE_MS = 180;

export const NODE = {
  client: "client", site: "site@r1", functions: "functions@r1", api: "data_api@r2", auth: "auth@r2", storage: "storage@r2",
  realtime: "realtime@r2", edgeFunctions: "edge_functions@r2", database: "database@r2",
} as const;
export const VERCEL = "vercel@r1";
export const SUPABASE = "supabase@r2";
export function iso(time: number): IsoTime {
  return new Date(time * 1000).toISOString().replace(".000Z", "Z");
}

/** 한 값이거나, 단계가 시작되고 몇 분 뒤에 얼마인지. 점 사이는 고르게 이어진다. */
export type Level = number | [minute: number, value: number][];

function levelAt(level: Level | undefined, usual: number, minute: number): number {
  if (level === undefined) return usual;
  if (typeof level === "number") return level;
  const next = level.findIndex(([at]) => at > minute);
  if (next < 0) return level.at(-1)![1];
  if (next === 0) return level[0]![1];
  const [[from, before], [to, after]] = [level[next - 1]!, level[next]!];
  return before + ((after - before) * (minute - from)) / (to - from);
}

/** 이 단계 동안 서비스가 어떤 상태인지. 적지 않은 것은 평소와 같다. */
export interface Mood {
  /** 평소의 몇 배로 요청이 오는가 */
  volume?: Level;
  functionErrorRatio?: number;
  /** 분당 504 응답 수 */
  timeoutsPerMin?: Level;
  /** 분당 DB가 막은 중복 저장 수 */
  duplicatesPerMin?: Level;
  /** 분당 몇 초 안에 반복된 저장 요청 수 */
  repeatsPerMin?: Level;
  apiLatencyMs?: Level;
  connectionRatio?: Level;
  cpuRatio?: Level;
  /** Leave out the rare failures that belong to nothing the scene is about. */
  noRareErrors?: boolean;
}

const SEEN_DAYS = 8;
const ASKED_VERCEL = { id: VERCEL, provider: "vercel", label: { key: "node.group.vercel" } } as const;
const ASKED_SUPABASE = { id: SUPABASE, provider: "supabase", label: { key: "node.group.supabase" }, region: "ap-northeast-2" } as const;

/** What each collector saw of the demo shop. It has functions, no Edge Functions, and never opened a realtime connection. */
export function topology(at: number, functions = true): TopologyUpdate[] {
  const seen = { firstSeenAt: iso(at - SEEN_DAYS * DAY), lastSeenAt: iso(at - 60) };
  const used: NodeKind[] = ["supabase.data_api", "supabase.auth", "supabase.storage"];
  const call = (caller: Caller, to: NodeKind) => ({ caller, to, ...seen });
  return [
    listed("vercel.projects", ASKED_VERCEL, at, []), listed("vercel.deployment_detail", ASKED_VERCEL, at, functions ? ["vercel.functions"] : []),
    listed("supabase.projects", ASKED_SUPABASE, at, []), listed("supabase.functions", ASKED_SUPABASE, at, []),
    seenMessage("supabase.usage_daily", ASKED_SUPABASE, at, true, used.map((kind) => ({ kind, ...seen }))),
    seenMessage("supabase.logs.edge", ASKED_SUPABASE, at, true, used.map((kind) => ({ kind, ...seen })), [
      call("server_page", "supabase.data_api"), call("browser", "supabase.data_api"), call("browser", "supabase.auth"), call("browser", "supabase.storage"),
    ]),
  ];
}

export class DemoData {
  #state: number;
  /** Values added later draw from here, so the numbers of the scenes stay what they were. */
  #added: number;
  readonly #scale: number;

  /** scale: 서비스의 크기. 1이면 분당 요청 약 25건 */
  constructor(seed: number, scale = 1) {
    this.#state = seed >>> 0;
    this.#added = (seed ^ 0x5bd1e995) >>> 0;
    this.#scale = scale;
  }

  /** mulberry32. 씨앗이 같으면 같은 순서로 나온다. */
  #random(): number {
    this.#state = (this.#state + 0x6d2b79f5) >>> 0;
    let t = this.#state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }

  #count(expected: number): number {
    const noisy = expected * (0.85 + this.#random() * 0.3);
    return Math.floor(noisy) + (this.#random() < noisy % 1 ? 1 : 0);
  }

  #near(value: number, spread = 0.1): number {
    return Math.round(value * (1 - spread + this.#random() * spread * 2) * 1000) / 1000;
  }

  #nearAdded(value: number, spread: number): number {
    const before = this.#state;
    this.#state = this.#added;
    const near = this.#near(value, spread);
    [this.#added, this.#state] = [this.#state, before];
    return near;
  }

  /** 하루의 오르내림. 한국 시각 오후 2시~10시가 가장 붐빈다. */
  #dayShape(time: number): number {
    const hour = (Math.floor(time / HOUR) + 9) % 24;
    return hour >= 14 && hour <= 22 ? 1 : hour >= 9 ? 0.75 : hour >= 7 ? 0.35 : 0.12;
  }

  /** [from, to) 구간의 지표를 stepSec 간격으로 만든다. */
  span(from: number, to: number, stepSec: number, mood: Mood = {}): MetricSeries[] {
    const times = Array.from({ length: Math.round((to - from) / stepSec) }, (_, i) => from + i * stepSec);
    const along = (level: Level | undefined, usual: number) => times.map((time) => levelAt(level, usual, (time - from) / 60));
    const volume = along(mood.volume, 1);
    const perMin = (rate: number) => times.map((time, i) => this.#count((rate * this.#scale * this.#dayShape(time) * volume[i]! * stepSec) / 60));
    /** 같은 수가 분마다 오지 않는다. 몰리는 분과 없는 분이 있다. */
    const uneven = (rates: number[]) => rates.map((rate) => (rate ? this.#count((rate * stepSec * this.#random() * 2) / 60) : 0));
    const fixed = (rates: number[]) => rates.map((rate) => this.#count((rate * stepSec) / 60));
    const ratio = (base: number[], share: number) => base.map((value) => Math.min(value, this.#count(value * share)));
    const add = (...lists: number[][]) => lists[0]!.map((_, i) => lists.reduce((sum, list) => sum + list[i]!, 0));
    const gauge = (value: number | number[], spread?: number) => times.map((_, i) => this.#near(typeof value === "number" ? value : value[i]!, spread));
    // count는 칸의 시작, gauge는 잰 시각을 적는다. 그래서 gauge의 첫 시각이 한 칸 늦다.
    const series = (metric: string, target: string, values: (number | null)[], kind: "count" | "gauge", dims?: Record<string, string>): MetricSeries =>
      ({ type: "metric", metric, target, ...(dims ? { dims } : {}), start: iso(kind === "count" ? from : from + stepSec), stepSec, values, quality: "measured" });

    const rare = mood.noRareErrors ? 0 : RARE;
    const functions = perMin(12);
    const [fromServer, browserToApi] = [perMin(10), perMin(8)];
    // 함수가 불리지 않은 칸에는 함수가 보내는 요청도 없고, 실패한 함수는 DB까지 가지 못한다.
    const serverToApi = fromServer.map((value, i) => (functions[i] ? Math.round(value * (1 - (mood.functionErrorRatio ?? 0))) : 0));
    // 로그인은 요청이 몰리면 따라 늘지만 그만큼은 아니다. 이미 로그인한 사람이 더 많이 누른다.
    const auth = times.map((time, i) => this.#count((3 * this.#scale * this.#dayShape(time) * (1 + (volume[i]! - 1) * SIGN_INS_FOLLOW) * stepSec) / 60));
    const storage = perMin(4);
    const timeouts = uneven(along(mood.timeoutsPerMin, 0));
    const functionErrors = add(ratio(functions, mood.functionErrorRatio ?? rare), timeouts).map((value, i) => Math.min(value, functions[i]!));
    const [serverErrors, browserErrors] = [ratio(serverToApi, rare), ratio(browserToApi, rare)];
    const zero = times.map(() => 0);
    const duplicates = fixed(along(mood.duplicatesPerMin, 0));
    const api = NODE.api;
    const toApi = add(serverToApi, browserToApi);
    // 요청이 없던 칸에는 잰 응답 시간도 없다.
    const latency = gauge(along(mood.apiLatencyMs, 140), 0.15).map((value, i) => (toApi[i] ? value : null));
    // The server's requests are short lists, the browser's carry pictures of the shop with them.
    const share = (factor: number, sent: number[]) => latency.map((value, i) => (value !== null && sent[i] ? Math.round(value * factor) : null));
    const time = (usual: number, sent: number[]) => sent.map((count) => { const near = Math.round(this.#nearAdded(usual, 0.15)); return count ? near : null; });
    const [authMs, storageMs] = [time(AUTH_MS, auth), time(STORAGE_MS, storage)];
    const [bySite, byBrowser] = [{ caller: "server_page" }, { caller: "browser" }];
    return [
      series("http.requests", NODE.functions, functions, "count"), series("http.server_errors", NODE.functions, functionErrors, "count"), series("http.timeouts", NODE.functions, timeouts, "count"),
      series("http.requests", api, serverToApi, "count", bySite), series("http.server_errors", api, serverErrors, "count", bySite),
      series("http.requests", api, browserToApi, "count", byBrowser), series("http.server_errors", api, browserErrors, "count", byBrowser),
      series("http.latency_ms", api, share(0.9, serverToApi), "gauge", { stat: "p95", ...bySite }), series("http.latency_ms", api, share(1.1, browserToApi), "gauge", { stat: "p95", ...byBrowser }),
      series("http.requests", api, toApi, "count"), series("http.server_errors", api, add(serverErrors, browserErrors), "count"),
      series("http.rate_limited", api, zero, "count"), series("http.latency_ms", api, latency, "gauge", { stat: "p95" }),
      series("http.requests", NODE.auth, auth, "count", byBrowser), series("http.latency_ms", NODE.auth, authMs, "gauge", { stat: "p95" }), series("http.requests", NODE.auth, auth, "count"), series("http.server_errors", NODE.auth, zero, "count"),
      series("http.rate_limited", NODE.auth, zero, "count"), series("auth.login_failures", NODE.auth, ratio(auth, 0.05), "count"), series("auth.token_refreshes", NODE.auth, ratio(auth, 0.5), "count"),
      series("http.requests", NODE.storage, storage, "count", byBrowser), series("http.latency_ms", NODE.storage, storageMs, "gauge", { stat: "p95" }), series("http.requests", NODE.storage, storage, "count"), series("http.server_errors", NODE.storage, zero, "count"),
      series("repeat.after_timeout", NODE.functions, fixed(along(mood.timeoutsPerMin, 0).map((rate) => rate * 0.7)), "count"), series("repeat.same_posts", api, fixed(along(mood.repeatsPerMin, 0)), "count"),
      series("db.errors", NODE.database, duplicates, "count"),
      ...(mood.duplicatesPerMin ? [series("db.errors", NODE.database, duplicates, "count", { sqlstate: "23505", constraint: "orders_request_key" })] : []),
      series("db.commits", NODE.database, perMin(30).map((value, i) => Math.max(value, toApi[i]! + auth[i]! + storage[i]!)), "count"), series("db.connection_ratio", NODE.database, gauge(along(mood.connectionRatio, 0.22), 0.05), "gauge"),
      series("host.cpu_ratio", NODE.database, gauge(volume.map((load, i) => levelAt(mood.cpuRatio, 0.025 + Math.min(1, this.#scale) * (0.075 + 0.02 * load), (times[i]! - from) / 60))), "gauge"), series("host.memory_free_ratio", NODE.database, gauge(0.46, 0.03), "gauge"),
      series("host.io_busy_ratio", NODE.database, gauge(0.05), "gauge"), series("db.size_bytes", NODE.database, times.map(() => 188743680), "gauge"),
      // DB가 막은 중복 저장(23505)을 Data API는 409로 답한다.
      ...[NODE.functions, NODE.api, NODE.auth, NODE.storage].map((target) => series("http.client_errors", target, target === api ? duplicates.map((value, i) => Math.min(value, toApi[i]!)) : zero, "count")),
      series("probe.ok", NODE.site, times.map(() => 1), "gauge"), series("probe.total_ms", NODE.site, gauge(130, 0.12), "gauge"),
    ];
  }

  /** 재생이 시작되기 전의 기록: 8일치 30분 값, 최근 3시간의 5분 값, 최근 15분의 1분 값 */
  history(startAt: number): MetricSeries[] {
    const recentFrom = startAt - RECENT_SEC;
    // 평소(A-10)를 계산하는 지표만 길게 둔다. 파일을 작게 유지한다.
    const needsUsual = (one: MetricSeries) => (one.metric === "http.latency_ms" && one.target === NODE.api) || (one.dims?.["caller"] === undefined && (
      (one.metric === "http.requests" && one.target !== NODE.storage) || ["probe.total_ms", "auth.token_refreshes", "db.commits"].includes(one.metric)));
    const long = this.span(recentFrom - HISTORY_DAYS * DAY, recentFrom, USUAL_STEP_SEC).filter(needsUsual)
      .map((one) => ({ ...one, values: one.values.map((value) => (value === null ? null : one.metric === "http.latency_ms" ? USUAL_LATENCY_MS : Math.round(value))) }));
    return [...long, ...this.span(recentFrom, startAt - FINE_SEC, RECENT_STEP), ...this.span(startAt - FINE_SEC, startAt, 60)];
  }
}

const BACKUP_AGE_HOURS = 9;
/** What is read on every full hour from the first screen on: the daily backup, which gets older. A demo starts on a full hour. */
export function backupReads(startAt: number, from: number, now: number): IngestItem[] {
  const hours = Array.from({ length: Math.floor((now - startAt) / HOUR) + 1 }, (_, hour) => hour).filter((hour) => startAt + hour * HOUR > from);
  return hours.flatMap((hour) => {
    const time = startAt + hour * HOUR;
    return [fact("backup.mode", SUPABASE, "daily", time), fact("backup.last_status", SUPABASE, "ok", time), gaugeNow("backup.age_hours", SUPABASE, BACKUP_AGE_HOURS + 1 + hour, time)];
  });
}

const FIVE = 5;
/**
 * 5분 칸으로 받은 요청 수를 from부터 1분 칸으로 나눈다. 다섯 칸의 합은 그대로라 규칙이 보는 구간의 합도 그대로다.
 * 첫 화면부터 한 시간의 1분 막대를 그리려고 쓴다.
 */
export function byMinute(series: MetricSeries[], names: string[], from: number): MetricSeries[] {
  return series.flatMap((one) => {
    const kept = Math.round((from - seconds(one.start)) / one.stepSec);
    if (!names.includes(one.metric) || one.stepSec !== RECENT_STEP || kept < 0 || kept >= one.values.length) return [one];
    const split = one.values.slice(kept).flatMap((value, i) => {
      if (value === null) return Array.from({ length: FIVE }, () => null);
      // 나머지를 첫 칸에 몰지 않고 칸마다 자리를 옮겨 가며 놓는다.
      return Array.from({ length: FIVE }, (_, minute) => Math.floor(value / FIVE) + ((minute * 2 + i) % FIVE < value % FIVE ? 1 : 0));
    });
    return [{ ...one, values: one.values.slice(0, kept) }, { ...one, start: iso(from), stepSec: 60, values: split }].filter((part) => part.values.length > 0);
  });
}

const MOST_CONNECTIONS = 60;
/** 연결 사용률과 짝이 되는 값. 카드에만 쓴다(DB-7). */
export function connections(series: MetricSeries[]): MetricSeries[] {
  return series.filter((one) => one.metric === "db.connection_ratio").flatMap((one) => [
    { ...one, metric: "db.connections", values: one.values.map((value) => (value === null ? null : Math.round(value * MOST_CONNECTIONS))) },
    { ...one, metric: "db.pool_waiting", values: one.values.map(() => 0) },
  ]);
}

const HEALTH_STEP = 300;
/** 첫 단계 뒤에도 이어서 읽는 값: Supabase 서비스 상태(5분마다)와 인증서의 남은 날(1시간마다, 첫 값은 시작 30분 전) */
export function keepsReading(startAt: number, from: number, now: number): MetricSeries[] {
  const checks = Math.max(1, Math.floor((now - from) / HEALTH_STEP));
  const healthy = [NODE.api, NODE.auth, NODE.storage, NODE.database].map((node): MetricSeries =>
    ({ type: "metric", metric: "service.healthy", target: node, start: iso(now - (checks - 1) * HEALTH_STEP), stepSec: HEALTH_STEP, quality: "measured", values: Array.from({ length: checks }, () => 1) }));
  const hourly = Array.from({ length: Math.ceil((now - startAt) / HOUR) + 1 }, (_, i) => startAt - HOUR / 2 + i * HOUR).filter((time) => time > from && time <= now);
  return [...healthy, ...hourly.map((time) => gaugeNow("tls.days_left", NODE.site, 67, time, HOUR))];
}

const DISK_BYTES = 8 * 1024 ** 3;
const DISK_BY_DAY = [0.184, 0.185, 0.186, 0.187, 0.188, 0.189];
const DB_BYTES = 188743680;
const DB_GROWTH_AN_HOUR = 87382; // 하루에 2MB쯤
/** DB가 커지는 속도(DB-6)를 말할 수 있게 하루 전까지의 크기를 둔다. 거의 쓰지 않는 서비스(isIdle)는 커지지 않는다. */
export function growth(at: number, isIdle = false): MetricSeries[] {
  const seen = at - HOUR;
  const [firstHour, hours] = [at - 26 * HOUR, 23];
  const disk = isIdle ? DISK_BY_DAY.map(() => 0.19) : DISK_BY_DAY;
  return [
    { type: "metric", metric: "db.size_bytes", target: NODE.database, start: iso(firstHour), stepSec: HOUR, quality: "measured", values: Array.from({ length: hours }, (_, i) => DB_BYTES - (isIdle ? 0 : (hours - i) * DB_GROWTH_AN_HOUR)) },
    { type: "metric", metric: "disk.used_ratio", target: NODE.database, start: iso(seen - DISK_BY_DAY.length * DAY), stepSec: DAY, quality: "measured", values: disk },
    { type: "metric", metric: "disk.used_bytes", target: NODE.database, start: iso(seen - DISK_BY_DAY.length * DAY), stepSec: DAY, quality: "measured", values: [...disk, 0.19].map((ratio) => Math.round(ratio * DISK_BYTES)) },
  ];
}

// ── 값 하나짜리 자료 ──────────────────────────────────────────

export function gaugeNow(metric: string, target: string, value: number, at: number, stepSec = DAY): MetricSeries {
  return { type: "metric", metric, target, start: iso(at), stepSec, values: [value], quality: "measured" };
}

export function daily(metric: string, target: string, values: number[], at: number): MetricSeries {
  const today = Math.floor(at / DAY) * DAY;
  return { type: "metric", metric, target, start: iso(today - values.length * DAY), stepSec: DAY, values, quality: "measured" };
}

export function fact(name: string, target: string, value: string | boolean | null, at: number): IngestItem {
  return { type: "fact", fact: name, target, value, at: iso(at) };
}

export function deployed(id: string, at: number): MonitorEvent {
  const kind: EventKind = "deployment.live";
  return {
    type: "event", id: `${kind}:${id}@${at}`, kind, sourceId: id, at: iso(at), endAt: iso(at), target: NODE.site, itemId: "OP-1",
    severity: "info", confidence: "confirmed", message: { key: `event.${kind}` },
  };
}

export function advisor(objects: InventoryObject[], at: number): IngestItem {
  return { type: "objects", set: "advisor.security", target: SUPABASE, asOf: iso(at), complete: true, objects };
}

/** 권한 점검(C-7)의 결과. 데모는 Edge Functions가 없어 SB-6이 "해당 없음"이다. */
export function coverage(registry: ItemRegistry, at: number, free: boolean): CoverageUpdate[] {
  const target: Record<string, string> = {
    "vercel.site": NODE.site, "vercel.functions": NODE.functions, "supabase.data_api": NODE.api, "supabase.auth": NODE.auth,
    "supabase.edge_functions": NODE.edgeFunctions, "supabase.database": NODE.database, "group.supabase": SUPABASE, "group.vercel": VERCEL,
  };
  const none: Partial<Record<ItemId, "no_edge_functions" | "plan_free" | "plan_not_free">> = { "SB-6": "no_edge_functions", ...(free ? { "OP-4": "plan_free" as const } : {}) };
  return ITEM_IDS.map((itemId): CoverageUpdate => {
    const reason = none[itemId] ?? null;
    const kind = registry.items.find((item) => item.id === itemId)!.coverageOn;
    return {
      type: "coverage", itemId, target: target[kind]!, capability: reason ? "not_applicable" : "on", reading: reason ? null : "ok", reason,
      lastSuccessAt: reason ? null : iso(at), lastAttemptAt: iso(at), staleAfter: null,
    };
  });
}

/** 읽지 못한 항목. 마지막으로 성공한 때는 그대로 둔다. */
export function unread(rows: CoverageUpdate[], itemIds: ItemId[], reason: "timeout" | "network_down", lastSuccess: number): CoverageUpdate[] {
  return rows.map((row) => (itemIds.includes(row.itemId) && row.capability === "on" ? { ...row, reading: "unavailable", reason, lastSuccessAt: iso(lastSuccess) } : row));
}

/** 시작할 때 한 번 오는 자료 */
export function baseline(registry: ItemRegistry, at: number, free: boolean): IngestItem[] {
  const seen = at - HOUR;
  return [
    ...topology(seen),
    ...coverage(registry, at, free),
    fact("supabase.project_status", SUPABASE, "ACTIVE_HEALTHY", seen), fact("vercel.plan", VERCEL, free ? "hobby" : "pro", seen), fact("vercel.has_functions", VERCEL, true, seen),
    fact("supabase.has_edge_functions", SUPABASE, false, seen), fact("db.read_only", NODE.database, false, seen), fact("dns.status", NODE.site, "ok", seen),
    fact("tls.problem", NODE.site, null, seen), fact("probe.failure", NODE.site, null, seen),
    gaugeNow("tls.days_left", NODE.site, 67, at - HOUR / 2, HOUR), gaugeNow("disk.used_ratio", NODE.database, 0.19, seen),
    ...(free ? [fact("supabase.plan", SUPABASE, "free", seen), fact("backup.mode", SUPABASE, "none", seen), fact("backup.last_status", SUPABASE, null, seen)] : [fact("supabase.plan", SUPABASE, "pro", seen), fact("backup.mode", SUPABASE, "daily", seen), fact("backup.last_status", SUPABASE, "ok", seen), gaugeNow("backup.age_hours", SUPABASE, BACKUP_AGE_HOURS, seen)]),
    ...[NODE.api, NODE.auth, NODE.storage, NODE.database].map((node) => ({ ...gaugeNow("service.healthy", node, 1, seen, 300), values: Array.from({ length: HOUR / 300 + 1 }, () => 1) })),
    { type: "objects", set: "advisor.health", target: SUPABASE, asOf: iso(seen), complete: true, objects: [] },
    { type: "objects", set: "exposed.files", target: NODE.site, asOf: iso(seen), complete: true, objects: [] },
  ];
}

export const minutes = (count: number): number => count * 60;
export const at = (time: IsoTime): number => seconds(time);
