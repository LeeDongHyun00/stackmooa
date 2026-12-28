// Situations judged at uneven times, most of them right at an edge: a second before a limit, on it and after it. Whoever looks once a minute
// never asks there. Only judge-answers.ts plays this, to compare the Rust engine with the model.

import type { IngestItem, InventoryObject, ObjectSet } from "../../../docs/stage1/contracts/ingest.ts";
import type { Rule } from "../../../docs/stage1/contracts/rules.ts";
import type { Answers } from "./conditions.ts";
import { NODE } from "./demo-data.ts";
import { canFold, fold, keepAcks, tick, visibleFindings, type Acks, type EngineState } from "./engine.ts";
import { loadDemos } from "./load.ts";
import { END, pick, rowsOf, sceneOf, START, worldAt } from "./random-scene.ts";
import { deploy, design, randomFrom, SITE, stamp, timeOf, worldOf, type Row, type Traffic } from "./scenes.ts";
import { mapOf } from "./map.ts";
import { addItems, EMPTY, seconds, type World } from "./world.ts";

type Random = () => number;
const STEPS = 110;
const DAY = 86400;
/** 180: the app was paused. 600 and 1800: a problem covers another. 3600: it is the same problem again. A day: a closed one is forgotten. */
const LIMITS_SEC = [60, 180, 600, 1800, 3600, DAY];
const ORDINARY_SEC = [60, 60, 60, 60, 120, 180, 300];
const LEVELS = ["INFO", "WARN", "ERROR"] as const;
const LISTS: [set: string, target: string][] = design.rules.flatMap((rule) =>
  Object.values(rule.values).flatMap((value) => ("objects" in value ? [[value.objects, rule.scope.kinds[0]!] as [string, string]] : [])));

/** Requests and failures whose share or count lies right on a limit of the rules, in pieces of a few minutes. */
const ROWS: Row[] = ([[0, 0, 0], [1, 0, 0], [1, 1, 0], [2, 0, 2], [3, 3, 0], [4, 0, 0], [5, 1, 0], [10, 0, 2], [10, 1, 0], [10, 2, 5], [20, 1, 0], [20, 4, 4], [25, 0, 5], [50, 1, 0], [50, 10, 10], [100, 2, 0], [100, 5, 20], [150, 3, 0], [9, 6, 0]] as const)
  .map(([requests, errors, clientErrors]) => ({ requests, errors, clientErrors }));
const PIECES = [1, 2, 5, 10, 30, 60, 240];

function onTheLimit(random: Random, from: number, to: number): Traffic {
  const rows: (Row | null)[] = [];
  const isSparse = random() < 0.6;
  while (rows.length < to - from) {
    const row = random() < 0.05 ? null : pick(random, ROWS);
    // One minute with requests and then none is how a count stays exactly on its limit for a whole window.
    rows.push(...Array.from({ length: pick(random, PIECES) }, (_, i) => (row && isSparse && i > 0 ? NOTHING : row)));
  }
  return (minute) => rows[minute - from] ?? null;
}
const NOTHING: Row = { requests: 0, errors: 0, clientErrors: 0 };

/** A place whose values come by the hour, on top of what comes by the minute. */
function byTheHour(random: Random): IngestItem[] {
  if (random() < 0.7) return [];
  const rows = Array.from({ length: 13 }, () => pick(random, ROWS));
  const series = (metric: string, values: number[]): IngestItem => ({ type: "metric", metric, target: NODE.edgeFunctions, start: stamp(START), stepSec: 3600, values, quality: "measured" });
  return [series("http.requests", rows.map((row) => row.requests)), series("http.server_errors", rows.map((row) => row.errors)), series("http.client_errors", rows.map((row) => row.clientErrors ?? 0))];
}

function limitWorld(random: Random): World {
  const load = () => onTheLimit(random, START, END);
  const deploys = Array.from({ length: Math.floor(random() * 4) }, () => deploy(Math.floor(random() * 600) - 180));
  return worldOf({ from: START, to: END, functions: load(), api: load(), auth: load(), isUp: () => random() < 0.8, more: [...deploys, ...byTheHour(random)] });
}

/** Two services in one: each provider has two projects, and no project may be judged by what was read of the other. */
export function besides(one: World, other: World): World {
  const second = JSON.parse(JSON.stringify(other).replaceAll("@r1", "@s1").replaceAll("@r2", "@s2")) as World;
  const isOwn = ({ target }: { target: string }): boolean => target !== NODE.client;
  const memory = { ...one.memory, ...second.memory };
  return {
    memory, topology: mapOf(memory), series: [...one.series, ...second.series.filter(isOwn)], events: [...one.events, ...second.events.filter(isOwn)],
    facts: [...one.facts, ...second.facts.filter(isOwn)], objects: [...one.objects, ...second.objects], coverage: [...one.coverage, ...second.coverage.filter(isOwn)],
  };
}

