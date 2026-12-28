// Asks the model (lib/world.ts) the questions the SQLite store has to answer, and prints batches, questions and answers as JSON.
// src-tauri/src/store/model.rs starts it, feeds the same batches to the store and compares. The answers are never committed.

import type { CoverageUpdate, IngestItem, MetricSeries } from "../../docs/stage1/contracts/ingest.ts";
import type { PlaceEntry } from "../../docs/stage1/contracts/registry.ts";
import type { Aggregation } from "../../docs/stage1/contracts/rules.ts";
import { loadDemos, loadDesign } from "./lib/load.ts";
import { mapOf, ROADS } from "./lib/map.ts";
import {
  addItems, EMPTY, expireCoverage, lastCheckedAt, lastSeenAt, readEvents, readFact, readKnown, readMetric, readObjects, readPart, readShareBefore, readUntil, readUsual, seconds,
  spanSeen, stepOf, whyNoMetric, type MetricQuery, type Value, type World,
} from "./lib/world.ts";

const RANDOM_CASES = 60;
const MAP_CASES = 600;
const MINUTE = 60;
const HOUR = 3600;
const DAY = 86400;
const { vocabulary, registry } = loadDesign();
const MAIN_ITEMS = registry.items.filter((item) => item.mainFor.length > 0).map((item) => item.id);

/** null stands for "known to be nothing" and has to stay apart from "unknown". */
const told = (value: Value) => (value === undefined ? { state: "unknown" } : { state: "known", value });
const kindOf = (metric: string) => vocabulary.metrics.find((one) => one.name === metric)!.kind;
const iso = (time: number): string => new Date(time * 1000).toISOString().replace(".000Z", "Z");

// ── Questions ────────────────────────────────────────────

const SPANS: [windowSec: number, offsetSec: number][] = [
  [120, 0], [300, 0], [600, 0], [600, 600], [1800, 0], [HOUR, 0], [HOUR, HOUR], [3 * HOUR, 0], [DAY, 0], [7 * DAY, 0],
];
const AGGREGATIONS: Aggregation[] = ["sum", "avg", "max", "min", "last", "minutes"];

/** Every series, and for a series with labels also the question without them. */
function queriesOf(world: World): MetricQuery[] {
  const all = world.series.flatMap(({ metric, target, dims }): MetricQuery[] => [{ metric, target }, ...(dims ? [{ metric, target, dims }] : [])]);
  return [...new Map(all.map((query) => [JSON.stringify(query), query])).values()];
}

/** "last" of several labelled gauges at once has no order. */
const isMany = (world: World, query: MetricQuery): boolean =>
  !query.dims && world.series.some((one) => one.metric === query.metric && one.target === query.target && one.dims);

function askMetric(world: World, query: MetricQuery, now: number, thin: number) {
  const splits = [undefined, { at: now - 420, side: "before" as const }, { at: now - 420, side: "after" as const }];
  const asked = SPANS.flatMap(([windowSec, offsetSec], i) => AGGREGATIONS.flatMap((agg, j) => splits.flatMap((split, k) => {
    if ((i * 7 + j * 3 + k) % thin !== 0) return [];
    if (agg === "last" && isMany(world, query)) return [];
    const minKnown = (i + k) % 4 === 0 ? 0.15 : undefined;
    const span = { agg, windowSec, offsetSec, now, minKnown, split };
    const answer = told(readMetric(world, vocabulary, query, span));
    return [{ kind: "metric", query, span: { ...span, minKnown: minKnown ?? null, split: split ?? null }, answer }];
  })));
  const [from, to] = [now - 2 * HOUR, now - 5 * MINUTE];
  const around = {
    kind: "around", query, now, from, to, why: whyNoMetric(world, vocabulary, query, now), known: readKnown(world, vocabulary, query, from, to),
    until: readUntil(world, vocabulary, query, now), seen: spanSeen(world, vocabulary, query, from, to), lastSeen: lastSeenAt(world, vocabulary, query, now),
    // The model reads parts only of counts.
    part: kindOf(query.metric) === "count" ? readPart(world, vocabulary, query, from, to) : null,
    step: stepOf(world, vocabulary, query, now),
  };
  const usual = (["max", "min"] as const).map((pick) => {
    const answer = readUsual(world, vocabulary, query, { windowSec: 1800, now, pick });
    return { kind: "usual", query, windowSec: 1800, now, pick, value: answer === "learning" ? null : answer.value };
  });
  return [...asked, around, ...usual];
}

const SHARES: [beforeSec: number, atLeast: number, withinSec: number][] = [[0, 20, HOUR], [600, 100, DAY], [HOUR, 500, 7 * DAY]];

