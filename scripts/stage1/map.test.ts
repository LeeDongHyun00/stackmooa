// The places and roads of the map: every decision in docs/stage1/02-data-format.md, chapter 6, has a test here that fails when the rule is broken.
//   node --test map.test.ts

import assert from "node:assert/strict";
import { test } from "node:test";
import type { DemoScenario } from "../../docs/stage1/contracts/demo.ts";
import type { Caller, FlowEdge, IngestItem, MetricSeries, MonitorEvent, NodeKind, TopologyUpdate } from "../../docs/stage1/contracts/ingest.ts";
import type { EdgeFlow, TargetState } from "../../docs/stage1/contracts/screen.ts";
import { baseline, NODE, SUPABASE, VERCEL } from "./lib/demo-data.ts";
import { cardNotes } from "./lib/card.ts";
import { flowOf } from "./lib/flow.ts";
import { fromFunctionStats, fromGatewayLog, fromUsage, listed, seenMessage, type GatewayRow, type HealthCheck } from "./lib/from-provider.ts";
import { headlineOf, statesOf } from "./lib/home.ts";
import { jsonFiles, readJson } from "./lib/load.ts";
import { mapOf, remembered, ROADS, type FlowMap, type MapMemory } from "./lib/map.ts";
import { replay, type Expected } from "./lib/replay.ts";
import { TOLERATED_SEC } from "./lib/clock.ts";
import { checkRoads } from "./lib/road-check.ts";
import { count, design, http, play, stamp, timeOf, traffic, worldOf } from "./lib/scenes.ts";
import { falselyFine, oldFlows } from "./lib/state-check.ts";
import { addItems, EMPTY, expireCoverage, type World } from "./lib/world.ts";

const { client: CLIENT, site: SITE, functions: FUNCTIONS, api: API, auth: AUTH, storage: STORAGE, realtime: REALTIME, edgeFunctions: EDGE, database: DATABASE } = NODE;
const vercel = { id: VERCEL, provider: "vercel" } as const;
const supabase = { id: SUPABASE, provider: "supabase" } as const;
const T = timeOf(0);
const DAY = 86400;
const at = (time: number): string => new Date(time * 1000).toISOString().replace(".000Z", "Z");

const healthy = { from: -240, to: 60, functions: traffic(720), api: traffic(1080), auth: traffic(180) };

// ── Messages ────────────────────────────────────────────────────────

const deployment = (time: number, hasFunctions: boolean, complete = true) => listed("vercel.deployment_detail", vercel, time, hasFunctions ? ["vercel.functions"] : [], complete);
const functionList = (time: number, hasSome: boolean, complete = true) => listed("supabase.functions", supabase, time, hasSome ? ["supabase.edge_functions"] : [], complete);
const usage = (time: number, kinds: NodeKind[] = [], complete = true) => listed("supabase.usage_daily", supabase, time, kinds, complete);
const logs = (time: number, calls: [Caller, NodeKind][] = [], complete = true) =>
  seenMessage("supabase.logs.edge", supabase, time, complete, [], calls.map(([caller, to]) => ({ caller, to, firstSeenAt: at(time - 60), lastSeenAt: at(time - 60) })));
const projects = (time: number): TopologyUpdate[] => [listed("vercel.projects", { ...vercel, label: { text: "shop" } }, time, []), listed("supabase.projects", { ...supabase, label: { text: "shop-db" }, region: "eu-west-1" }, time, [])];

const project = (time: number, complete = true): TopologyUpdate => listed("vercel.project", vercel, time, [], complete);

const mapFrom = (messages: TopologyUpdate[]): FlowMap => mapOf(messages.reduce<MapMemory>(remembered, {}));
const presence = ({ nodes }: Pick<FlowMap, "nodes">, id: string): string | undefined => nodes.find((node) => node.id === id)?.presence;
const road = ({ edges }: Pick<FlowMap, "edges">, from: string, to: string): FlowEdge | undefined => edges.find((edge) => edge.id === `${from}>${to}`);
const roadIds = ({ edges }: FlowMap): string[] => edges.map((edge) => edge.id);
/** Everything was read, and only what the calls say is in use. */
const readAll = (functions: boolean, edge: boolean, calls: [Caller, NodeKind][]): TopologyUpdate[] =>
  [...projects(T), deployment(T, functions), functionList(T, edge), usage(T), logs(T, calls)];

// ── 1. One map from many replies ────────────────────────────────────

function shuffled<T>(items: T[], seed: number): T[] {
  let state = seed;
  const next = () => (state = (state * 48271) % 2147483647) / 2147483647;
  return items.map((item) => ({ item, order: next() })).sort((a, b) => a.order - b.order).map(({ item }) => item);
}

test("parts, late messages, repeats and any order end in the same map", () => {
  const messages = [
    ...projects(T), ...projects(T + 600), deployment(T, true), deployment(T + 300, false), deployment(T + 600, false), functionList(T, true), functionList(T + 900, true, false),
    usage(T, ["supabase.auth"]), logs(T, [["browser", "supabase.data_api"]]), logs(T + 60, [["server_page", "supabase.data_api"], ["unknown", "supabase.auth"]], false), logs(T + 120, [["phone", "supabase.storage"]]),
    listed("supabase.projects", { ...supabase, label: { text: "renamed" } }, T, []),
  ];
  const whole = mapFrom(messages);
  assert.equal(presence(whole, FUNCTIONS), "absent");
  for (let seed = 1; seed <= 40; seed += 1) {
    const twice = shuffled([...messages, ...messages], seed);
    assert.deepEqual(mapFrom(twice), whole, `seed ${seed}`);
    const world = [twice.slice(0, 7), twice.slice(7, 9), twice.slice(9)].reduce<World>((all, part) => addItems(all, part), EMPTY);
    assert.deepEqual(world.topology, whole, `in three deliveries, seed ${seed}`);
  }
});

test("two names given in the same second end in the same name, whichever comes first", () => {
  const named = (text: string) => listed("supabase.projects", { ...supabase, label: { text } }, T, []);
  const nameOf = (...texts: string[]) => mapFrom(texts.map(named)).groups[0]!.label;
  assert.deepEqual(nameOf("old", "new"), nameOf("new", "old"));
});

test("one collector's message does not take away what another one found", () => {
  const map = mapFrom([...readAll(true, true, [["browser", "supabase.data_api"]]), ...projects(T + 600), usage(T + 600), logs(T + 600)]);
  for (const id of [SITE, FUNCTIONS, EDGE, API, DATABASE]) assert.equal(presence(map, id), "present", id);
  assert.ok(road(map, CLIENT, API));
});

test("a provider that is not connected has no places, and the users are always there", () => {
  assert.deepEqual(mapFrom([]).nodes.map((node) => node.id), [CLIENT]);
  const onlyVercel = mapFrom([projects(T)[0]!, deployment(T, true)]);
  assert.deepEqual([onlyVercel.nodes.map((node) => node.id), roadIds(onlyVercel)], [[CLIENT, SITE, FUNCTIONS], [`${CLIENT}>${SITE}`, `${SITE}>${FUNCTIONS}`]]);
  const onlySupabase = mapFrom([projects(T)[1]!]);
  assert.equal(presence(onlySupabase, DATABASE), "present", "the database comes with the project");
  assert.equal(presence(onlySupabase, SITE), undefined);
});

test("two projects of one provider do not share roads", () => {
  const other = seenMessage("supabase.logs.edge", { id: "supabase@r3", provider: "supabase" }, T, true, [], [{ caller: "browser", to: "supabase.data_api", firstSeenAt: at(T), lastSeenAt: at(T) }]);
  const map = mapFrom([...readAll(true, true, [["edge_function", "supabase.data_api"]]), other, listed("supabase.functions", { id: "supabase@r3", provider: "supabase" }, T, [])]);
  assert.ok(road(map, EDGE, API) && road(map, CLIENT, "data_api@r3"));
  assert.equal(road(map, EDGE, "data_api@r3"), undefined);
  assert.equal(road(map, API, "database@r3"), undefined);
});

