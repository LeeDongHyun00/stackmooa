// Plays the demos, the scene tests, the timing tests or random situations with the model (lib/engine.ts) and writes down every step:
// what came in, what was asked, and what the model said. src-tauri/src/rules/model.rs starts it, gives the same to the Rust engine
// through the store, and compares after every step. The answers are never committed.
//   node judge-answers.ts <what to play> <file to write>

import { closeSync, openSync, writeSync } from "node:fs";
import type { CoverageUpdate, IngestItem, MetricSeries, TopologyUpdate } from "../../docs/stage1/contracts/ingest.ts";
import type { Rule } from "../../docs/stage1/contracts/rules.ts";
import { cardOf } from "./lib/card.ts";
import { keepAcks, visibleFindings, watching, type EngineInput, type EngineState, type Entry } from "./lib/engine.ts";
import { flowOf } from "./lib/flow.ts";
import { glanceOf } from "./lib/glance.ts";
import { headlineOf, statesOf } from "./lib/home.ts";
import { loadDemos, loadDesign } from "./lib/load.ts";
import { mapOf, remembered, ROADS, withProject, type GroupMemory, type MapMemory } from "./lib/map.ts";
import { monitorOf } from "./lib/monitor.ts";
import { checkScene } from "./lib/random-check.ts";
import { playEdges } from "./lib/random-edges.ts";
import { dayStartOf, replay } from "./lib/replay.ts";
import { NO_PAST, rememberPast, type Past } from "./lib/past.ts";
import { atItsWorst, remember, type Steps } from "./lib/steps.ts";
import { timelineOf } from "./lib/timeline.ts";
import { burstNotices, falseNotices, inTime, STARTS } from "./lib/timing.ts";
import { rememberUnread, unreadEntries, type Unread } from "./lib/unread.ts";
import { expireCoverage, seconds, type CoverageState, type World } from "./lib/world.ts";