function askShares(world: World, now: number) {
  const places = world.series.filter((one) => one.metric === "http.server_errors").flatMap(({ target, dims }) => [{ target }, ...(dims ? [{ target, dims }] : [])]);
  const single = [...new Map(places.map((place) => [JSON.stringify(place), place])).values()];
  return single.flatMap((place) => SHARES.map(([beforeSec, atLeast, withinSec]) => {
    const asked = { part: "http.server_errors", whole: "http.requests", ...place, beforeSec, atLeast, withinSec, now };
    return { kind: "share", ...asked, answer: told(readShareBefore(world, vocabulary, asked)) };
  }));
}

function askRest(world: World, now: number) {
  const facts = [...new Map(world.facts.map((one) => [`${one.fact}|${one.target}`, one])).values()];
  const events = [...new Map(world.events.map((one) => [`${one.kind}|${one.target}`, one])).values()];
  const lists: { set: string; target: string }[] = [...new Map(world.objects.map((one) => [`${one.set}|${one.target}`, one])).values()];
  return [
    ...lists.map(({ set, target }) => ({ kind: "objects", set, target, now, list: readObjects(world, set, target, now) ?? null })),
    ...facts.map(({ fact, target }) => ({ kind: "fact", fact, target, now, answer: told(readFact(world, fact, target, now)) })),
    ...events.flatMap(({ kind, target }) => [HOUR, 7 * DAY].map((withinSec) =>
      ({ kind: "events", event: kind, target, withinSec, now, answer: readEvents(world, kind, target, withinSec, now) }))),
    { kind: "map", now, map: mapOf(world.memory, now, world.events) },
    { kind: "coverage", now, rows: expireCoverage(world, now).coverage, lastChecked: lastCheckedAt(world, MAIN_ITEMS), mainItems: MAIN_ITEMS },
  ];
}

const ask = (world: World, now: number, thin: number) =>
  [...queriesOf(world).flatMap((query) => askMetric(world, query, now, thin)), ...askShares(world, now), ...askRest(world, now)];

// ── Demo scenes ──────────────────────────────────────────

function scenes() {
  return loadDemos().map((demo) => {
    let world = EMPTY;
    const steps = demo.steps.map((step) => {
      world = addItems(world, step.ingest);
      return { sentAt: step.asOf, items: step.ingest, questions: ask(world, seconds(step.asOf), 5) };
    });
    return { name: demo.id, steps };
  });
}

// ── Random batches ───────────────────────────────────────

const START = seconds("2026-11-02T00:00:00Z");
const API = "data_api@r2";
const SITE = "site@r1";
const STAGING = "staging.example.com";