// ── 2. There, not in use, can't find out ────────────────────────────

test("a request decides about the Data API, login, storage and realtime", () => {
  const places = [API, AUTH, STORAGE, REALTIME];
  const states = (messages: TopologyUpdate[]) => places.map((id) => presence(mapFrom([...projects(T), ...messages]), id));
  assert.deepEqual(states([]), Array(4).fill("unknown"), "nothing was read");
  assert.deepEqual(states([usage(T)]), Array(4).fill("unknown"), "the logs are missing");
  assert.deepEqual(states([logs(T)]), Array(4).fill("unknown"), "the week is missing");
  assert.deepEqual(states([usage(T, [], false), logs(T)]), Array(4).fill("unknown"), "the week was read in part");
  assert.deepEqual(states([usage(T), logs(T)]), Array(4).fill("absent"));
  assert.deepEqual(states([usage(T), logs(T), logs(T + 60, [["browser", "supabase.realtime"]], false)]), ["absent", "absent", "absent", "present"]);
});

test("not in use is an answer from the past, and is not believed for ever", () => {
  const messages = [...projects(T), deployment(T, false), functionList(T, false), usage(T), logs(T)];
  const partly = [functionList(T + 9 * DAY, false, false), usage(T + 9 * DAY, [], false), logs(T + 9 * DAY, [], false)];
  const at9 = (more: TopologyUpdate[]) => expireCoverage(addItems(addItems(EMPTY, messages), more), T + 9 * DAY).topology;
  assert.deepEqual([API, AUTH, STORAGE, REALTIME, EDGE].map((id) => presence(at9(partly), id)), Array(5).fill("unknown"));
  assert.deepEqual([API, REALTIME, EDGE].map((id) => presence(at9([functionList(T + 8 * DAY, false), usage(T + 8 * DAY), logs(T + 8 * DAY)]), id)), Array(3).fill("absent"));
  assert.equal(presence(at9([]), FUNCTIONS), "unknown", "nobody could read the project, so nobody knows whether there was another deployment");
  assert.equal(presence(at9([project(T + 8 * DAY)]), FUNCTIONS), "absent", "a deployment does not change until the next one");
  assert.equal(presence(at9([project(T + 8 * DAY, false)]), FUNCTIONS), "unknown", "half an answer is none");
});

test("no functions is only true until the next deployment", () => {
  const live = (time: number, target: string): MonitorEvent => ({
    type: "event", id: `deployment.live:${target}:${time}`, kind: "deployment.live", sourceId: "d2", at: at(time), endAt: at(time), target, itemId: null, severity: "info", confidence: "confirmed", message: { key: "event.deployment.live" },
  });
  const world = addItems(EMPTY, [...projects(T), deployment(T, false), live(T - 60, SITE)]);
  const after = (items: IngestItem[], now: number) => presence(expireCoverage(addItems(world, items), now).topology, FUNCTIONS);
  const known = (time: number) => after([project(time)], time + 60);
  assert.equal(known(T + 30 * DAY), "absent", "the deployment that was looked at is still the one that runs");
  assert.equal(after([live(T + 30, SITE)], T + 900), "unknown", "one that came right after the look is a new one too");
  assert.equal(after([live(T + DAY, SITE)], T + DAY + 300), "absent", "the look at the new one takes a moment");
  assert.equal(after([live(T + DAY, SITE)], T + DAY + 900), "unknown", "nobody could look at the new one");
  assert.equal(after([live(T + DAY, SITE), deployment(T + DAY + 30, false)], T + 2 * DAY), "absent", "it was looked at");
  assert.equal(after([live(T + DAY, "site@r9")], T + 1.5 * DAY), "absent", "a deployment of another project");
});

test("a look with a time ahead of the clock says nothing", () => {
  const seen = (ahead: number) => mapOf([...projects(T), deployment(T + ahead, false), functionList(T + ahead, false)].reduce<MapMemory>(remembered, {}), T);
  assert.deepEqual([FUNCTIONS, EDGE].map((id) => presence(seen(TOLERATED_SEC), id)), ["absent", "absent"]);
  assert.deepEqual([FUNCTIONS, EDGE].map((id) => presence(seen(3 * DAY), id)), ["unknown", "unknown"]);
});

test("one function that could not be read leaves no sum behind", () => {
  const one = { requests: [5, 5, 5, 5], serverErrors: [0, 0, 0, 0], clientErrors: [0, 0, 0, 0], averageMs: [100, 100, 100, 100] };
  const span = { from: T, stepSec: 60, steps: 4 };
  const valuesOf = (answers: (typeof one | null)[]) => fromFunctionStats(supabase, T + 240, span, answers).flatMap((item) => (item.type === "metric" && item.metric !== "http.latency_ms" ? [item.values] : []));
  assert.deepEqual(valuesOf([one, one])[0], [10, 10, 10, 10]);
  assert.deepEqual(valuesOf([one, null]), Array(3).fill([null, null, null, null]));
  assert.deepEqual(valuesOf([]), Array(3).fill([0, 0, 0, 0]), "a project without calls was read");
  const seen = fromFunctionStats(supabase, T + 240, span, [one, null]).find((item) => item.type === "topology");
  assert.equal(seen?.places.length, 1, "what was seen was seen");
});

test("a step that is not over yet is not counted", () => {
  const span = { from: T, stepSec: 3600, steps: 2 };
  const stats = fromFunctionStats(supabase, T + 3600 + 900, span, [{ requests: [60, 9], serverErrors: [3, 1], clientErrors: [0, 0], averageMs: [100, 100] }]);
  assert.deepEqual(stats.flatMap((item) => (item.type === "metric" ? [item.values] : [])), [[60, null], [3, null], [0, null], [100, null]]);
  const minutes = { from: T, stepSec: 60, steps: 2 };
  const requests = (items: IngestItem[]) => items.flatMap((item) => (item.type === "metric" && item.metric === "http.requests" && !item.dims && item.target === API ? [item.values] : []));
  const rows = [0, 1].map((step): GatewayRow => ({ step, place: "supabase.data_api", caller: "browser", requests: 4 }));
  assert.deepEqual(requests(fromGatewayLog({ group: supabase, asOf: T + 90, span: minutes, rows, healthChecks: [], complete: true })), [[4, null]]);
  assert.deepEqual(requests(fromUsage("supabase.usage_recent", { group: supabase, asOf: T + 90, span: minutes, rows: { "supabase.data_api": [4, 4] }, healthChecks: [], complete: true })), [[4, null]]);
});

test("silence takes no place and no road away", () => {
  const used = readAll(true, false, [["browser", "supabase.auth"]]);
  const silent = Array.from({ length: 30 }, (_, day) => [usage(T + day * DAY), logs(T + day * DAY)]).flat();
  const map = mapFrom([...used, ...silent]);
  assert.equal(presence(map, AUTH), "present");
  assert.equal(road(map, CLIENT, AUTH)?.evidence, "observed");
});

test("a list decides about functions and Edge Functions, and one log line proves functions", () => {
  assert.equal(presence(mapFrom(projects(T)), FUNCTIONS), "unknown");
  assert.equal(presence(mapFrom([...projects(T), deployment(T, false)]), FUNCTIONS), "absent");
  const line = seenMessage("vercel.runtime_logs", vercel, T, false, [{ kind: "vercel.functions", firstSeenAt: at(T), lastSeenAt: at(T) }]);
  assert.equal(presence(mapFrom([...projects(T), line]), FUNCTIONS), "present");
});

// ── 3. Deployed but never called ────────────────────────────────────

