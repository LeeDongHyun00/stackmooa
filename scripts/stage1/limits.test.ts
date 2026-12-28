// Right on the limits, with several projects, and with answers that come late: what a scene played minute by minute hardly ever meets.
// Every test here stands for a mistake that was built in on purpose and that no other test noticed.
//   node --test limits.test.ts

import assert from "node:assert/strict";
import { test } from "node:test";
import type { IngestItem } from "../../docs/stage1/contracts/ingest.ts";
import { fact, NODE, SUPABASE } from "./lib/demo-data.ts";
import { fold, visibleFindings, type EngineState } from "./lib/engine.ts";
import { besides } from "./lib/random-edges.ts";
import { collectedAt, deploy, design, FUNCTIONS, http, play, stamp, STORAGE, timeOf, traffic, worldOf, type Moment, type Row, type Traffic } from "./lib/scenes.ts";
import type { World } from "./lib/world.ts";

const steady = (more: IngestItem[] = []): World => worldOf({ from: -240, to: 120, functions: traffic(720), api: traffic(1080), auth: traffic(180), more });
/** There is no rule about the requests to storage. What the numbers show is said all the same. */
const storage = (load: Traffic): World => steady(http(STORAGE, -240, 120, load));

// ── What stands out ─────────────────────────────────────────────────

test("failures and refusals stand out from exactly these numbers on", () => {
  const FAILING = "headline.some_failing";
  const REFUSED = "headline.some_refused";
  const table: [requests: number, errors: number, clientErrors: number, said: string | null][] = [
    [100, 3, 0, FAILING], [100, 2, 0, null], [150, 3, 0, FAILING], [151, 3, 0, null], [10, 2, 0, FAILING], [11, 2, 0, null],
    [25, 0, 5, REFUSED], [26, 0, 5, null], [20, 0, 4, null], [30, 0, 6, REFUSED],
  ];
  for (const [requests, errors, clientErrors, said] of table) {
    const once: Traffic = (minute) => (minute === 0 ? { requests, errors, clientErrors } : { requests: 0, errors: 0 });
    const { headlineKey } = play(storage(once), 1, 3).moments.at(-1)!;
    assert.equal([FAILING, REFUSED].includes(headlineKey) ? headlineKey : null, said, `${requests} requests, ${errors} failed, ${clientErrors} refused`);
  }
});

const isTold = (moment: Moment): boolean => moment.headlineKey === "headline.some_failing";
/** One of 24 requests fails, too few for "nobody can judge this". */
const SOME: Traffic = (minute) => ({ requests: 12, errors: minute % 2 === 0 ? 1 : 0 });

test("without one failure among so many requests it is over, and not before", () => {
  const { moments } = play(storage((minute) => (minute < 0 ? SOME(minute) : { requests: 12, errors: 0 })), 0, 30);
  // In ten minutes five failures were to be expected. 2√5 fewer is less than one.
  assert.deepEqual(moments.filter(isTold).map((one) => one.minute), Array.from({ length: 9 }, (_, minute) => minute), "the last failure was two minutes before");
});

test("that nobody asks any more is no proof that it is over", () => {
  const { moments } = play(storage((minute) => ({ requests: minute >= -40 && minute < 0 ? 1 : 0, errors: [-8, -6, -4, -2].includes(minute) ? 1 : 0 })), 0, 30);
  assert.ok(moments.every(isTold), moments.map((one) => one.headlineKey).join());
});

test("where the numbers come late, the last minutes that were read count", () => {
  const lag = 3;
  const load: Traffic = (minute) => (minute >= 60 ? null : { requests: 40, errors: minute >= 56 ? 1 : 0 });
  assert.ok(isTold(play(storage(load), 0, 60 + lag).moments.at(-1)!), "4 of 200 failed in the last five minutes that are known, and too few in the five minutes before now");
});

test("where a value stands for a quarter of an hour, all of it is looked at", () => {
  const quarter = (metric: string, values: number[]): IngestItem => ({ type: "metric", metric, target: NODE.edgeFunctions, start: stamp(0), stepSec: 900, values, quality: "measured" });
  const asked: IngestItem = { type: "topology", collector: "supabase.logs.edge", group: { id: SUPABASE, provider: "supabase" }, asOf: stamp(0), complete: false, places: [],
    calls: [{ caller: "browser", to: "supabase.edge_functions", firstSeenAt: stamp(0), lastSeenAt: stamp(0) }] };
  const world = steady([asked, quarter("http.requests", [1000, 1000, 1000, 100]), quarter("http.server_errors", [0, 0, 0, 4]), quarter("http.client_errors", [0, 0, 0, 0])]);
  const moment = play(world, 0, 60, { rulesOff: ["a-10.failing-now"] }).moments.at(-1)!;
  assert.ok(isTold(moment), moment.headlineKey);
});

// ── Several projects ────────────────────────────────────────────────

const inSecond = (id: string): string => id.replace("@r1", "@s1").replace("@r2", "@s2");