type Random = () => number;
function randomFrom(seed: number): Random {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = Math.imul(state ^ (state >>> 15), state | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}
const pick = <T>(random: Random, from: readonly T[]): T => from[Math.floor(random() * from.length)]!;

const SERIES: { metric: string; target: string; dims?: Record<string, string> }[] = [
  { metric: "http.requests", target: API }, { metric: "http.requests", target: API, dims: { route: "/orders" } },
  { metric: "http.server_errors", target: API }, { metric: "http.server_errors", target: API, dims: { route: "/orders" } },
  { metric: "http.latency_ms", target: API, dims: { stat: "p95" } }, { metric: "host.cpu_ratio", target: "database@r2" },
  { metric: "probe.ok", target: SITE }, { metric: "probe.ok", target: SITE, dims: { domain: STAGING } },
];

const STEPS = [[60], [60, 300], [60, 300, 3600], [300, 1800], [60, 1800], [60, 300, 86400], [60, 1800, 3600], [60, 300, 1800, 3600, 86400]];
const LONGEST: Record<number, number> = { 60: 90, 300: 40, 1800: 24, 3600: 24, 86400: 7 };

function randomValue(random: Random, metric: string): number | null {
  if (random() < 0.12) return null;
  if (kindOf(metric) === "gauge") return Math.round(random() * 1000) / 1000;
  return random() < 0.7 ? Math.floor(random() * 40) : 0;
}

function randomSeries(random: Random, steps: number[], end: number): MetricSeries {
  const one = pick(random, SERIES);
  const stepSec = pick(random, steps);
  const length = 1 + Math.floor(random() * LONGEST[stepSec]!);
  // Some gauges are measured a few seconds past the minute.
  const shift = kindOf(one.metric) === "gauge" && random() < 0.2 ? Math.floor(random() * 50) : 0;
  const isOlder = random() < 0.7;
  const start = Math.floor((end - random() * 5 * HOUR) / stepSec) * stepSec - (isOlder ? (length - 1) * stepSec : 0) + shift;
  const values = Array.from({ length }, () => randomValue(random, one.metric));
  return { type: "metric", ...one, start: iso(start), stepSec, values, quality: random() < 0.5 ? "measured" : "estimated" };
}

/** Six to thirty-four days of half hours, some missing, so that both ways of working out the usual value come up. */
function randomHistory(random: Random, end: number): MetricSeries[] {
  const days = pick(random, [6, 7, 9, 28, 34]);
  return SERIES.slice(0, 2).map((one) => ({
    type: "metric", ...one, start: iso(Math.floor(end / DAY) * DAY - days * DAY), stepSec: 1800, quality: "measured",
    values: Array.from({ length: days * 48 }, () => (random() < 0.05 ? null : Math.floor(random() * 500))),
  }));
}

function randomCoverage(random: Random, at: number): CoverageUpdate {
  const isOn = random() < 0.8;
  const isRead = random() < 0.7;
  const state = isOn
    ? { capability: "on" as const, reading: isRead ? "ok" as const : "unavailable" as const, reason: isRead ? null : "timeout" as const }
    : { capability: "needs_setup" as const, reading: null, reason: "missing_permission" as const, missingPermissions: ["Organization settings"] };
  return {
    type: "coverage", itemId: pick(random, ["SB-4", "DB-5", "AP-4", "IN-1"] as const), target: pick(random, [API, SITE]), ...state,
    lastSuccessAt: random() < 0.8 ? iso(at) : null, lastAttemptAt: iso(at), staleAfter: random() < 0.7 ? iso(at + 600) : null,
  };
}

function randomFact(random: Random, at: number): IngestItem {
  const [fact, target] = pick(random, [["supabase.plan", "supabase@r2"], ["dns.status", SITE]] as const);
  return { type: "fact", fact, target, value: pick(random, ["free", "pro", null, true]), at: iso(at), ...(random() < 0.2 ? { domain: STAGING } : {}) };
}

function randomEvent(random: Random, at: number): IngestItem {
  const source = `s${Math.floor(random() * 5)}`;
  const kind = pick(random, ["deployment.live", "provider.incident"] as const);
  return {
    type: "event", id: kind === "deployment.live" ? `${kind}:${source}@${at}` : `${kind}:${source}`, kind, sourceId: source, at: iso(at),
    endAt: random() < 0.5 ? null : iso(at), target: SITE, itemId: null, severity: "info", confidence: "confirmed",
    message: { key: `event.${kind}`, params: { name: { type: "text", value: source } } },
  };
}

/** Whole and partial lists, some with the same time. */
function randomObjects(random: Random, now: number): IngestItem {
  const keys = ["a", "b", "c", "d"].filter(() => random() < 0.5);
  return {
    type: "objects", set: "advisor.security", target: pick(random, ["supabase@r2", "supabase@r3"]), complete: random() < 0.5,
    asOf: iso(now - Math.floor(random() * 12) * 5 * HOUR),
    objects: keys.map((key) => ({ key, groupKey: "g", level: pick(random, ["ERROR", "WARN"] as const), label: `${key}${Math.floor(random() * 9)}` })),
  };
}

const PROJECTS = [{ id: "vercel@r1", provider: "vercel" }, { id: "vercel@r3", provider: "vercel" }, { id: "supabase@r2", provider: "supabase" }, { id: "supabase@r4", provider: "supabase" }] as const;

/** The collectors whose complete answers say that something is not there. */
const decidersOf = (places: PlaceEntry[]): string[] => places.flatMap((one) => [...one.collectors, ...(one.absentWhile ? [one.absentWhile] : [])]);

/** What one collector saw of one project. The times lie on a coarse grid, so that many are the same. */
function randomTopology(random: Random, now: number): IngestItem {
  const project = pick(random, PROJECTS);
  const mine = ROADS.places.filter((one) => one.provider === project.provider);
  const asOf = now - Math.floor(random() * 10) * 7 * HOUR;
  const span = () => {
    const last = asOf - Math.floor(random() * 4) * 5 * HOUR;
    return { firstSeenAt: iso(last - Math.floor(random() * 3) * HOUR), lastSeenAt: iso(last) };
  };
  const callers = project.provider === "supabase" ? ROADS.callers.map((one) => one.caller).filter(() => random() < 0.25) : [];
  const called = ROADS.roads.filter((one) => one.when === "called").map((one) => one.to);
  const name = random() < 0.4 ? { label: { text: pick(random, ["shop", "가게", "shop-db"]) }, ...(random() < 0.5 ? { region: "eu-west-1" } : {}) } : {};
  return {
    type: "topology", collector: pick(random, [ROADS.callsFrom, ...decidersOf(mine)]), group: { ...project, ...name }, asOf: iso(asOf), complete: random() < 0.75,
    places: mine.filter(() => random() < 0.12).map(({ kind }) => ({ kind, ...span() })), calls: callers.map((caller) => ({ caller, to: pick(random, called), ...span() })),
  };
}

function randomItem(random: Random, steps: number[], now: number): IngestItem {
  const at = now - Math.floor(random() * 3 * HOUR);
  const dice = random();
  if (dice < 0.5) return randomSeries(random, steps, now);
  if (dice < 0.6) return randomObjects(random, now);
  if (dice < 0.7) return randomTopology(random, now);
  if (dice < 0.78) return randomFact(random, at);
  return dice < 0.87 ? randomCoverage(random, at) : randomEvent(random, at);
}

const listOf = <T>(length: number, make: () => T): T[] => Array.from({ length }, make);

/** Batches come late, some twice in a row, in any order. */
function randomCase(seed: number) {
  const random = randomFrom(seed * 7919 + 3);
  const steps = STEPS[seed % STEPS.length]!;
  const end = START + 40 * DAY + Math.floor(random() * DAY);
  const now = end - (end % MINUTE);
  const single = listOf(4 + Math.floor(random() * 20), () => listOf(1 + Math.floor(random() * 8), () => randomItem(random, steps, now)));
  if (steps.includes(1800)) single.splice(Math.floor(random() * single.length), 0, randomHistory(random, end));
  const batches = single.flatMap((items) => (random() < 0.2 ? [items, items] : [items]));
  const moments = [now, now + 7 * MINUTE + 13, now + 3 * HOUR];
  let world = EMPTY;
  const played = batches.map((items, i) => {
    world = addItems(world, items);
    const isLast = i === batches.length - 1;
    const isAsked = isLast || i % 9 === 8;
    return { sentAt: iso(now), items, questions: isAsked ? ask(world, moments[isLast ? 0 : i % 3]!, 7) : [] };
  });
  return { name: `random ${seed}`, steps: played };
}

// ── The map at the edges of its times ─────────────────────

/** Just before and just after every length of time that decides something on the map (lib/map.ts and roads.json). */
const EDGES = [0, 1, 2 * MINUTE, 2 * MINUTE + 1, 10 * MINUTE, 10 * MINUTE + 1, HOUR, HOUR + 1];

/** The map by a clock that was put back: some of what it knows is from later. */
const ahead = (world: World) => EDGES.map((by) => START + 40 * DAY - by).map((now) => ({ kind: "map", now, map: mapOf(world.memory, now, world.events) }));

/** Few projects and few times, so that reads, calls and deployments meet. Every message is followed by a look at the map. */
function mapCase(seed: number) {
  const random = randomFrom(seed * 104729 + 11);
  const now = START + 40 * DAY;
  const time = (before: number) => before - pick(random, EDGES);
  const mine = pick(random, [PROJECTS.slice(1, 3), PROJECTS.slice(0, 3), PROJECTS]);
  const [placeShare, callShare] = [pick(random, [0.05, 0.3]), pick(random, [0, 0.2])];
  const topology = (): IngestItem => {
    const project = pick(random, mine);
    const places = ROADS.places.filter((one) => one.provider === project.provider);
    const asOf = time(now - pick(random, [0, 0, DAY, 2 * DAY]));
    const span = () => {
      const last = time(asOf);
      return { firstSeenAt: iso(time(last)), lastSeenAt: iso(last) };
    };
    const callers = project.provider === "supabase" ? ROADS.callers.filter(() => random() < callShare) : [];
    const name = random() < 0.4 ? { label: { text: pick(random, ["shop", "shop-db"]) } } : {};
    return {
      type: "topology", collector: pick(random, decidersOf(places)), group: { ...project, ...name }, asOf: iso(asOf), complete: random() < 0.8,
      places: places.filter(() => random() < placeShare).map(({ kind }) => ({ kind, ...span() })),
      calls: callers.map(({ caller }) => ({ caller, to: pick(random, ["supabase.data_api", "supabase.auth"] as const), ...span() })),
    };
  };
  let world = EMPTY;
  const steps = listOf(12, () => {
    const items = [random() < 0.25 ? randomEvent(random, time(now)) : topology()];
    world = addItems(world, items);
    return { sentAt: iso(now), items, questions: [...[now, now + 1, now + HOUR].flatMap((at) => askRest(world, at)), ...ahead(world)] };
  });
  return { name: `map ${seed}`, steps };
}

process.stdout.write(JSON.stringify([...scenes(), ...Array.from({ length: RANDOM_CASES }, (_, i) => randomCase(i)), ...Array.from({ length: MAP_CASES }, (_, i) => mapCase(i))]));