const flowsOf = (world: World, minute = 60, states: TargetState[] = []): EdgeFlow[] => {
  const input = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules, registry: design.registry, world, now: timeOf(minute) };
  return world.topology.edges.map((edge) => flowOf(input, edge, states));
};
const flow = (flows: EdgeFlow[], from: string, to: string): EdgeFlow => flows.find((one) => one.edge === `${from}>${to}`)!;

test("deployed functions that nobody called have a still road that says zero", () => {
  const world = withEdge(0);
  assert.deepEqual([presence(world.topology, EDGE), flow(flowsOf(world), CLIENT, EDGE).perMinute, flow(flowsOf(world), CLIENT, EDGE).errorRatio], ["present", 0, null]);
  assert.equal(flow(flowsOf(worldOf({ from: -240, to: 60 })), SITE, FUNCTIONS).perMinute, 0);
});

// ── 4. Deleted, not silent ──────────────────────────────────────────

test("only a complete list, read twice in a row, takes a place away", () => {
  const start = [...projects(T), deployment(T, true)];
  const after = (...later: TopologyUpdate[]) => presence(mapFrom([...start, ...later]), FUNCTIONS);
  assert.equal(after(deployment(T + 60, false)), "present", "once is not enough");
  assert.equal(after(deployment(T + 60, false), deployment(T + 60, false)), "present", "the same reply twice is one reading");
  assert.equal(after(deployment(T + 60, false, false), deployment(T + 120, false, false)), "present", "a partial list says nothing");
  assert.equal(after(deployment(T + 60, false), deployment(T + 120, false)), "absent");
  assert.equal(after(deployment(T + 60, false), deployment(T + 120, true)), "present", "it came back in between");
  assert.equal(after(deployment(T + 60, false), deployment(T + 120, false), deployment(T + 180, true)), "present");
});

const eventsOf = (deliveries: IngestItem[][]) =>
  deliveries.reduce<World>((world, items) => addItems(world, items), EMPTY).events.filter((event) => event.kind.startsWith("place.")).map((event) => [event.message.key, event.target, event.at]);

test("the timeline says that a place is gone, and the history stays", () => {
  assert.deepEqual(eventsOf([[...projects(T), deployment(T, true)], [deployment(T + 60, false)], [deployment(T + 120, false)]]), [["event.place.gone", FUNCTIONS, at(T + 120)]]);
  assert.deepEqual(eventsOf([[...projects(T), deployment(T, true)], [deployment(T + 120, false)], [deployment(T + 60, false), usage(T + 600)]]), [["event.place.gone", FUNCTIONS, at(T + 120)]],
    "the same time if the lists come in another order, or with news of another project");
  const world = worldOf({ from: -240, to: 60, functions: traffic(720), more: [deployment(T + 60, false), deployment(T + 120, false)] });
  assert.equal(presence(world.topology, FUNCTIONS), "absent");
  assert.ok(world.series.some((one) => one.target === FUNCTIONS) && world.memory[VERCEL]!.places["vercel.functions"]);
  const input = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules, registry: design.registry, world, now: timeOf(5) };
  assert.ok(!statesOf(input, [], {}).some((state) => state.target === FUNCTIONS));
});

// ── 5. Who is asking ────────────────────────────────────────────────

test("users are browsers and phones, server-made pages are the functions", () => {
  const map = mapFrom(readAll(true, true, [["phone", "supabase.data_api"], ["server_page", "supabase.auth"], ["edge_function", "supabase.storage"]]));
  assert.deepEqual([road(map, CLIENT, API), road(map, FUNCTIONS, AUTH), road(map, EDGE, STORAGE)].map((one) => one?.evidence), ["observed", "observed", "observed"]);
  assert.deepEqual([road(map, FUNCTIONS, API), road(map, CLIENT, AUTH), road(map, CLIENT, STORAGE)], [undefined, undefined, undefined]);
});