const [source = "", path = ""] = process.argv.slice(2);
const design = loadDesign();
const kinds = new Map(design.vocabulary.metrics.map((one) => [one.name, one.kind]));
const file = openSync(path, "w");
/** The app writes 0.25 seconds as .25, JavaScript as .250. */
const inShort = (json: string): string => json.replace(/(\d\d:\d\d:\d\d)\.(\d*?)0*Z"/g, (_all, time: string, part: string) => `${time}${part ? `.${part}` : ""}Z"`);
const write = (line: object): void => void writeSync(file, `${inShort(JSON.stringify(line))}\n`);
const iso = (time: number): string => new Date(time * 1000).toISOString();

// ── What the store already has ───────────────────────────

interface Cell { series: MetricSeries; key: string; at: number; to: number; value: number }
/** Something that is given to the store once its time has come. */
interface Due { key: string; at: number; item: IngestItem }

/** What was given to the store of one case. The model is given everything at once, also what has not happened yet. */
interface Case {
  id: number;
  last: EngineState;
  now: number;
  told: Map<string, string>;
  series: MetricSeries[] | null;
  cells: Map<string, number>;
  cellsDue: Cell[];
  world: World | null;
  others: Map<string, string>;
  othersDue: Due[];
  coverage: Map<string, CoverageState>;
  memory: MapMemory;
  steps: Steps;
  past: Past;
  outages: Unread[];
  /** What was told of the home screen, part by part. */
  home: Map<string, string>;
}

const rulesTold = new Map<string, number>();
const indexOf = new WeakMap<Rule, number>();
function ruleIndex(rule: Rule): number {
  const known = indexOf.get(rule);
  if (known !== undefined) return known;
  const text = JSON.stringify(rule);
  const index = rulesTold.get(text) ?? rulesTold.size;
  if (!rulesTold.has(text)) write({ kind: "rule", rule });
  rulesTold.set(text, index);
  indexOf.set(rule, index);
  return index;
}

const seriesKey = ({ metric, target, dims }: MetricSeries): string => JSON.stringify([metric, target, Object.entries(dims ?? {}).sort()]);

/** Every value the world has, the last one of each cell. */
function cellsOf(series: MetricSeries[]): Map<string, Cell> {
  return new Map(series.flatMap((one) => {
    const [start, name] = [seconds(one.start), seriesKey(one)];
    const ahead = kinds.get(one.metric) === "count" ? one.stepSec : 0;
    return one.values.flatMap((value, i): [string, Cell][] => {
      const at = start + i * one.stepSec;
      const key = `${name}|${one.stepSec}|${at}`;
      return value === null ? [] : [[key, { series: one, key, at, to: at + ahead, value }]];
    });
  }));
}

const same = (a: unknown, b: unknown): boolean => JSON.stringify(a) === JSON.stringify(b);

/** False if something the store has is not in this world: then it is another one. */
function takeSeries(mine: Case, { series }: World): boolean {
  if (mine.series === series) return true;
  const all = cellsOf(series);
  if ([...mine.cells.keys()].some((key) => !all.has(key))) return false;
  mine.cellsDue = [...all.values()].filter((cell) => mine.cells.get(cell.key) !== cell.value).sort((a, b) => a.to - b.to);
  mine.series = series;
  return true;
}

function takeOthers(mine: Case, world: World): boolean {
  const before = mine.world;
  if (before && before.facts === world.facts && before.events === world.events && before.objects === world.objects) return true;
  const all = [
    ...world.facts.map((item): Due => ({ key: JSON.stringify(item), at: seconds(item.at), item })),
    ...world.events.map((item): Due => ({ key: `event ${item.id}`, at: seconds(item.at), item })),
    ...world.objects.map((item): Due => ({ key: JSON.stringify(item), at: seconds(item.asOf), item })),
  ];
  const keys = new Set(all.map((one) => one.key));
  if ([...mine.others.keys()].some((key) => !keys.has(key))) return false;
  mine.othersDue = all.filter((one) => mine.others.get(one.key) !== JSON.stringify(one.item));
  mine.world = world;
  return true;
}

// ── The map ──────────────────────────────────────────────

/** Messages that leave the same memory behind. */
function messagesFor(memory: MapMemory): TopologyUpdate[] {
  return Object.values(memory).flatMap((group: GroupMemory): TopologyUpdate[] => {
    const { id, provider, named, places, calls, reads } = group;
    const always = ROADS.places.filter((one) => one.decidedBy === "project" && one.provider === provider).map((one) => one.kind);
    const spans = [...Object.values(places), ...Object.values(calls).flatMap((one) => Object.values(one))];
    const project = always.length ? places[always[0]!] : undefined;
    const newest = project?.last ?? spans.map((one) => one.last).sort((a, b) => seconds(b) - seconds(a))[0];
    const empty = { type: "topology" as const, group: { id, provider }, complete: false, places: [], calls: [] };
    const seen = Object.entries(places).filter(([kind]) => !always.includes(kind as never)).map(([kind, span]) => ({ kind, firstSeenAt: span.first, lastSeenAt: span.last }));
    const called = Object.entries(calls).flatMap(([to, callers]) => Object.entries(callers).map(([caller, span]) => ({ caller, to, firstSeenAt: span.first, lastSeenAt: span.last })));
    return [
      ...(project ? [{ ...empty, collector: "seen", asOf: project.first }] : []),
      ...(newest ? [{ ...empty, collector: "seen", asOf: newest, places: seen, calls: called } as TopologyUpdate] : []),
      ...(named ? [{ ...empty, collector: "seen", asOf: named.asOf, group: { id, provider, label: named.label, ...(named.region === null ? {} : { region: named.region }) } }] : []),
      ...Object.entries(reads).flatMap(([collector, read]) => [read.before, read.newest].flatMap((asOf) => (asOf ? [{ ...empty, collector, asOf, complete: true }] : []))),
    ];
  });
}

const inOrder = (value: unknown): unknown =>
  (value && typeof value === "object" && !Array.isArray(value) ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)).map(([key, one]) => [key, inOrder(one)])) : value);
const sameMemory = (a: MapMemory, b: MapMemory): boolean => same(inOrder(a), inOrder(b));

/** The projects to connect and the messages that turn what the store knows into this memory. None if there are no such ones. */
function takeMap(mine: Case, { memory }: World): { connected: string[]; messages: IngestItem[] } | null {
  if (mine.memory === memory) return { connected: [], messages: [] };
  // Nothing was read of these, so no message leads to them.
  const silent = Object.values(memory).filter((group) => !mine.memory[group.id] && !messagesFor({ [group.id]: group }).length);
  const messages = messagesFor(memory);
  const before = silent.reduce((all, { id, provider }) => withProject(all, id, provider), mine.memory);
  if (!sameMemory(messages.reduce(remembered, before), memory)) return null;
  mine.memory = memory;
  return { connected: silent.map(({ id }) => id), messages };
}

// ── What could be read ───────────────────────────────────

const rowKey = (row: CoverageUpdate): string => `${row.itemId}|${row.target}`;
const isSameState = (a: CoverageUpdate, b: CoverageUpdate): boolean => a.capability === b.capability && a.reading === b.reading;
const effective = (row: CoverageState, now: number) => {
  const [seen] = expireCoverage({ memory: {}, coverage: [row], events: [] } as unknown as World, now).coverage;
  const { capability, reading, reason, since, missingPermissions } = seen!;
  return [capability, reading, reason, since === null ? null : seconds(since), missingPermissions ?? []];
};
const asSent = ({ since: _since, ...row }: CoverageState): CoverageUpdate => row;

/**
 * Up to three batches: the time since when a state lasts is the first try that found it so. A row that runs out does so in the store too.
 */
function takeCoverage(mine: Case, { coverage }: World, now: number): IngestItem[][] | null {
  const keys = new Set(coverage.map(rowKey));
  if ([...mine.coverage.keys()].some((key) => !keys.has(key))) return null;
  const batches: IngestItem[][] = [[], [], []];
  for (const row of coverage) {
    const before = mine.coverage.get(rowKey(row));
    if (before && before.lastSuccessAt === row.lastSuccessAt && before.lastAttemptAt === row.lastAttemptAt && same(effective(before, now), effective(row, now))) continue;
    const since = before && isSameState(before, row) ? before.since : row.lastAttemptAt;
    if (since !== row.since) {
      const other = row.capability === "unsupported" ? "needs_setup" as const : "unsupported" as const;
      batches[0]!.push({ ...asSent(row), capability: other, reading: null });
      batches[1]!.push({ ...asSent(row), lastAttemptAt: row.since });
    }
    batches[2]!.push(asSent(row));
    mine.coverage.set(rowKey(row), row);
  }
  return batches;
}

// ── One step ─────────────────────────────────────────────

const cases = new WeakMap<EngineState, Case>();
let count = 0;

/** The line of the test that asked for it, to find it again. */
function whereFrom(): string {
  const lines = (new Error().stack ?? "").split("\n").filter((line) => line.includes("stage1") && !line.includes("judge-answers"));
  const test = lines.find((line) => line.includes(".test.ts") || line.includes("selftest.ts"));
  return /([\w-]+(?:\.test)?\.ts:\d+)/.exec(test ?? lines.at(-1) ?? "")?.[1] ?? "";
}

let label = "";

function newCase(before: EngineState): Case {
  const mine: Case = {
    id: count, last: before, now: -Infinity, told: new Map(), series: null, cells: new Map(), cellsDue: [], world: null, others: new Map(), othersDue: [],
    coverage: new Map(), memory: {}, steps: {}, past: NO_PAST, outages: [], home: new Map(),
  };
  count += 1;
  write({ kind: "case", case: mine.id, name: `${source} ${label || whereFrom()}`, states: changesOf(mine, before) });
  return mine;
}

/** The same entry however the model came to it. */
const plain = ({ ledOver, about, at: _at, ...entry }: Entry): object => ({ ...entry, ledOver: ledOver ?? [], about: about ?? {} });

function changesOf(mine: Case, state: EngineState): Record<string, object | null> {
  const texts = new Map(Object.entries(state).map(([id, entry]) => [id, JSON.stringify([plain(entry), mine.now === -Infinity ? entry.at : 0])]));
  const changed = Object.entries(state).filter(([id]) => mine.told.get(id) !== texts.get(id));
  const gone = [...mine.told.keys()].filter((id) => !texts.has(id));
  mine.told = texts;
  return Object.fromEntries([...changed.map(([id, entry]) => [id, { ...plain(entry), ...(mine.now === -Infinity ? { at: entry.at } : {}) }]), ...gone.map((id) => [id, null])]);
}

/** Values that lie next to each other in one series. */
function asSeries(cells: Cell[]): IngestItem[] {
  const groups = new Map<string, Cell[]>();
  for (const cell of cells) {
    const name = `${seriesKey(cell.series)}|${cell.series.stepSec}`;
    groups.set(name, [...(groups.get(name)?.length ? groups.get(name)! : []), cell]);
  }
  return [...groups.values()].flatMap((all) => {
    const { metric, target, dims, stepSec, quality } = all[0]!.series;
    const runs: Cell[][] = [];
    for (const cell of all) {
      const run = runs.at(-1);
      if (run && run.at(-1)!.at + stepSec === cell.at) run.push(cell);
      else runs.push([cell]);
    }
    return runs.map((run): IngestItem => ({ type: "metric", metric, target, ...(dims ? { dims } : {}), start: iso(run[0]!.at), stepSec, values: run.map((one) => one.value), quality }));
  });
}

function dueNow(mine: Case, now: number): IngestItem[] {
  const until = mine.cellsDue.findIndex((cell) => cell.to > now);
  const cells = mine.cellsDue.splice(0, until < 0 ? mine.cellsDue.length : until);
  for (const cell of cells) mine.cells.set(cell.key, cell.value);
  const others = mine.othersDue.filter((one) => one.at <= now);
  if (others.length) mine.othersDue = mine.othersDue.filter((one) => one.at > now);
  for (const one of others) mine.others.set(one.key, JSON.stringify(one.item));
  return [...others.map((one) => one.item), ...asSeries(cells)];
}

function batchesFor(mine: Case, world: World, now: number): { connected: string[]; batches: IngestItem[][] } | null {
  if (now < mine.now || !takeSeries(mine, world) || !takeOthers(mine, world)) return null;
  const map = takeMap(mine, world);
  const coverage = takeCoverage(mine, world, now);
  if (!map || !coverage) return null;
  const batches = [[...map.messages, ...coverage[0]!, ...dueNow(mine, now)], coverage[1]!, coverage[2]!].filter((batch) => batch.length > 0);
  return { connected: map.connected, batches };
}

/** The home screen of this step, only the parts that changed. What it remembers starts with the case. */
function homeOf(mine: Case, given: EngineInput, state: EngineState, now: number): Record<string, unknown> {
  const world = expireCoverage(given.world, now);
  const input = { ...given, world, registry: design.registry, now, dayStart: dayStartOf(now) };
  const visible = visibleFindings(input, state);
  mine.past = rememberPast(mine.past, mine.steps, state, visible);
  mine.steps = remember(mine.steps, state);
  mine.outages = rememberUnread(mine.outages, input);
  const findings = visible.map((finding) => atItsWorst(finding, mine.steps));
  const states = statesOf(input, findings, state);
  const { groups, nodes, edges } = world.topology;
  const home = {
    headline: headlineOf(input, findings, states), groups, nodes, edges, states, findings, glance: glanceOf(input, states, findings),
    flows: edges.map((edge) => flowOf(input, edge, states, findings)), monitor: monitorOf(input),
    timeline: timelineOf(world, findings, now, { steps: mine.steps, past: mine.past, unread: unreadEntries(input, mine.outages) }),
  };
  const changed = Object.entries(home).filter(([part, value]) => mine.home.get(part) !== JSON.stringify(value));
  for (const [part, value] of changed) mine.home.set(part, JSON.stringify(value));
  return Object.fromEntries(changed);
}

/** The opened places of this step, all of them. Every step of a demo has them, of the many others one in eleven. */
const CARDS_EVERY = source === "demos" ? 1 : 11;
let stepCount = 0;
function cardsOf(given: EngineInput, state: EngineState, now: number): object[] | null {
  stepCount += 1;
  if (stepCount % CARDS_EVERY) return null;
  const world = expireCoverage(given.world, now);
  const input = { ...given, world, registry: design.registry, now };
  return [...world.topology.groups, ...world.topology.nodes].filter((place) => !("presence" in place) || place.presence !== "absent").map(({ id }) => cardOf(input, state, id));
}

watching.onTick = (given: EngineInput, before: EngineState, now: number, after: EngineState): void => {
  if (!same(mapOf(given.world.memory, now, given.world.events), expireCoverage(given.world, now).topology)) throw new Error(`${whereFrom()}: a map that no message leads to`);
  if (Object.values(after).some((entry) => entry.at !== now)) throw new Error("an entry that was not looked at");
  const known = cases.get(before);
  let mine = known?.last === before ? known : newCase(before);
  let news = batchesFor(mine, given.world, now);
  if (!news) {
    mine = newCase(before);
    news = batchesFor(mine, given.world, now);
  }
  if (!news) throw new Error(`${whereFrom()}: a world that no message leads to`);
  mine.now = now;
  mine.last = after;
  cases.set(after, mine);
  const acks = given.acks ?? {};
  write({
    kind: "step", case: mine.id, now, ...news, rules: given.rules.map(ruleIndex), rulesOff: given.rulesOff ?? [], answers: given.answers ?? {}, acks,
    runningSince: given.runningSince ?? null, states: changesOf(mine, after), kept: keepAcks(acks, after, now, given.world),
    visible: visibleFindings({ ...given, world: expireCoverage(given.world, now) }, after).map((one) => one.id),
    home: homeOf(mine, given, after, now), cards: cardsOf(given, after, now),
  });
};

// ── What to play ─────────────────────────────────────────

const RANDOM_SCENES = 24;
/** New situations every day, the same ones all day long. Set STACKMOOA_SEED to play those of another day again. */
const FIRST_SEED = Number(process.env.STACKMOOA_SEED ?? 50_000 + Math.floor(Date.now() / 86_400_000) * RANDOM_SCENES);

function playRandom(): void {
  for (let seed = FIRST_SEED; seed < FIRST_SEED + RANDOM_SCENES; seed += 1) {
    label = `seed ${seed}`;
    checkScene(seed, seed % 4 === 0);
  }
}

const EDGES = 120;
function playAllEdges(): void {
  for (let seed = FIRST_SEED; seed < FIRST_SEED + EDGES; seed += 1) {
    label = `edges, seed ${seed}`;
    playEdges(seed);
  }
}

/** A part of what the timing tests play: all of it would take an hour. */
function playTiming(): void {
  label = `a quiet day with few requests, seed ${FIRST_SEED}`;
  falseNotices(FIRST_SEED, 20, 1);
  label = `a week of bursts and deployments, seed ${FIRST_SEED}`;
  burstNotices(FIRST_SEED, 40, true);
  for (const start of STARTS) {
    label = `failures begin: ${start}`;
    inTime(start, 40, 0.5, 50, 12);
  }
}

if (source === "demos") loadDemos().forEach((demo) => replay(demo.steps, design));
else if (source === "random") playRandom();
else if (source === "edges") playAllEdges();
else if (source === "timing") playTiming();
else await import(`./${source}.ts`);

process.on("exit", () => closeSync(file));
