// What the home screen says and the data behind it: a verdict for every place that is watched, one number for each problem,
// the evidence of a calm hour and what can be said when only a part was read.
//   node --test home-data.test.ts

import assert from "node:assert/strict";
import { test } from "node:test";
import { fact, NODE, SUPABASE } from "./lib/demo-data.ts";
import { answers, count, DATA_API, DATABASE, design, http, play, stamp, STORAGE, timeOf, traffic, worldOf, type Moment, type Setup } from "./lib/scenes.ts";
import { addItems, type World } from "./lib/world.ts";

const REALTIME = NODE.realtime;
const steady = (setup: Partial<Setup> = {}): World => worldOf({ from: -240, to: 120, functions: traffic(720), api: traffic(1080), auth: traffic(180), ...setup });
const stateOf = (moment: Moment, target: string) => {
  const { summary, health, verdict, reason } = moment.states.find((one) => one.target === target)!;
  return [summary.key, health, verdict, reason];
};
const last = (world: World, to = 60): Moment => play(world, 0, to).moments.at(-1)!;

// ── Verdicts ────────────────────────────────────────────────────────

test("database, storage and realtime are fine when the health check says that they answer", () => {
  const seen = { type: "topology", collector: "supabase.logs.edge", group: { id: SUPABASE, provider: "supabase" }, asOf: stamp(1), complete: false, places: [],
    calls: [{ caller: "browser", to: "supabase.realtime", firstSeenAt: stamp(0), lastSeenAt: stamp(0) }] } as const;
  const world = addItems(steady(), [{ ...seen, places: [], calls: [...seen.calls] }, ...http(REALTIME, -60, 120, traffic(60)), count("service.healthy", REALTIME, -60, Array.from({ length: 180 }, () => 1))]);
  const moment = last(world);
  for (const target of [DATABASE, STORAGE, REALTIME]) assert.deepEqual(stateOf(moment, target).slice(1), ["ok", "clear", null], target);
  assert.equal(moment.headlineKey, "headline.calm");
});

test("they are not fine when the health check could not be read, and the headline says so", () => {
  const stops = 20;
  const moment = last(steady({ more: answers(-240, 120, (minute) => minute < stops) }));
  for (const target of [DATABASE, STORAGE]) assert.deepEqual(stateOf(moment, target).slice(1, 3), ["unknown", "unavailable"], target);
  assert.equal(moment.tone, "unknown");
  assert.deepEqual(stateOf(moment, DATA_API).slice(1), ["ok", "clear", null], "requests that succeed are the better evidence for the Data API");
});

test("one failed health check is no outage, two in a row are", () => {
  const down = (checks: number) => play(steady({ more: answers(-240, 120, undefined, (minute) => minute < 30 || minute >= 30 + checks * 5) }), 0, 60).moments;
  assert.ok(down(1).every((one) => one.open.length === 0));
  assert.ok(down(3).some((one) => one.open.includes("sb-1.service-down") && one.tone === "critical"));
});

test("a health check does not explain failed requests", () => {
  const failing = steady({ more: http(STORAGE, -240, 120, traffic(600, { ratio: 0.1, from: 0 })) });
  const [, health, verdict, reason] = stateOf(last(failing), STORAGE);
  assert.deepEqual([health, verdict, reason], ["unknown", "unavailable", "no_rule"]);
  assert.notEqual(last(failing).tone, "calm");
  const errors = steady({ more: [count("db.errors", DATABASE, -60, Array.from({ length: 180 }, () => 8))] });
  assert.deepEqual(stateOf(last(errors), DATABASE), ["summary.database_errors", "unknown", "unavailable", "no_rule"]);
});

test("that storage and the database answer does not make a service with few requests fine", () => {
  const few = worldOf({ from: -240, to: 120, functions: traffic(2), api: traffic(2), auth: traffic(1) });
  const moment = last(few);
  assert.deepEqual([stateOf(moment, STORAGE)[2], moment.headlineKey], ["clear", "headline.site_only"]);
});

test("a database that takes no writes is not only answering", () => {
  const moment = last(steady({ more: [fact("db.read_only", DATABASE, true, timeOf(0))] }));
  assert.equal(moment.tone, "critical");
});

test("every kind of place is judged by one rule at most, and only by a rule that watches it", () => {
  const decided = design.rules.flatMap((rule) => (rule.decides ?? []).map((kind) => [kind, rule.scope.kinds.includes(kind)] as const));
  assert.equal(new Set(decided.map(([kind]) => kind)).size, decided.length);
  assert.ok(decided.every(([, isWatched]) => isWatched));
  assert.deepEqual(design.roads.places.map((one) => one.kind).filter((kind) => !decided.some(([one]) => one === kind)), ["client"]);
});
