// Asks the model (lib/world.ts) the questions the SQLite store has to answer, and prints batches, questions and answers as JSON.
// src-tauri/src/store/model.rs starts it, feeds the same batches to the store and compares. The answers are never committed.

import type { CoverageUpdate, IngestItem, MetricSeries } from "../../docs/stage1/contracts/ingest.ts";
import type { Aggregation } from "../../docs/stage1/contracts/rules.ts";
import { loadDemos, loadDesign } from "./lib/load.ts";
import {
  addItems, EMPTY, expireCoverage, lastCheckedAt, lastSeenAt, readEvents, readFact, readKnown, readMetric, readObjects, readPart, readShareBefore, readUntil, readUsual, seconds,
  spanSeen, stepOf, whyNoMetric, type MetricQuery, type Value, type World,
} from "./lib/world.ts";

const RANDOM_CASES = 60;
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

/** The model weighs a 5-minute average like a 1-minute one. The store weighs by time, so averages over mixed cells are left out here. */
const isMixed = (world: World, query: MetricQuery): boolean =>
  new Set(world.series.filter((one) => one.metric === query.metric && one.target === query.target).map((one) => one.stepSec)).size > 1;
/** "last" of several labelled gauges at once has no order. */
const isMany = (world: World, query: MetricQuery): boolean =>
  !query.dims && world.series.some((one) => one.metric === query.metric && one.target === query.target && one.dims);

/**
 * The model forgives one missing cell at a split, even if it is the only one, and then says 0. It said the same for a span shorter than
 * a cell. The store says "unknown". With one added to every value a 0 can only mean that there was no cell.
 */
function isUnread(world: World, query: MetricQuery, span: Parameters<typeof readMetric>[3]): boolean {
  if (span.agg === "last") return false;
  const whole = kindOf(query.metric) === "count" ? { metric: query.metric, target: query.target } : query;
  return readMetric(lifted(world), vocabulary, whole, { ...span, agg: "max" }) === 0;
}

const LIFTED = new WeakMap<World, World>();
function lifted(world: World): World {
  const known = LIFTED.get(world);
  if (known) return known;
  const made = { ...world, series: world.series.map((one) => ({ ...one, values: one.values.map((value) => (value === null ? null : value + 1)) })) };
  LIFTED.set(world, made);
  return made;
}

