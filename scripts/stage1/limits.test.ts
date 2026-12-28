// Right on the limits, with several projects, and with answers that come late: what a scene played minute by minute hardly ever meets.
// Every test here stands for a mistake that was built in on purpose and that no other test noticed.
//   node --test limits.test.ts

import assert from "node:assert/strict";
import { test } from "node:test";
import type { IngestItem } from "../../docs/stage1/contracts/ingest.ts";
import { fact, NODE, SUPABASE } from "./lib/demo-data.ts";
import { fold, keepAcks, tick, visibleFindings, type EngineState } from "./lib/engine.ts";
import { besides } from "./lib/random-edges.ts";
import { collectedAt, deploy, design, FUNCTIONS, http, play, stamp, STORAGE, timeOf, traffic, worldOf, type Moment, type Row, type Traffic } from "./lib/scenes.ts";
import { addItems, EMPTY, type World } from "./lib/world.ts";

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
  const lag = 4;
  const late: Traffic = (minute) => (minute >= 60 ? null : { requests: 40, errors: minute >= 56 ? 1 : 0 });
  const world = worldOf({ from: -240, to: 120, functions: traffic(720), api: late, auth: traffic(180) });
  const moment = play(world, 0, 60 + lag, { rulesOff: ["a-10.failing-now", "a-10.errors-up"] }).moments.at(-1)!;
  assert.ok(isTold(moment), `4 of 200 failed in the last five minutes that are known, and too few in the five minutes before now: ${moment.headlineKey}`);
});

test("where a value stands for half an hour, all of it is looked at", () => {
  const halfHour = (metric: string, values: number[]): IngestItem => ({ type: "metric", metric, target: NODE.edgeFunctions, start: stamp(0), stepSec: 1800, values, quality: "measured" });
  const asked: IngestItem = { type: "topology", collector: "supabase.logs.edge", group: { id: SUPABASE, provider: "supabase" }, asOf: stamp(0), complete: false, places: [],
    calls: [{ caller: "browser", to: "supabase.edge_functions", firstSeenAt: stamp(0), lastSeenAt: stamp(0) }] };
  const world = steady([asked, halfHour("http.requests", [1000, 100]), halfHour("http.server_errors", [0, 4]), halfHour("http.client_errors", [0, 0])]);
  const moment = play(world, 0, 60, { rulesOff: ["a-10.failing-now"] }).moments.at(-1)!;
  assert.ok(isTold(moment), moment.headlineKey);
});

// ── Nothing to watch any more ────────────────────────────────────────