/** Every time that means something, moved by every limit. */
function edgesOf(state: EngineState, rules: Rule[]): number[] {
  return Object.entries(state).flatMap(([id, entry]) => {
    const rule = rules.find((one) => one.id === id.split("|")[0]);
    const waits = rule ? [rule.recoverSec, ...rule.levels.map((level) => level.forSec)] : [];
    const { finding } = entry;
    const times = [entry.clearSince, ...Object.values(entry.pending), ...(finding ? [finding.startedAt, finding.resolvedAt, finding.updatedAt].map((time) => (time ? seconds(time) : null)) : [])];
    return times.flatMap((time) => (time === null ? [] : [...waits, ...LIMITS_SEC].map((wait) => time + wait)));
  });
}

function nextTime(random: Random, now: number, state: EngineState, rules: Rule[]): number {
  if (random() < 0.45) return now + pick(random, ORDINARY_SEC);
  if (random() < 0.3) return now + pick(random, LIMITS_SEC.slice(0, 5)) + pick(random, [-1, 0, 1]);
  // The near ones, or everything would be over at once. Seldom a far one.
  const reach = random() < 0.05 ? DAY + 1 : 1801;
  const near = edgesOf(state, rules).map((time) => time + pick(random, [-1, 0, 1])).filter((time) => time > now && time <= now + reach);
  return near.length ? pick(random, near) : now + 60;
}

function listOf(random: Random, world: World, now: number): ObjectSet[] {
  const [set, kind] = pick(random, LISTS);
  const places = world.topology.nodes.filter((node) => node.kind === kind);
  const target = (places.length ? pick(random, places).id : undefined) ?? world.topology.groups.find((group) => `${group.provider}.project` === kind)?.id ?? world.topology.groups.at(-1)?.id;
  if (!target) return [];
  const objects = ["a", "b", "c", "d"].filter(() => random() < 0.5)
    .map((key): InventoryObject => ({ key, groupKey: pick(random, ["g", "h"]), level: pick(random, LEVELS), label: `public.${key}` }));
  return [{ type: "objects", set, target, asOf: new Date(now * 1000).toISOString(), complete: random() < 0.7, objects }];
}

function answersOf(random: Random, world: World, before: Answers, now: number): Answers {
  const all = world.objects.flatMap((one) => one.objects.map((item) => [`${one.set}|${item.key}`, item] as const));
  if (!all.length) return before;
  const [key, item] = pick(random, all);
  return { ...before, [key]: { answer: random() < 0.6 ? "intended" : "not_intended", level: random() < 0.7 ? item.level : pick(random, LEVELS), at: new Date(now * 1000).toISOString() } };
}

function acksOf(random: Random, state: EngineState, before: Acks, now: number): Acks {
  const open = Object.entries(state).filter(([, { finding }]) => finding?.status === "open");
  if (!open.length) return before;
  const [id, { finding, measure }] = pick(random, open);
  return { ...before, [id]: { at: new Date(now * 1000).toISOString(), severity: random() < 0.8 ? finding!.severity : "info", measure: measure === null ? null : measure * pick(random, [0.4, 0.5, 1]) } };
}

/** Rules that are switched off by the user, also one that can't be, and now and then rules that are not there at all. */
function rulesOf(random: Random): { rules: Rule[]; rulesOff: string[] } {
  const some = (chance: number): Rule[] => design.rules.filter(() => random() < chance);
  return { rules: random() < 0.3 ? some(0.7) : design.rules, rulesOff: random() < 0.4 ? some(0.15).map((rule) => rule.id) : [] };
}

export function playEdges(seed: number): void {
  const { scene, random: ofScene } = sceneOf(seed);
  const random = randomFrom(seed * 104_729 + 5);
  const demo = pick(random, loadDemos());
  const isDemo = random() < 0.25;
  const steps: IngestItem[] = demo.steps.flatMap((step) => step.ingest);
  let world = isDemo ? addItems(EMPTY, steps) : random() < 0.65 ? limitWorld(random) : worldAt(scene, rowsOf(scene, ofScene), 0);
  if (!isDemo && random() < 0.3) world = besides(world, limitWorld(random));
  let now = isDemo ? seconds(demo.steps[0]!.asOf) - 300 : timeOf(START + 60);
  let [state, acks, answers, given]: [EngineState, Acks, Answers, ReturnType<typeof rulesOf>] = [{}, {}, {}, { rules: design.rules, rulesOff: [] }];
  let runningSince: number | undefined;
  for (let step = 0; step < STEPS; step += 1) {
    if (random() < 0.15) world = addItems(world, listOf(random, world, now));
    if (random() < 0.1) world = addItems(world, [{ type: "fact", fact: "dns.status", target: SITE, value: pick(random, ["ok", "failed", "unverified"]), at: new Date(now * 1000).toISOString() } as IngestItem]);
    if (random() < 0.15) answers = answersOf(random, world, answers, now);
    if (random() < 0.15) acks = acksOf(random, state, acks, now);
    if (random() < 0.06) given = rulesOf(random);
    if (random() < 0.05) runningSince = random() < 0.7 ? now - pick(random, [0, 60, 600]) : undefined;
    const input = { world, vocabulary: design.vocabulary, texts: design.texts.ko, ...given, answers, acks, runningSince };
    state = tick(input, state, now);
    acks = keepAcks(acks, state, now, world);
    const shown = visibleFindings(input, state).filter(canFold);
    if (shown.length && random() < 0.2) state = fold(state, pick(random, shown).id, random() < 0.8, now);
    now = nextTime(random, now, state, given.rules);
  }
}