function askMetric(world: World, query: MetricQuery, now: number, thin: number) {
  const splits = [undefined, { at: now - 420, side: "before" as const }, { at: now - 420, side: "after" as const }];
  const asked = SPANS.flatMap(([windowSec, offsetSec], i) => AGGREGATIONS.flatMap((agg, j) => splits.flatMap((split, k) => {
    if ((i * 7 + j * 3 + k) % thin !== 0) return [];
    if ((agg === "avg" && isMixed(world, query)) || (agg === "last" && isMany(world, query))) return [];
    const minKnown = (i + k) % 4 === 0 ? 0.15 : undefined;
    const span = { agg, windowSec, offsetSec, now, minKnown, split };
    const answer = told(isUnread(world, query, span) ? undefined : readMetric(world, vocabulary, query, span));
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

const MIN_KNOWN = 0.8;

/**
 * The model answers 0 for failures nobody has read. The store says "unknown" unless they were read for 80 % of the time in which the
 * requests were read. Here the length of every cell takes the place of its failures, so the same function adds up time.
 * A long cell can begin before that time, and the model doesn't say by how much. Where this decides, the answer is null.
 */
function areFailuresRead(world: World, asked: Parameters<typeof readShareBefore>[2]): boolean | null {
  const wholes = (metric: string) => world.series.filter((one) => one.metric === metric && one.target === asked.target && !one.dims);
  const others = world.series.filter((one) => one.metric !== asked.part || one.target !== asked.target);
  const timeOf = (metric: string): number => {
    const lengths = wholes(metric).map((one): MetricSeries => ({
      ...one, metric: asked.part, ...(asked.dims ? { dims: asked.dims } : {}), values: one.values.map((value) => (value === null ? null : one.stepSec)),
    }));
    return Number(readShareBefore({ ...world, series: [...others, ...lengths] }, vocabulary, asked)) * asked.atLeast;
  };
  const [read, needed] = [timeOf(asked.part), timeOf(asked.whole)];
  if (read === 0) return false;
  const steps = world.series.filter((one) => [asked.part, asked.whole].includes(one.metric) && one.target === asked.target).map((one) => one.stepSec);
  // Cells of one length never lie across the beginning. The time is only known up to a factor of at most one, so this is on the safe side.
  const across = new Set(steps).size > 1 ? Math.max(...steps) : 0;
  if (read - across >= needed * MIN_KNOWN) return true;
  return read < (needed - across) * MIN_KNOWN ? false : null;
}

function askShares(world: World, now: number) {
  const places = world.series.filter((one) => one.metric === "http.server_errors").flatMap(({ target, dims }) => [{ target }, ...(dims ? [{ target, dims }] : [])]);
  const single = [...new Map(places.map((place) => [JSON.stringify(place), place])).values()];
  return single.flatMap((place) => SHARES.flatMap(([beforeSec, atLeast, withinSec]) => {
    const asked = { part: "http.server_errors", whole: "http.requests", ...place, beforeSec, atLeast, withinSec, now };
    const share = readShareBefore(world, vocabulary, asked);
    const isRead = share === undefined || areFailuresRead(world, asked);
    return isRead === null ? [] : [{ kind: "share", ...asked, answer: told(isRead ? share : undefined) }];
  }));
}

/** For the model a list that was read to its end once is complete for ever. For the store that runs out after two days, like the list itself. */
function listNow(world: World, set: string, target: string, now: number) {
  const list = readObjects(world, set, target, now);
  if (!list) return null;
  const isRecent = (at: number): boolean => at <= now && now - at <= 2 * DAY;
  const isComplete = world.objects.some((one) => one.complete && one.set === set && one.target === target && isRecent(seconds(one.asOf)));
  return { ...list, complete: isComplete };
}

function askRest(world: World, now: number) {
  const facts = [...new Map(world.facts.map((one) => [`${one.fact}|${one.target}`, one])).values()];
  // Events about places come from the map, which the store doesn't keep yet.
  const events = [...new Map(world.events.filter((one) => !one.kind.startsWith("place.")).map((one) => [`${one.kind}|${one.target}`, one])).values()];
  const lists: { set: string; target: string }[] = [...new Map(world.objects.map((one) => [`${one.set}|${one.target}`, one])).values()];
  return [
    ...lists.map(({ set, target }) => ({ kind: "objects", set, target, now, list: listNow(world, set, target, now) })),
    ...facts.map(({ fact, target }) => ({ kind: "fact", fact, target, now, answer: told(readFact(world, fact, target, now)) })),
    ...events.flatMap(({ kind, target }) => [HOUR, 7 * DAY].map((withinSec) =>
      ({ kind: "events", event: kind, target, withinSec, now, answer: readEvents(world, kind, target, withinSec, now) }))),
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

/** Half-hour cells and hour cells of one series are never mixed: there the store follows the work order and not the model. */
const STEPS = [[60], [60, 300], [60, 300, 3600], [300, 1800], [60, 1800], [60, 300, 86400]];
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

function randomItem(random: Random, steps: number[], now: number): IngestItem {
  const at = now - Math.floor(random() * 3 * HOUR);
  const dice = random();
  if (dice < 0.5) return randomSeries(random, steps, now);
  if (dice < 0.6) return randomObjects(random, now);
  if (dice < 0.75) return randomFact(random, at);
  return dice < 0.85 ? randomCoverage(random, at) : randomEvent(random, at);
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

process.stdout.write(JSON.stringify([...scenes(), ...Array.from({ length: RANDOM_CASES }, (_, i) => randomCase(i))]));