test("a health path that was taken out ends its problem, and nobody claims that it got better", () => {
  const id = `in-1.health-failing|${NODE.site}`;
  const health: IngestItem = { type: "metric", metric: "probe.health_ok", target: NODE.site, start: stamp(-239), stepSec: 60, values: Array.from({ length: 250 }, () => 0), quality: "measured" };
  const set = steady([fact("probe.has_health_url", NODE.site, true, timeOf(-240)), health]);
  const { state, log } = play(set, 0, 10);
  assert.equal(state[id]!.finding?.status, "open");
  const after = play(addItems(set, [fact("probe.has_health_url", NODE.site, false, timeOf(11))]), 11, 11, { before: state, log }).state[id]!;
  assert.deepEqual([after.verdict, after.finding?.status, after.finding?.recovery], ["not_applicable", "resolved", null]);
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

test("an item nobody said anything about is not fine, and another project's reading does not count for it", () => {
  const start = steady();
  const deployments = (world: World, target: string) => play(world, 0, 3).state[`op-1.deploy-failed|${target}`]!;
  const silent: World = { ...start, coverage: start.coverage.filter((row) => row.itemId !== "OP-1") };
  assert.equal(deployments(start, NODE.site).verdict, "clear");
  assert.deepEqual([deployments(silent, NODE.site).verdict, deployments(silent, NODE.site).reason], ["unavailable", "not_checked_yet"]);
  assert.equal(deployments(besides(start, silent), inSecond(NODE.site)).verdict, "unavailable");
});

test("an answered outage of one site is no answer to the new failures of another", () => {
  const isDown = (minute: number) => minute < 0;
  const health = [fact("probe.has_health_url", NODE.site, true, timeOf(-240)),
    { type: "metric", metric: "probe.health_ok", target: NODE.site, start: stamp(-239), stepSec: 60, values: Array.from({ length: 359 }, (_, i) => (i - 239 >= 0 ? 0 : 1)), quality: "measured" } as IngestItem];
  const site = (isUp: (minute: number) => boolean, more: IngestItem[] = []): World => worldOf({ from: -240, to: 120, functions: traffic(720), api: traffic(1080), auth: traffic(180), isUp, more });
  const { moments } = play(besides(site(isDown), site((minute) => minute < 60 || minute % 3 !== 0, health)), 0, 100, { acknowledgeAt: 20 });
  assert.equal(moments[50]!.headlineKey, "headline.acknowledged");
  assert.deepEqual([...new Set(moments.filter((one) => one.minute >= 75).map((one) => one.headlineKey))], ["rule.in-1.site-flapping.title"]);
});

// ── Nobody can tell ──────────────────────────────────────────────────

test("without a request that could show the end, a problem is called unconfirmed once the time is up, however little was read", () => {
  // The failures end at minute 0, then nobody asks any more, and the last values that were read are of minute 35.
  const auth: Traffic = (minute) => (minute >= 35 ? null : minute < 0 ? { requests: 12, errors: 6 } : { requests: 0, errors: 0 });
  const { moments } = play(worldOf({ from: -240, to: 120, functions: traffic(720), api: traffic(1080), auth }), -30, 45);
  const found = moments.map((one) => ({ minute: one.minute, finding: one.findings.find(({ id }) => id === `a-10.failing-now|${NODE.auth}`) }));
  const first = found.find((one) => one.finding?.unconfirmedSince);
  const quiet = found.filter((one) => one.finding).map((one) => [one.minute, one.finding!.status, one.finding!.unconfirmedSince]);
  assert.ok(first, JSON.stringify(quiet));
  assert.equal(timeOf(first.minute) - Date.parse(first.finding!.unconfirmedSince!) / 1000, design.rules.find((one) => one.id === "a-10.failing-now")!.recoverSec);
});

test("whatever keeps the app from reading is told after half an hour", () => {
  for (const reason of ["provider_error", "timeout", "rate_limited", "quota_exceeded", "format_changed", "blocked_on_the_way", "no_new_data"] as const) {
    const world = steady();
    const unread: World = { ...world, coverage: world.coverage.map((row) => (row.itemId === "SB-4" ? { ...row, reading: "unavailable", reason, since: stamp(0), lastSuccessAt: stamp(-1), lastAttemptAt: stamp(0) } : row)) };
    assert.ok(play(unread, 25, 40).moments.at(-1)!.open.includes("a-6.no-data"), reason);
  }
});

test("a failed deployment that was seen is told although the deployments can't be read any more", () => {
  const FAILURE = `op-1.deploy-failed|${NODE.site}`;
  const failure: IngestItem = { ...deploy(0), id: "deployment.failed:f1", kind: "deployment.failed", severity: "warning", message: { key: "event.deployment.failed" } } as IngestItem;
  const unread = (world: World): World => ({ ...world, coverage: world.coverage.map((row) => (row.itemId === "OP-1" ? { ...row, reading: "unavailable", reason: "timeout" } : row)) });
  const after = (world: World, minute: number, before?: EngineState) => play(world, minute, minute, before ? { before } : {}).state;

  const told = after(unread(steady([failure])), 1);
  assert.deepEqual([told[FAILURE]!.verdict, told[FAILURE]!.finding?.status, told[FAILURE]!.finding?.unconfirmedSince], ["firing", "open", null]);
  // It happened, but nobody can say how it stands now.
  const later = after(unread(steady([failure])), 2, told)[FAILURE]!;
  assert.deepEqual([later.verdict, later.reason, later.finding?.status, later.finding?.unconfirmedSince], ["unavailable", "timeout", "open", stamp(1)]);

  // Nothing seen is still nothing known, and one that worked out doesn't make it fine.
  for (const more of [[], [deploy(0)]]) assert.equal(after(unread(steady(more)), 1)[FAILURE]!.verdict, "unavailable");
  // Numbers that stopped coming are no event.
  const failingWorld = worldOf({ from: -240, to: 120, functions: traffic(720, { ratio: 0.5, from: -5 }) });
  const failing = `a-10.failing-now|${FUNCTIONS}`;
  assert.equal(after(failingWorld, 1)[failing]!.verdict, "firing");
  const blind: World = { ...failingWorld, coverage: failingWorld.coverage.map((row) => ({ ...row, reading: "unavailable", reason: "timeout" })) };
  assert.equal(after(blind, 1)[failing]!.verdict, "unavailable");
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

test("a value that is twice as bad but for its last digit counts as twice as bad", () => {
  const ack = { at: stamp(20), severity: "warning" as const, measure: 0.7 / 11 };
  const world = failing(() => 0.12);
  const { state } = play(world, 0, 60, FAILING_ONLY);
  const now = state[NOW_FAILING]!.measure!;
  const kept = (measure: number) => NOW_FAILING in play(world, 61, 61, { ...FAILING_ONLY, before: state, acks: { [NOW_FAILING]: { ...ack, measure } } }).acks;
  assert.deepEqual([kept(now / 2 * (1 + 1e-15)), kept(now / 2 * (1 + 1e-6))], [false, true]);
});

test("answers stay until what they are about was judged", () => {
  const acks = { [NOW_FAILING]: { at: stamp(-600), severity: "critical" as const, measure: 0.7 } };
  const world = failing(() => 0.7);
  const nothing = keepAcks(acks, tick({ vocabulary: design.vocabulary, texts: design.texts.ko, ...FAILING_ONLY, acks, world: EMPTY }, {}, timeOf(30)), timeOf(30), EMPTY);
  assert.ok(NOW_FAILING in nothing, "a new file, nothing read yet");
  const unread: World = { ...world, coverage: world.coverage.map((row) => ({ ...row, reading: "unavailable", reason: "not_checked_yet" })) };
  assert.ok(NOW_FAILING in play(unread, 0, 30, { ...FAILING_ONLY, acks }).acks, "the project is there, its requests were not read yet");
  const back = play(world, 31, 40, { ...FAILING_ONLY, acks: nothing });
  assert.notEqual(back.state[NOW_FAILING]!.finding!.acknowledgedAt, null);
  assert.deepEqual(back.moments.flatMap((one) => one.notices), [], "nobody is told again what they have seen");
  assert.deepEqual(play(failing(() => 0), 0, 3, { ...FAILING_ONLY, acks }).acks, {}, "all is well: the next failure must not stay silent");
  const gone = steady();
  assert.deepEqual(play(gone, 0, 3, { ...FAILING_ONLY, acks: { "a-10.failing-now|gone@r1": acks[NOW_FAILING]! } }).acks, {}, "the project was read and has no such place");
});

// ── Quiet is only what was read ─────────────────────────────────────

const DOWN = `in-1.site-down|${NODE.site}`;
const site = (values: (number | null)[], more: IngestItem[] = []): World => {
  const probed = (metric: string, target: string, all: (number | null)[]): IngestItem => ({ type: "metric", metric, target, start: stamp(1), stepSec: 60, values: all, quality: "measured" });
  return worldOf({ from: -240, to: 0, functions: traffic(720), api: traffic(1080), auth: traffic(180), more: [
    fact("probe.failure", NODE.site, "timeout", timeOf(0)), probed("probe.ok", NODE.site, values), probed("probe.control_ok", NODE.client, values.map(() => 1)), ...more] });
};
const SITE_ONLY = { rules: design.rules.filter((rule) => rule.id.startsWith("in-1.")) };
const failures = Array.from({ length: 10 }, () => 0);
const siteAfter = (after: (number | null)[], minute: number, more: IngestItem[] = []) => {
  const { state, moments } = play(site([...failures, ...after], more), 0, minute, SITE_ONLY);
  return { finding: state[DOWN]!.finding!, last: moments.at(-1)! };
};

test("one good answer and then none is no proof that the site is back", () => {
  assert.equal(siteAfter([], 10).finding.status, "open");
  for (const minute of [12, 13, 14, 20]) {
    const { status, recovery } = siteAfter([1, null, null, null, null, null, null, null, null, null], minute).finding;
    assert.deepEqual([status, recovery], ["open", null], `minute ${minute}`);
  }
  const { status, recovery } = siteAfter([1, 1, 1, 1], 14).finding;
  assert.deepEqual([status, recovery?.key], ["resolved", "rule.in-1.site-down.resolved"]);
});

test("a site that answers with the wrong page is not told as loading again", () => {
  const { finding, last } = siteAfter(failures, 16, [fact("probe.failure", NODE.site, "keyword", timeOf(11))]);
  assert.deepEqual([finding.status, finding.recovery], ["resolved", null]);
  assert.ok(last.open.includes("in-1.wrong-content"));
  assert.notEqual(last.tone, "calm");
});

// ── The clock ───────────────────────────────────────────────────────

test("a clock that is set back keeps no problem open and holds none back", () => {
  const DAY = 1440;
  // Its worst level waits two minutes, and so does its end.
  const slowRule = "sb-1.project-unhealthy";
  const id = `${slowRule}|${SUPABASE}`;
  const status = (value: string, minute: number): IngestItem => fact("supabase.project_status", SUPABASE, value, timeOf(minute));
  const only = { rules: design.rules.filter((rule) => rule.id === slowRule) };
  const begun = play(worldOf({ from: DAY - 60, to: DAY + 60, more: [status("RESTORE_FAILED", DAY)] }), DAY, DAY + 1, only).state;
  assert.equal(begun[id]!.finding!.severity, "info");
  // The clock goes back by a day. What waits for its two minutes waits two minutes, and not a day longer.
  const opened = play(worldOf({ from: -60, to: 60, more: [status("RESTORE_FAILED", -1)] }), 0, 3, { ...only, before: begun }).state;
  assert.equal(opened[id]!.finding!.severity, "critical");

  const late = play(worldOf({ from: DAY - 60, to: DAY + 60, more: [status("RESTORE_FAILED", DAY)] }), DAY, DAY + 10, only).state;
  // The project is back, and right after that so is the clock.
  const settled = play(worldOf({ from: DAY - 60, to: DAY + 60, more: [status("ACTIVE_HEALTHY", DAY + 11)] }), DAY + 11, DAY + 11, { ...only, before: late }).state;
  assert.equal(settled[id]!.finding!.status, "open");
  const back = play(worldOf({ from: -60, to: 60, more: [status("ACTIVE_HEALTHY", -1)] }), 0, 10, { ...only, before: settled }).state;
  assert.equal(back[id]!.finding!.status, "resolved");
});