test("what can't be read of one project says nothing about the other", () => {
  const half: World = { ...steady(), coverage: steady().coverage.map((row) => (row.itemId === "SB-4" ? { ...row, reading: "unavailable", reason: "provider_error" } : row)) };
  const { state } = play(besides(steady(), half), 0, 10);
  const verdictOf = (target: string) => state[`a-10.failing-now|${target}`]!.verdict;
  assert.deepEqual([verdictOf(NODE.api), verdictOf(inSecond(NODE.api))], ["clear", "unavailable"]);
});

test("a deployment of one project is not blamed for the failures of the other", () => {
  const failing = worldOf({ from: -240, to: 120, functions: traffic(720, { ratio: 0.5, from: 1 }), api: traffic(1080), auth: traffic(180) });
  const { state } = play(besides(steady([deploy(0)]), failing), 0, 20);
  assert.equal(state[`pc-7.deploy-regression|${inSecond(FUNCTIONS)}`]!.verdict, "not_applicable");
  assert.equal(state[`a-10.failing-now|${inSecond(FUNCTIONS)}`]!.finding?.status, "open");
});

// ── Right on the second ─────────────────────────────────────────────

test("an outage of a provider that ends now has ended", () => {
  const incident: IngestItem = { type: "event", kind: "provider.incident", id: "provider.incident:i1", sourceId: "i1", at: stamp(0), endAt: stamp(20), target: SUPABASE, itemId: "SB-7", severity: "warning",
    confidence: "confirmed", message: { key: "event.provider.incident", params: { node: { type: "node", value: SUPABASE } } } };
  const { state } = play(steady([incident]), 0, 22);
  assert.equal(state[`sb-7.provider-incident|${SUPABASE}`]!.clearSince, timeOf(20));
});

// ── Folded away ─────────────────────────────────────────────────────

const LATE = `pc-14.backup-late|${SUPABASE}`;
const FAILED = `pc-14.backup-failed|${SUPABASE}`;
const age = (from: number, hours: number[]): IngestItem => ({ type: "metric", metric: "backup.age_hours", target: SUPABASE, start: stamp(from), stepSec: 60, values: hours, quality: "measured" });
const BACKUPS = { rules: design.rules.filter((rule) => rule.id.startsWith("pc-14.backup")) };
const foldIn = (state: EngineState, id: string, minute: number): EngineState => fold(state, id, true, timeOf(minute));

test("what was folded away and ended comes back unfolded", () => {
  const world = steady([age(-60, Array.from({ length: 180 }, (_, i) => (i < 70 || i >= 80 ? 30 : 1)))]);
  const folded = foldIn(play(world, 0, 5, BACKUPS).state, LATE, 5);
  assert.notEqual(folded[LATE]!.finding!.foldedAt, null);
  const { state } = play(world, 6, 25, { ...BACKUPS, before: folded });
  const { status, reopened, foldedAt } = state[LATE]!.finding!;
  assert.deepEqual([status, reopened, foldedAt], ["open", 1, null]);
});

test("what is folded away hides no other problem", () => {
  const world = steady([age(-60, Array.from({ length: 180 }, () => 30)), fact("backup.last_status", SUPABASE, "failed", timeOf(-30))]);
  const { state, moments } = play(world, 0, 5, BACKUPS);
  assert.deepEqual(moments.at(-1)!.open, ["pc-14.backup-late"], "the late backup covers the failed one");
  const folded = play(world, 6, 6, { ...BACKUPS, before: foldIn(state, LATE, 5) });
  const engine = { vocabulary: design.vocabulary, texts: design.texts.ko, ...BACKUPS, world: collectedAt(world, 6) };
  assert.deepEqual(visibleFindings(engine, folded.state).map((one) => one.id).sort(), [FAILED, LATE]);
});

// ── "I have seen it" ────────────────────────────────────────────────

const NOW_FAILING = `a-10.failing-now|${FUNCTIONS}`;
const FAILING_ONLY = { rules: design.rules.filter((rule) => rule.id === "a-10.failing-now") };
const failing = (ratio: (minute: number) => number): World =>
  worldOf({ from: -240, to: 240, api: traffic(1080), auth: traffic(180), functions: (minute): Row => ({ requests: 100, errors: Math.round(100 * ratio(minute)) }) });
const answeredAt = (state: EngineState): Record<string, { at: string; severity: "warning"; measure: number }> => ({ [NOW_FAILING]: { at: stamp(20), severity: "warning", measure: state[NOW_FAILING]!.measure! } });

test("an answer stays while it got only a little worse", () => {
  const isKept = (after: number): boolean => {
    const world = failing((minute) => (minute < 21 ? 0.7 : after));
    const { state } = play(world, 0, 20, FAILING_ONLY);
    return NOW_FAILING in play(world, 21, 200, { ...FAILING_ONLY, before: state, acks: answeredAt(state) }).acks;
  };
  assert.deepEqual([isKept(0.87), isKept(0.95)], [true, false]);
});