/** Asks the query itself, line by line, in its order. */
function callerOf(info: string, agent = ""): string {
  const { request } = design.collectors.find((one) => one.id === "supabase.logs.edge")!;
  const lines = request.kind === "logs" ? [...request.sql.matchAll(/headers\.(x_client_info|user_agent)'\] like '(%?)([^%']+)%', '([a-z_]+)'/g)] : [];
  return lines.find(([, header, anywhere, label]) => { const text = header === "user_agent" ? agent : info; return anywhere ? text.includes(label!) : text.startsWith(label!); })?.[4] ?? "unknown";
}

test("the libraries for phones are known by their labels", () => {
  const phones = [
    "supabase-flutter/3.0.0; platform=Android; platform-version=15; runtime=dart; framework=flutter; framework-version=3.35", "supabase-flutter/1.10.0", "supabase-dart/2.0.0; platform=iOS; runtime=dart",
    "supabase-kt/3.0.0; platform=Android; platform-version=15; runtime=kotlin", "supabase-kt/2.0.0", "supabase-swift/2.0.0; platform=iOS; runtime=swift", "supabase-js-react-native/2.0.0",
  ];
  assert.deepEqual(phones.map((info) => callerOf(info)), phones.map(() => "phone"));
  assert.equal(callerOf("supabase-flutter/3.0.0; platform=browser; runtime=dart; framework=flutter", "Mozilla/5.0"), "browser", "Flutter in a browser");
  assert.equal(callerOf("supabase-py/2.0.0"), "unknown", "a label nobody knows is not guessed");
});

const nameless: [Caller, NodeKind][] = [["unknown", "supabase.data_api"]];

test("a caller without a label is guessed only from the kinds of functions there are", () => {
  const guesses = (functions: boolean, edge: boolean) => [road(mapFrom(readAll(functions, edge, nameless)), FUNCTIONS, API)?.evidence, road(mapFrom(readAll(functions, edge, nameless)), EDGE, API)?.evidence];
  assert.deepEqual(guesses(true, false), ["assumed", undefined]);
  assert.deepEqual(guesses(false, true), [undefined, "assumed"]);
  assert.deepEqual(guesses(true, true), ["assumed", "assumed"]);
  assert.deepEqual(guesses(false, false), [undefined, undefined]);
  assert.equal(road(mapFrom(readAll(false, false, nameless)), CLIENT, API), undefined, "nor is it called the users");
});

test("realtime that turns everybody away is not fine and was not opened", () => {
  const at60 = (clientErrors: number) => {
    const world = withCalls(false, false, everyMinute({ place: "supabase.realtime", caller: "browser", requests: 4, clientErrors }));
    const input = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules, registry: design.registry, world: expireCoverage(world, T + 3600), now: T + 3600 };
    const place = statesOf(input, [], {}).find((state) => state.target === REALTIME)!;
    return { place, opened: cardNotes(input, REALTIME).find((note) => note.key === "note.realtime_openings")?.params?.["count"]?.value };
  };
  const refused = at60(4);
  assert.deepEqual([refused.place.health, refused.place.verdict, refused.opened], ["unknown", "unavailable", undefined]);
  assert.deepEqual(refused.place.summary, { key: "summary.refused", params: { count: { type: "count", value: 240 }, refused: { type: "count", value: 240 } } });
  assert.equal(at60(1).opened, 180, "only what was let in was opened");
});

test("storage and realtime can't be checked when their log can't be read, whatever the status of the project says", () => {
  const world = withCalls(false, false, everyMinute({ place: "supabase.storage", caller: "browser", requests: 4 }, { place: "supabase.realtime", caller: "browser", requests: 1 }));
  const answering = Object.fromEntries([STORAGE, REALTIME].map((id) => [`sb-1.service-down|${id}`, { verdict: "clear" as const, reason: null, at: T + 3600, measure: null, pending: {}, clearSince: null, finding: null }]));
  const states = (isRead: boolean) => {
    const coverage = world.coverage.map((row) => (row.itemId === "SB-4" && !isRead ? { ...row, capability: "needs_setup" as const, reading: null, reason: "missing_permission" as const } : row));
    const read = { ...world, coverage };
    return statesOf({ vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules, registry: design.registry, world: expireCoverage(read, T + 3600), now: T + 3600 }, [], answering)
      .filter((state) => state.target === STORAGE || state.target === REALTIME).map((state) => [state.health, state.reason, state.summary.key]);
  };
  assert.deepEqual(states(false), [["unknown", "missing_permission", "summary.unavailable"], ["unknown", "missing_permission", "summary.unavailable"]]);
  assert.ok(states(true).every(([health]) => health === "ok"));
});

const SPAN = { from: T, stepSec: 60, steps: 60 };
/** The same requests every minute of an hour. */
const everyMinute = (...rows: Omit<GatewayRow, "step">[]): GatewayRow[] => Array.from({ length: SPAN.steps }, (_, step) => rows.map((row) => ({ step, ...row }))).flat();
function withCalls(functions: boolean, edge: boolean, rows: GatewayRow[], more: IngestItem[] = []): World {
  const lists = [...projects(T), deployment(T, functions), functionList(T, edge), usage(T)];
  const items = baseline(design.registry, T, false).filter((item) => item.type !== "topology");
  return addItems(EMPTY, [...items, ...lists, ...fromGatewayLog({ group: supabase, asOf: T + 3600, span: SPAN, rows, healthChecks: [], complete: true }), ...more]);
}
function withEdge(perMinute: number): World {
  const list = (value: number) => Array.from({ length: SPAN.steps }, () => value);
  const rows = design.registry.items.map((item) => item.id).includes("SB-6") ? baseline(design.registry, T, false).flatMap((item): IngestItem[] => (item.type === "coverage" && item.itemId === "SB-6" ? [{ ...item, capability: "on", reading: "ok", reason: null }] : [])) : [];
  return withCalls(false, true, [], [...rows, ...fromFunctionStats(supabase, T + 3600, SPAN, [
    { requests: list(perMinute), serverErrors: list(0), clientErrors: list(0), averageMs: list(100) }, { requests: list(perMinute * 3), serverErrors: list(0), clientErrors: list(0), averageMs: list(300) },
  ])]);
}
const API_CALL = { place: "supabase.data_api" as const };

test("the number of unlabelled requests goes to the one kind there is, and to nobody if there are two", () => {
  const rows = everyMinute({ ...API_CALL, caller: "browser", requests: 4 }, { ...API_CALL, caller: "unknown", requests: 6 });
  const one = flow(flowsOf(withCalls(true, false, rows)), FUNCTIONS, API);
  assert.deepEqual([one.perMinute, one.basis], [6, "estimated"]);
  const both = flowsOf(withCalls(true, true, rows));
  assert.deepEqual([flow(both, FUNCTIONS, API), flow(both, EDGE, API)].map((one) => [one.perMinute, one.basis]), [[null, "unknown"], [null, "unknown"]]);
  assert.equal(flow(both, CLIENT, API).perMinute, 4);
  const none = withCalls(false, false, rows);
  assert.equal(flow(flowsOf(none), API, DATABASE).perMinute, 10, "the number stays at the place");
});

test("a recognised road stays seen when unlabelled requests are added to it, but its number is an estimate", () => {
  const world = withCalls(true, false, everyMinute({ ...API_CALL, caller: "server_page", requests: 3 }, { ...API_CALL, caller: "unknown", requests: 2 }));
  const found = flow(flowsOf(world), FUNCTIONS, API);
  assert.deepEqual([road(world.topology, FUNCTIONS, API)?.evidence, found.perMinute, found.basis], ["observed", 5, "estimated"]);
});

// ── 6. Seen or guessed ──────────────────────────────────────────────

test("a road that is always so by how the platform is built is not a guess", () => {
  const map = mapFrom(readAll(true, true, [["browser", "supabase.data_api"], ["browser", "supabase.auth"], ["browser", "supabase.storage"], ["browser", "supabase.realtime"]]));
  const evidence = (from: string, to: string) => road(map, from, to)?.evidence;
  assert.deepEqual([API, AUTH, STORAGE, REALTIME].map((from) => evidence(from, DATABASE)), ["observed", "observed", "observed", "assumed"]);
  assert.deepEqual([evidence(CLIENT, SITE), evidence(SITE, FUNCTIONS), evidence(CLIENT, EDGE)], ["observed", "observed", "assumed"]);
});

test("a caller without a label is not put down to a place that may not exist", () => {
  const rows = everyMinute({ ...API_CALL, caller: "browser", requests: 4 }, { ...API_CALL, caller: "unknown", requests: 6, serverErrors: 3 });
  const without = (world: World, collector: string): World => {
    const memory = { ...world.memory, [SUPABASE]: { ...world.memory[SUPABASE]!, reads: Object.fromEntries(Object.entries(world.memory[SUPABASE]!.reads).filter(([id]) => id !== collector)) } };
    return { ...world, memory, topology: mapOf(memory) };
  };
  const onlyMaybe = without(withCalls(false, false, rows), "supabase.functions");
  assert.deepEqual([presence(onlyMaybe.topology, EDGE), road(onlyMaybe.topology, EDGE, API)?.evidence], ["unknown", "assumed"]);
  const guessed = flow(flowsOf(onlyMaybe), EDGE, API);
  assert.deepEqual([guessed.perMinute, guessed.errorRatio, guessed.failing, guessed.basis], [null, null, false, "unknown"]);
  const oneMaybe = without(withCalls(true, false, rows), "supabase.functions");
  assert.equal(flow(flowsOf(oneMaybe), FUNCTIONS, API).perMinute, null, "they may have come from Edge Functions");
});

// Two projects of one provider.
const second = { id: "vercel@r9", provider: "vercel" } as const;

test("the number of a site's visitors is never another project's", () => {
  const busy = http("functions@r9", 0, 60, traffic(1200, { ratio: 0.5, from: 0 }));
  const world = withCalls(false, false, [], [listed("vercel.projects", second, T, []), listed("vercel.deployment_detail", second, T, ["vercel.functions"]), ...busy]);
  const flows = flowsOf(world);
  assert.deepEqual([flow(flows, CLIENT, SITE).perMinute, flow(flows, CLIENT, SITE).failing], [null, false]);
  assert.equal(flow(flows, CLIENT, "site@r9").perMinute, 20);
});

test("two projects with functions: the log does not say which of them asked", () => {
  const rows = everyMinute({ ...API_CALL, caller: "server_page", requests: 10 });
  const world = withCalls(true, false, rows, [listed("vercel.projects", second, T, []), listed("vercel.deployment_detail", second, T, ["vercel.functions"])]);
  for (const from of [FUNCTIONS, "functions@r9"]) assert.deepEqual([road(world.topology, from, API)?.evidence, flow(flowsOf(world), from, API).perMinute], ["assumed", null], from);
  assert.equal(flow(flowsOf(world), API, DATABASE).perMinute, 10);
});

test("a road to a place that may not exist is a guess", () => {
  const map = mapFrom([...projects(T), usage(T), logs(T)]);
  assert.deepEqual([road(map, SITE, FUNCTIONS)?.evidence, road(map, CLIENT, EDGE)?.evidence], ["assumed", "assumed"]);
});

// ── 7. Unknown is not zero ──────────────────────────────────────────

test("nobody came is zero, and can't tell is empty", () => {
  const rows = [{ step: 0, ...API_CALL, caller: "browser" as const, requests: 5 }];
  const silent = flow(flowsOf(withCalls(false, false, rows)), CLIENT, API);
  assert.deepEqual([silent.perMinute, silent.errorRatio, silent.latencyMs], [0, null, null]);
  // Only the totals are known: how many came is told at the place, who came is not.
  const totals = [count("http.requests", API, 0, Array(60).fill(8)), count("http.server_errors", API, 0, Array(60).fill(0))];
  const world = addItems(EMPTY, [...baseline(design.registry, T, false), ...totals]);
  assert.equal(flow(flowsOf(world), CLIENT, API).perMinute, null);
  assert.equal(flow(flowsOf(world), API, DATABASE).perMinute, 8);
});

// ── 8. First and last seen ──────────────────────────────────────────

test("places and roads remember when they were first and last seen", () => {
  const map = mapFrom([...projects(T), usage(T, []), logs(T, [["browser", "supabase.auth"]]), logs(T + 600, [["browser", "supabase.auth"]]), logs(T - 600, [["phone", "supabase.auth"]])]);
  const login = map.nodes.find((node) => node.id === AUTH)!;
  assert.deepEqual([login.firstSeenAt, login.lastSeenAt], [at(T - 660), at(T + 540)]);
  const seen = road(map, CLIENT, AUTH)!;
  assert.deepEqual([seen.firstSeenAt, seen.lastSeenAt], [at(T - 660), at(T + 540)]);
  assert.equal(road(map, AUTH, DATABASE)!.firstSeenAt, undefined, "nobody saw it in a log");
});

test("the first look-back brings no news, whatever comes first", () => {
  const read = [...projects(T), deployment(T, true), functionList(T, true), usage(T, ["supabase.auth"]), logs(T, [["browser", "supabase.data_api"], ["browser", "supabase.auth"]])];
  for (let seed = 1; seed <= 20; seed += 1) assert.deepEqual(eventsOf(shuffled(read, seed).map((one) => [one])), [], `seed ${seed}`);
});

test("the first request after that is news, once", () => {
  const known = [...projects(T), functionList(T, false), usage(T), logs(T)];
  const later = [[logs(T + 600, [["browser", "supabase.realtime"]])], [logs(T + 660, [["browser", "supabase.realtime"]])]];
  assert.deepEqual(eventsOf([known, ...later]), [["event.place.first_seen", REALTIME, at(T + 540)]]);
  assert.deepEqual(eventsOf([known, [functionList(T + 600, true)]]), [["event.place.added", EDGE, at(T + 600)]], "a list tells of a place, not of a request");
});

test("a count that is a little newer than the log does not bring a guessed road", () => {
  const read = [...projects(T), functionList(T, false), usage(T), logs(T)];
  assert.equal(road(mapFrom([...read, usage(T + 600, ["supabase.realtime"])]), CLIENT, REALTIME), undefined);
  assert.equal(road(mapFrom([...read, usage(T + 7200, ["supabase.realtime"])]), CLIENT, REALTIME)?.evidence, "assumed", "the log has been missing for two hours");
});

test("an old part of the look-back that comes late is not news", () => {
  const known = [...projects(T), functionList(T, false), usage(T), logs(T)];
  const old = seenMessage("supabase.logs.edge", supabase, T, false, [], [{ caller: "browser", to: "supabase.realtime", firstSeenAt: at(T - 660), lastSeenAt: at(T - 660) }]);
  assert.deepEqual(eventsOf([known, [old]]), []);
  assert.equal(eventsOf([known, [logs(T + 30, [["browser", "supabase.realtime"]])]]).length, 1, "a line the log wrote a little late is");
});

test("a guessed road is withdrawn when the logs answer, a seen one is not", () => {
  const before = [...projects(T), deployment(T, true), usage(T, ["supabase.data_api"])];
  assert.equal(road(mapFrom(before), CLIENT, API)?.evidence, "assumed");
  assert.equal(road(mapFrom([...before, logs(T + 60, [["server_page", "supabase.data_api"]])]), CLIENT, API), undefined);
  const seen = mapFrom([...before, logs(T + 60, [["browser", "supabase.data_api"]]), logs(T + 120, [["server_page", "supabase.data_api"]])]);
  assert.equal(road(seen, CLIENT, API)?.evidence, "observed");
});

// ── 9. A road shows only its own values ─────────────────────────────

const FAILING = everyMinute({ ...API_CALL, caller: "browser", requests: 10, serverErrors: 5, p95Ms: 200 }, { ...API_CALL, caller: "server_page", requests: 40, p95Ms: 100 });

test("a road into the database never shows the failures or the time of the place in front", () => {
  const flows = flowsOf(withCalls(true, false, FAILING));
  const { perMinute, errorRatio, latencyMs, failing, slow, basis } = flow(flows, API, DATABASE);
  assert.deepEqual([perMinute, errorRatio, latencyMs, failing, slow, basis], [50, null, null, false, false, "estimated"]);
  const files = withCalls(false, false, everyMinute({ place: "supabase.storage", caller: "browser", requests: 9 }, { place: "supabase.realtime", caller: "browser", requests: 2 }));
  assert.deepEqual([flow(flowsOf(files), STORAGE, DATABASE), flow(flowsOf(files), REALTIME, DATABASE)].map((one) => [one.perMinute, one.basis]), [[null, "unknown"], [null, "unknown"]]);
});

test("each road has the failures and the time of its own callers", () => {
  const flows = flowsOf(withCalls(true, false, FAILING));
  const [users, server] = [flow(flows, CLIENT, API), flow(flows, FUNCTIONS, API)];
  assert.deepEqual([users.perMinute, users.errorRatio, users.latencyMs, users.failing], [10, 0.5, 200, true]);
  assert.deepEqual([server.perMinute, server.errorRatio, server.latencyMs, server.failing], [40, 0, 100, false]);
});

test("without its own time a road takes the time of the place", () => {
  const time: MetricSeries = { type: "metric", metric: "http.latency_ms", target: API, dims: { stat: "p95" }, start: stamp(1), stepSec: 60, values: Array(60).fill(170), quality: "measured" };
  assert.equal(flow(flowsOf(withCalls(false, false, everyMinute({ ...API_CALL, caller: "browser", requests: 5 }), [time])), CLIENT, API).latencyMs, 170);
});

const gauge = (target: string, value: number, dims: Record<string, string> = { stat: "p95" }): MetricSeries =>
  ({ type: "metric", metric: "http.latency_ms", target, dims, start: stamp(1), stepSec: 60, values: Array(60).fill(value), quality: "measured" });

test("a road whose own time is not known shows none, even if the place has one", () => {
  const world = worldOf({ from: -240, to: 60, functions: traffic(720), more: [gauge(FUNCTIONS, 300)] });
  assert.equal(flow(flowsOf(world), SITE, FUNCTIONS).latencyMs, null);
});

test("a road nobody used has no time, even if one was read", () => {
  const world = withCalls(false, false, [{ step: 0, ...API_CALL, caller: "browser", requests: 5 }], [gauge(API, 170)]);
  assert.deepEqual([flow(flowsOf(world), CLIENT, API).perMinute, flow(flowsOf(world), CLIENT, API).latencyMs], [0, null]);
});

test("the time of browsers and phones together is weighted by their requests", () => {
  const world = withCalls(false, false, everyMinute({ ...API_CALL, caller: "browser", requests: 9, p95Ms: 100 }, { ...API_CALL, caller: "phone", requests: 1, p95Ms: 600 }));
  assert.equal(flow(flowsOf(world), CLIENT, API).latencyMs, 150);
});

test("a road is not called slow because of another caller", () => {
  // The place has a usual time. The callers have none yet.
  const cells = 9 * 48;
  const past = (metric: string, value: number, dims?: Record<string, string>): MetricSeries => ({ type: "metric", metric, target: API, ...(dims ? { dims } : {}), start: at(T - cells * 1800), stepSec: 1800, values: Array(cells).fill(value), quality: "measured" });
  const world = withCalls(true, false, everyMinute({ ...API_CALL, caller: "browser", requests: 10, p95Ms: 100 }, { ...API_CALL, caller: "server_page", requests: 10, p95Ms: 1900 }), [past("http.latency_ms", 140, { stat: "p95" })]);
  const told: TargetState[] = [{ target: API, health: "warning", verdict: "firing", reason: null, confidence: "confirmed", summary: { key: "rule.sb-4.slow.title" }, findingIds: [`sb-4.slow|${API}`] }];
  const users = flow(flowsOf(world, 60, told), CLIENT, API);
  assert.deepEqual([users.latencyMs, users.slow], [100, false]);
  const learned = addItems(world, [past("http.latency_ms", 150, { stat: "p95", caller: "server_page" })]);
  const slowRoads = (states: TargetState[]) => [FUNCTIONS, CLIENT].map((from) => flow(flowsOf(learned, 60, states), from, API).slow);
  assert.deepEqual(slowRoads(told), [true, false], "each road by its own usual");
  assert.deepEqual(slowRoads([]), [false, false], "no problem says so");
});

test("failures of one kind of caller are not lost among the others", () => {
  // One of five requests from browsers fails. Among all requests that is one in a hundred.
  const of = (metric: string, value: (minute: number) => number, caller?: Caller) => count(metric, API, -240, Array.from({ length: 300 }, (_, i) => value(i - 240)), caller && { caller });
  const errors = (minute: number) => (minute % 4 === 0 ? 1 : 0);
  const base = worldOf(healthy);
  const world = addItems({ ...base, series: base.series.filter((one) => one.target !== API || !one.metric.startsWith("http.")) }, [
    of("http.requests", () => 20), of("http.requests", () => 1, "browser"), of("http.requests", () => 19, "server_page"), of("http.client_errors", () => 0),
    of("http.server_errors", errors), of("http.server_errors", errors, "browser"), of("http.rate_limited", () => 0),
  ]);
  const { moments } = play(world, 30, 59);
  const last = moments.at(-1)!;
  assert.equal(last.states.find((state) => state.target === API)!.summary.key, "summary.failed");
  assert.deepEqual([last.tone, last.headlineKey], ["change", "headline.some_failing"]);
});

test("users to the site: the number is borrowed, a share is never told, but some may fail", () => {
  const world = worldOf({ from: -240, to: 60, functions: traffic(720, { ratio: 0.5 }) });
  const visits = flow(flowsOf(world), CLIENT, SITE);
  assert.deepEqual([visits.perMinute, visits.errorRatio, visits.failing, visits.basis], [12, null, true, "estimated"]);
  assert.equal(flow(flowsOf(worldOf({ from: -240, to: 60, functions: traffic(720) })), CLIENT, SITE).failing, false);
  const without = withCalls(false, false, []);
  assert.deepEqual([flow(flowsOf(without), CLIENT, SITE).perMinute, road(without.topology, CLIENT, SITE)?.evidence], [null, "observed"]);
});

test("a timeout is a failure with its own share, not a slow answer", () => {
  const base = worldOf({ from: -240, to: 60, functions: traffic(600, { ratio: 0.2 }) });
  const timeouts = count("http.timeouts", FUNCTIONS, -240, Array(300).fill(1));
  const found = flow(flowsOf(addItems(base, [timeouts])), SITE, FUNCTIONS);
  assert.deepEqual([found.slow, found.failing, found.errorRatio, found.timeoutRatio], [false, true, 0.2, 0.1]);
});

// ── 10. Refused requests ────────────────────────────────────────────

test("refused requests are told as refused, and never as failures on the road", () => {
  const refusing = (minute: number) => ({ requests: 10, errors: 0, clientErrors: minute >= 0 ? 4 : 0 });
  const world = worldOf({ from: -240, to: 60, api: refusing });
  const { moments } = play(world, 0, 60);
  const last = moments.at(-1)!;
  const { summary } = last.states.find((state) => state.target === API)!;
  assert.deepEqual([summary.key, summary.params?.["refused"]?.value], ["summary.refused", 240]);
  assert.equal(last.headlineKey, "headline.some_refused");
  const users = flow(flowsOf(world), CLIENT, API);
  assert.deepEqual([users.errorRatio, users.failing], [0, false]);
});

test("a failure of the server is told before refusals", () => {
  const both = () => ({ requests: 10, errors: 3, clientErrors: 4 });
  const base = worldOf(healthy);
  const world = addItems({ ...base, series: base.series.filter((one) => one.target !== STORAGE) }, http(STORAGE, -240, 60, both));
  const last = play(world, 0, 10).moments.at(-1)!;
  const { summary } = last.states.find((state) => state.target === STORAGE)!;
  assert.deepEqual([summary.key, summary.params?.["failed"]?.value], ["summary.failed", 180]);
});

test("failures earlier in the hour are told before the refusals of the last minutes", () => {
  const load = (minute: number) => ({ requests: 10, errors: minute >= 0 && minute < 30 ? 5 : 0, clientErrors: minute >= 50 ? 5 : 0 });
  const base = worldOf(healthy);
  const world = addItems({ ...base, series: base.series.filter((one) => one.target !== STORAGE) }, http(STORAGE, -240, 60, load));
  const last = play(world, 59, 60).moments.at(-1)!;
  assert.equal(last.states.find((state) => state.target === STORAGE)!.summary.key, "summary.failed");
});

// ── 11. Realtime ────────────────────────────────────────────────────

test("realtime is one lasting line without a number, and may fail", () => {
  const line = (serverErrors: number) => flow(flowsOf(withCalls(false, false, everyMinute({ place: "supabase.realtime", caller: "browser", requests: 4, serverErrors }))), CLIENT, REALTIME);
  assert.deepEqual([line(0).lasting, line(0).perMinute, line(0).errorRatio, line(0).failing, line(0).basis], [true, null, null, false, "measured"]);
  assert.deepEqual([line(4).failing, line(4).errorRatio], [true, null]);
  const { sql } = design.collectors.find((one) => one.id === ROADS.callsFrom)!.request as { sql: string };
  assert.ok(sql.includes("'/realtime/v1/websocket'), 'realtime'") && !sql.includes("'/realtime/v1')"), "only the opening of a line counts");
});

// ── 12. Users to Edge Functions ─────────────────────────────────────

test("all Edge Functions are added up, and the time is weighted by requests", () => {
  const found = flow(flowsOf(withEdge(1)), CLIENT, EDGE);
  assert.deepEqual([found.perMinute, found.latencyMs, found.basis, found.windowSec], [4, 250, "estimated", 300]);
});

test("a road says how long its value really is", () => {
  const hours = { from: T - 3 * 3600, stepSec: 3600, steps: 4 };
  const stats = fromFunctionStats(supabase, T + 3600, hours, [{ requests: [60, 60, 60, 120], serverErrors: [0, 0, 0, 30], clientErrors: [0, 0, 0, 0], averageMs: [100, 100, 100, 100] }]);
  const base = withEdge(0);
  const world = { ...addItems({ ...base, series: base.series.filter((one) => one.target !== EDGE) }, stats) };
  const found = flow(flowsOf(world), CLIENT, EDGE);
  assert.deepEqual([found.perMinute, found.windowSec, found.errorRatio, found.failing], [2, 3600, 0.25, true]);
});

// ── 13. Direct connections ──────────────────────────────────────────

test("a direct road to the database is never drawn, and the cards say so", () => {
  const { steps } = readJson<DemoScenario>("fixtures/map/all-places.json");
  const [{ edges, details }] = replay(steps, design) as [Expected];
  for (const from of [FUNCTIONS, EDGE, CLIENT, SITE]) assert.ok(!edges.some((edge) => edge.id === `${from}>${DATABASE}`), from);
  const saysSo = details.filter((one) => one.notes?.some((note) => note.key === "note.direct_database")).map((one) => one.target);
  assert.deepEqual(saysSo.toSorted(), [DATABASE, EDGE, FUNCTIONS].toSorted());
});

// ── 14. The app's own checks ────────────────────────────────────────

const check = (time: number, answer: HealthCheck["answer"] = "ok"): HealthCheck => ({ at: time, answer });
const checks = [check(T + 30), check(T + 330)];
const FEW = { from: T, stepSec: 60, steps: 10 };
const valuesOf = (items: IngestItem[], metric: string, target: string): (number | null)[] | undefined =>
  items.find((item): item is MetricSeries => item.type === "metric" && item.metric === metric && item.target === target && !item.dims)?.values;
const placesOf = (items: IngestItem[]): NodeKind[] => items.flatMap((item) => (item.type === "topology" ? [...item.places.map((one) => one.kind), ...item.calls.map((one) => one.to)] : []));

test("the app's own health checks are taken out, kept apart, and do not make login used", () => {
  const rows: GatewayRow[] = [{ step: 0, place: "supabase.auth", caller: "unknown", requests: 1 }, { step: 5, place: "supabase.auth", caller: "unknown", requests: 1 }];
  const own = fromGatewayLog({ group: supabase, asOf: T + 600, span: FEW, rows, healthChecks: checks, complete: true });
  assert.deepEqual(placesOf(own), []);
  assert.deepEqual([valuesOf(own, "http.requests", AUTH), valuesOf(own, "http.own_checks", AUTH)], [[0, 0, 0, 0, 0, 0, 0, 0, 0, 0], [1, 0, 0, 0, 0, 1, 0, 0, 0, 0]]);
  const real = fromGatewayLog({ group: supabase, asOf: T + 600, span: FEW, rows: [...rows, { step: 5, place: "supabase.auth", caller: "browser", requests: 1 }], healthChecks: checks, complete: true });
  assert.deepEqual(valuesOf(real, "http.requests", AUTH), [0, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
  assert.ok(placesOf(real).includes("supabase.auth"));
});

test("a check near the edge of a minute is found in the minute next to it", () => {
  const counted = (step: number, time: number) => fromGatewayLog({ group: supabase, asOf: T + 600, span: FEW, rows: [{ step, place: "supabase.auth", caller: "unknown", requests: 1 }], healthChecks: [check(time)], complete: true });
  assert.deepEqual(placesOf(counted(1, T + 59)), [], "the next one");
  assert.deepEqual(placesOf(counted(0, T + 61)), [], "the one before");
  assert.deepEqual(placesOf(counted(5, T + 59)), ["supabase.auth", "supabase.auth"], "but not any other");
  // lib/clock.ts takes a clock that is off by up to two minutes for right.
  for (const off of [90, -90, TOLERATED_SEC, -TOLERATED_SEC]) assert.deepEqual(placesOf(counted(4, T + 270 + off)), [], `a clock that is ${off} s off`);
});

test("a check takes nothing out of the other minutes", () => {
  const rows = [0, 3, 8].map((step): GatewayRow => ({ step, place: "supabase.auth", caller: "unknown", requests: 2 }));
  const items = fromGatewayLog({ group: supabase, asOf: T + 600, span: FEW, rows, healthChecks: [check(T + 30)], complete: true });
  assert.deepEqual(valuesOf(items, "http.requests", AUTH), [1, 0, 0, 2, 0, 0, 0, 0, 2, 0]);
});

test("a check that failed does not look like a user whose request failed", () => {
  const of = (rows: GatewayRow[], healthChecks: HealthCheck[]) => {
    const items = fromGatewayLog({ group: supabase, asOf: T + 600, span: FEW, rows, healthChecks, complete: true });
    return ["http.requests", "http.server_errors", "http.client_errors", "http.latency_ms"].map((metric) => items.find((item): item is MetricSeries => item.type === "metric" && item.metric === metric && item.target === AUTH && !item.dims?.["caller"])?.values[0]);
  };
  const row = { step: 0, place: "supabase.auth", caller: "unknown" } as const;
  assert.deepEqual(of([{ ...row, requests: 4, serverErrors: 3 }], [10, 20, 30].map((second) => check(T + second, "failed"))), [1, 0, 0, undefined]);
  assert.deepEqual(of([{ ...row, requests: 2, clientErrors: 1 }], [check(T + 30, "refused")]), [1, 0, 0, undefined]);
  assert.deepEqual(of([{ ...row, requests: 2, serverErrors: 1 }], [check(T + 30)]), [1, 1, 0, undefined], "a user's failure stays");
  assert.deepEqual(of([{ ...row, requests: 1, serverErrors: 1, p95Ms: 900 }], [check(T + 30)]), [0, 0, 0, undefined], "never more failures than requests, and no time of a check");
});

test("a failure stays with the users unless the request it belongs to was the app's own", () => {
  const of = (rows: GatewayRow[], healthChecks: HealthCheck[]) => {
    const items = fromGatewayLog({ group: supabase, asOf: T + 600, span: FEW, rows, healthChecks, complete: true });
    return ["http.requests", "http.server_errors", "http.client_errors"].map((metric) => valuesOf(items, metric, AUTH)!.slice(0, 2));
  };
  const row = { place: "supabase.auth", caller: "unknown", requests: 1 } as const;
  for (const answer of ["failed", "none"] as const) assert.deepEqual(of([{ ...row, step: 0 }, { ...row, step: 1, serverErrors: 1 }], [check(T + 30, answer)]), [[0, 1], [0, 1], [0, 0]], answer);
  assert.deepEqual(of([{ ...row, step: 0 }, { ...row, step: 1, clientErrors: 1 }], [check(T + 30, "refused")]), [[0, 1], [0, 0], [0, 1]]);
  assert.deepEqual(of([{ ...row, step: 0, requests: 2, serverErrors: 1 }], [check(T + 30, "none")]), [[1, 0], [1, 0], [0, 0]], "the app gave up: nobody knows whose failure it was");
});

test("a user who fails every other minute is seen beside a check a minute that got no answer", () => {
  const fails = Array.from({ length: SPAN.steps }, (_, step): GatewayRow => (step % 2 ? { step, place: "supabase.auth", caller: "unknown", requests: 2, serverErrors: 1 } : { step, place: "supabase.auth", caller: "unknown", requests: 1 }));
  const items = fromGatewayLog({ group: supabase, asOf: T + 3600, span: SPAN, rows: fails, healthChecks: Array.from({ length: SPAN.steps }, (_, step) => check(T + step * 60 + 30, "none")), complete: true });
  const total = (metric: string) => valuesOf(items, metric, AUTH)!.reduce<number>((sum, one) => sum + (one ?? 0), 0);
  assert.deepEqual([total("http.requests"), total("http.server_errors")], [30, 30]);
});

test("requests over the limit are counted for the rule that watches them", () => {
  const items = fromGatewayLog({ group: supabase, asOf: T + 600, span: FEW, rows: [{ step: 2, ...API_CALL, caller: "browser", requests: 9, clientErrors: 7, rateLimited: 6 }], healthChecks: [], complete: true });
  assert.deepEqual(valuesOf(items, "http.rate_limited", API), [0, 0, 6, 0, 0, 0, 0, 0, 0, 0]);
  assert.deepEqual(valuesOf(items, "http.rate_limited", AUTH), Array(10).fill(0), "none is a number too");
});

test("the counts of the last minutes are not a whole look-back", () => {
  const complete = (collector: "supabase.usage_recent" | "supabase.usage_daily") =>
    (fromUsage(collector, { group: supabase, asOf: T + 600, span: FEW, rows: {}, healthChecks: [], complete: true })[0] as TopologyUpdate).complete;
  assert.deepEqual([complete("supabase.usage_recent"), complete("supabase.usage_daily")], [false, true]);
});

test("in the usage totals a check adds one login and one Data API request, and nothing goes below zero", () => {
  const list = (first: number, sixth: number) => [first, 0, 0, 0, 0, sixth, 0, 0, 0, 0];
  const items = fromUsage("supabase.usage_recent", { group: supabase, asOf: T + 600, span: FEW, rows: { "supabase.auth": list(1, 1), "supabase.data_api": list(3, 0), "supabase.storage": list(1, 0) }, healthChecks: checks, complete: true });
  assert.deepEqual([AUTH, API, STORAGE].map((id) => valuesOf(items, "http.requests", id)), [list(0, 0), list(2, 0), list(1, 0)]);
  assert.deepEqual(placesOf(items).toSorted(), ["supabase.data_api", "supabase.storage"]);
  const day = { from: T - 6 * 3600, stepSec: DAY, steps: 1 };
  const week = fromUsage("supabase.usage_daily", { group: supabase, asOf: T, span: day, rows: { "supabase.auth": [1] }, healthChecks: [check(T - 60)], complete: true });
  assert.deepEqual([placesOf(week), week.find((item) => item.type === "topology")!.complete], [[], true]);
});

test("a day's total does not claim that a request came at midnight", () => {
  const today = Math.floor(T / DAY) * DAY;
  const items = fromUsage("supabase.usage_daily", { group: supabase, asOf: T, span: { from: today - DAY, stepSec: DAY, steps: 2 }, rows: { "supabase.auth": [0, 5] }, healthChecks: [], complete: true });
  assert.equal((items[0] as TopologyUpdate).places[0]!.firstSeenAt, at(T));
  const yesterday = fromUsage("supabase.usage_daily", { group: supabase, asOf: T, span: { from: today - DAY, stepSec: DAY, steps: 2 }, rows: { "supabase.auth": [5, 0] }, healthChecks: [], complete: true });
  assert.equal((yesterday[0] as TopologyUpdate).places[0]!.firstSeenAt, at(T), "nor at the midnight after");
});

// ── 15. First seconds ───────────────────────────────────────────────

test("while the logs can't be read, a place in use has a guessed road from the users without a number", () => {
  const world = addItems(EMPTY, [...baseline(design.registry, T, false).filter((item) => item.type !== "topology"), ...projects(T), deployment(T, true), functionList(T, false),
    ...fromUsage("supabase.usage_recent", { group: supabase, asOf: T + 3600, span: SPAN, rows: { "supabase.data_api": Array(60).fill(6) }, healthChecks: [], complete: true })]);
  assert.deepEqual([presence(world.topology, API), road(world.topology, CLIENT, API)?.evidence, flow(flowsOf(world), CLIENT, API).perMinute], ["present", "assumed", null]);
  assert.equal(road(world.topology, CLIENT, REALTIME), undefined, "not to a place nobody knows about");
  assert.equal(flow(flowsOf(world), API, DATABASE).perMinute, 6, "the total is there at once");
});

// ── 16. Sites without a domain ──────────────────────────────────────

test("a site without a domain stays on the map", () => {
  const map = mapFrom([projects(T)[0]!]);
  assert.deepEqual([presence(map, SITE), road(map, CLIENT, SITE)?.evidence], ["present", "observed"]);
  const base = worldOf({ from: -240, to: 60 });
  const checked = (capability: "on" | "not_applicable") => {
    const coverage = base.coverage.map((row) => (row.itemId === "IN-1" ? { ...row, capability, reading: capability === "on" ? "unavailable" as const : null, reason: capability === "on" ? "timeout" as const : "no_domain" as const } : row));
    return play({ ...base, coverage }, 0, 3).moments.at(-1)!.states.find((state) => state.target === SITE)!;
  };
  assert.deepEqual([checked("on").verdict, checked("on").health], ["unavailable", "unknown"]);
  assert.deepEqual([checked("not_applicable").verdict, checked("not_applicable").health], ["not_applicable", "ok"]);
});

// ── What the home says about a place nobody could find out about ────

function homeOf(world: World, dayStart?: number) {
  const { moments, state } = play(world, 0, 60);
  const { findings } = moments.at(-1)!;
  const input = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules, registry: design.registry, world: expireCoverage(world, timeOf(60)), now: timeOf(60), ...(dayStart === undefined ? {} : { dayStart }) };
  const states = statesOf(input, findings, state);
  return { headline: headlineOf(input, findings, states), states, flows: flowsOf(world) };
}

test("places nobody could find out about are counted in the headline and never called fine", () => {
  const base = worldOf(healthy);
  const memory: MapMemory = Object.fromEntries(Object.entries(base.memory).map(([id, group]) => [id, { ...group, reads: {} }]));
  const world = { ...base, memory, topology: mapOf(memory) };
  const { headline, states, flows } = homeOf(world);
  assert.deepEqual([headline.tone, headline.message.key, headline.detail?.key], ["unknown", "headline.partly_fine", "headline.partly_unread_more"]);
  assert.deepEqual([headline.detail!.params!["node"]!.value, headline.detail!.params!["count"]!.value], [REALTIME, 1]);
  const unknown = states.filter((state) => state.summary.key === "summary.place_unknown");
  assert.deepEqual(unknown.map((state) => [state.target, state.health, state.verdict]), [[REALTIME, "unknown", "unavailable"], [EDGE, "unknown", "unavailable"]]);
  assert.deepEqual([falselyFine(states), oldFlows(flows, states)], [[], []]);
  assert.deepEqual(falselyFine([{ ...unknown[0]!, health: "ok" }]).length, 1);
  assert.equal(states.find((state) => state.target === SUPABASE)!.summary.params!["count"]!.value, 4, "a project counts only the places that are there");
  assert.equal(homeOf(base).headline.tone, "calm");
});

test("a failure that can be seen is told before a place nobody could find out about", () => {
  const base = worldOf({ ...healthy, more: http(STORAGE, -240, 60, traffic(720, { ratio: 0.5 })) });
  const memory: MapMemory = Object.fromEntries(Object.entries(base.memory).map(([id, group]) => [id, { ...group, reads: {} }]));
  assert.equal(homeOf({ ...base, memory, topology: mapOf(memory) }).headline.detail?.key, "headline.failing_where");
});

test("a new place says today when its first request came, and only today", () => {
  const first = logs(T + 120, [["browser", "supabase.realtime"]]);
  const world = addItems(worldOf(healthy), [first, ...http(REALTIME, 0, 60, traffic(60)), count("service.healthy", REALTIME, 0, Array.from({ length: 60 }, () => 1))]);
  const summary = (dayStart?: number) => homeOf(world, dayStart).states.find((state) => state.target === REALTIME)!.summary;
  assert.deepEqual(summary(T - 3600), { key: "summary.first_request", params: { time: { type: "time", value: at(T + 60) } } });
  assert.equal(summary(T + 1800).key, "summary.few");
  assert.equal(summary().key, "summary.few");
});

// ── The table and the fixtures ──────────────────────────────────────

test("the table of places and roads is complete and agrees with the collectors", () => {
  assert.deepEqual(checkRoads(design), []);
  const { places, roads, callers } = design.roads;
  const broken = [
    { ...design.roads, places: places.slice(1) }, { ...design.roads, roads: [...roads, roads[0]!] }, { ...design.roads, callsFrom: "supabase.logs.auth" },
    { ...design.roads, callers: callers.map((one) => (one.caller === "phone" ? { ...one, labels: ["nobody"] } : one)) },
    { ...design.roads, roads: roads.map((one) => (one.to === "supabase.database" ? { ...one, failures: "counted" as const, source: "none" as const } : one)) },
  ];
  for (const table of broken) assert.notDeepEqual(checkRoads({ ...design, roads: table }), []);
  for (const lost of roads) assert.notDeepEqual(checkRoads({ ...design, roads: { ...design.roads, roads: roads.filter((one) => one !== lost) } }), [], `${lost.from}>${lost.to} is missing`);
});

test("there is a fixture for every kind of map", () => {
  const names = jsonFiles("fixtures/map").map((path) => path.split("/").at(-1)!.replace(".json", ""));
  assert.deepEqual(names, ["all-places", "edge-functions-never-called", "logs-unread", "places-unknown", "realtime-first-seen", "shop", "small-site", "supabase-only", "unlabelled-both-kinds", "unlabelled-no-functions", "unlabelled-one-kind", "vercel-only"]);
  // validate.ts compares their contents with the engine.
});
