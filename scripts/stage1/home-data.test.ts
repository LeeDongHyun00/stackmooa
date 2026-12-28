// What the home screen says and the data behind it: a verdict for every place that is watched, one number for each problem,
// the evidence of a calm hour and what can be said when only a part was read.
//   node --test home-data.test.ts

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import { STATUS_REASONS, type StatusReason } from "../../docs/stage1/contracts/common.ts";
import type { DemoScenario } from "../../docs/stage1/contracts/demo.ts";
import type { IngestItem } from "../../docs/stage1/contracts/ingest.ts";
import type { Rule } from "../../docs/stage1/contracts/rules.ts";
import type { Finding, Glance } from "../../docs/stage1/contracts/screen.ts";
import { checkCollectors, checkRegistry, placesFor } from "./lib/cross.ts";
import { baseline, fact, NODE, SUPABASE, VERCEL } from "./lib/demo-data.ts";
import { tick } from "./lib/engine.ts";
import { placeholders, type Texts } from "./lib/format.ts";
import { listed } from "./lib/from-provider.ts";
import { glanceOf, unreadPlaces } from "./lib/glance.ts";
import { headlineOf, statesOf } from "./lib/home.ts";
import { mapOf } from "./lib/map.ts";
import { jsonFiles, loadDemos, readJson, STAGE1 } from "./lib/load.ts";
import { monitorOf } from "./lib/monitor.ts";
import { readingOf, type Answer } from "./lib/reading.ts";
import { momentsOf, replay, shownAt } from "./lib/replay.ts";
import { answers, collectedAt, count, DATA_API, DATABASE, deploy, design, FUNCTIONS, http, play, quiet, stamp, STORAGE, timeOf, traffic, worldOf, type Moment, type Setup, type Traffic } from "./lib/scenes.ts";
import { seen } from "./lib/seen.ts";
import { lastHour, rememberUnread, unreadEntries, type Unread } from "./lib/unread.ts";
import { addItems, connected, EMPTY, readMetric, readObjects, readShareBefore, seconds, type World } from "./lib/world.ts";

const REALTIME = NODE.realtime;
const steady = (setup: Partial<Setup> = {}): World => worldOf({ from: -240, to: 120, functions: traffic(720), api: traffic(1080), auth: traffic(180), ...setup });
const stateOf = (moment: Moment, target: string) => {
  const { summary, health, verdict, reason } = moment.states.find((one) => one.target === target)!;
  return [summary.key, health, verdict, reason];
};
const last = (world: World, to = 60): Moment => play(world, 0, to).moments.at(-1)!;

test("a service of which nothing was read yet is not called fine", () => {
  const input = { ...design, texts: design.texts.ko, rulesOff: [], acks: {}, world: EMPTY, now: timeOf(0) };
  const { tone, message } = headlineOf(input, [], statesOf(input, [], {}));
  assert.deepEqual([tone, message.key], ["unknown", "headline.undecided"]);
});

/** Vercel is read and well. Supabase is connected, and its collectors brought only these rows. */
function onlyVercelRead(reason: StatusReason | null): World {
  const all = steady();
  const isVercel = (target: string) => target.endsWith("@r1");
  const rows = all.coverage.map((row) => (isVercel(row.target) ? row : { ...row, reading: "unavailable" as const, reason, lastSuccessAt: null, staleAfter: null }));
  const world = { ...all, series: all.series.filter((one) => isVercel(one.target)), events: all.events.filter((one) => isVercel(one.target)), facts: all.facts.filter((one) => isVercel(one.target)),
    objects: all.objects.filter((one) => isVercel(one.target)), coverage: rows.filter((row) => reason !== null || isVercel(row.target)) };
  return connected({ ...world, memory: { [VERCEL]: all.memory[VERCEL]! } }, SUPABASE, "supabase");
}

test("a connected project that nobody could read yet is missed, whatever the reason", () => {
  for (const reason of [null, "not_checked_yet", "provider_error", "token_invalid", "timeout"] as const) {
    const world = onlyVercelRead(reason);
    const moment = last(world);
    const { watched, fine } = glanceOf({ ...design, texts: design.texts.ko, rulesOff: [], acks: {}, world, now: timeOf(60) }, moment.states, moment.findings, moment.told);
    const own = moment.states.filter((one) => one.target.endsWith("@r2"));
    assert.ok(own.length > 1 && own.every((one) => one.health !== "ok" && one.verdict !== "clear"), `${reason}: ${JSON.stringify(own.map((one) => [one.target, one.health, one.verdict, one.reason]))}`);
    assert.ok(!["calm", "change"].includes(moment.tone), `${reason}: ${moment.headlineKey}`);
    assert.ok(watched > fine.length, `${reason}: ${fine.length} of ${watched} are fine`);
    assert.ok(own.every((one) => one.reason !== null || one.verdict === "firing"), "each says why");
  }
  assert.ok(last(onlyVercelRead("token_invalid")).open.includes("a-6.reconnect"));
});

test("a clock that is set back during an outage ends it neither early nor before it began", () => {
  const stops = 20;
  const world = steady({ functions: (minute) => (minute < stops ? { requests: 20, errors: 0 } : null) });
  const row = (reading: "ok" | "unavailable") => world.coverage.map((one) => (one.itemId === "AP-4" ? { ...one, reading, reason: reading === "ok" ? null : "timeout" as const, staleAfter: null } : one));
  const at = (minute: number) => ({ ...design, texts: design.texts.ko, rulesOff: [], acks: {}, world: { ...world, coverage: row("unavailable") }, now: timeOf(minute) });
  const begun = rememberUnread([], at(stops + 10));
  assert.deepEqual(begun, [{ target: FUNCTIONS, from: timeOf(stops), to: null }]);
  for (const back of [0, stops - 5, stops]) {
    const during: Unread[] = rememberUnread(begun, at(back));
    assert.deepEqual(during, begun, `back to minute ${back}`);
    assert.deepEqual(unreadEntries(at(back), during), [], "nothing was filled in, and nothing of later is told");
    assert.deepEqual(rememberUnread(during, at(stops + 30)), begun, "it goes on when the clock gets there");
  }
  const over = [{ ...begun[0]!, to: timeOf(stops + 10) }];
  assert.deepEqual([rememberUnread(over, at(5)), unreadEntries(at(5), over)], [over, []], "one that is over is kept, and not told before its time");
  // The outage ended while the clock was back.
  const read = { ...at(stops + 1), world: { ...world, coverage: row("ok") } };
  assert.deepEqual(rememberUnread(begun, read), [], "a minute is no outage");
});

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

// ── One problem, one number ─────────────────────────────────────────

const scenes = [...loadDemos(), ...jsonFiles("fixtures/map").map((path) => readJson<DemoScenario>(path))];
/** Worked out again, not read from the file: validate.ts compares the files. */
const steps = scenes.flatMap((scene) => replay(scene.steps, design).map((expected, i) => ({ name: `${scene.id} ${i + 1}`, expected, asOf: scene.steps[i]!.asOf })));
const placeOf = (finding: Finding): string => finding.id.split("|")[1]!;
const ongoing = (findings: Finding[]): Finding[] => findings.filter((one) => one.status === "open" && one.nature === "incident" && one.unconfirmedSince === null);

test("the answer, the road and the opened place say the same number of a problem, in every scene", () => {
  const seenOn = { road: 0, place: 0 };
  for (const { name, expected: { findings, flows, details } } of steps) {
    for (const { problem } of flows) {
      if (!problem) continue;
      const { value, windowSec, counts } = findings.find((one) => one.id === problem.findingId)!.evidence[0]!;
      assert.deepEqual([problem.value, problem.windowSec, problem.counts], [value, windowSec, counts], name);
      seenOn.road += 1;
    }
    for (const target of new Set(ongoing(findings).map(placeOf))) {
      const first = ongoing(findings).find((one) => placeOf(one) === target)!;
      for (const { metric, current, windowSec } of details.find((one) => one.target === target)?.trends ?? []) {
        const told = first.evidence.find((one) => one.metric === metric && one.target === target && one.windowSec !== null);
        if (!told) continue;
        assert.deepEqual([current, windowSec], [told.value, told.windowSec], `${name}: ${target} ${metric}`);
        seenOn.place += 1;
      }
    }
  }
  assert.ok(seenOn.road >= 5 && seenOn.place >= 8, JSON.stringify(seenOn));
});

test("a road that is painted for a problem says the number of that problem", () => {
  for (const { name, expected: { findings, flows } } of steps) {
    const failing = flows.filter((one) => one.failing && one.errorRatio !== null);
    const isTold = (edge: string) => ongoing(findings).some((one) => edge.endsWith(`>${placeOf(one)}`) && one.evidence.some((shown) => /error|timeout/.test(shown.metric ?? "")));
    assert.deepEqual(failing.filter((one) => isTold(one.edge) && !one.problem).map((one) => one.edge), [], name);
  }
});

test("every rate comes with its counts, also the one before", () => {
  const rates = steps.flatMap(({ name, expected: { findings, flows } }) => [
    ...findings.flatMap((one) => one.evidence.flatMap((shown) => [shown, ...(shown.compare ? [shown.compare] : [])]).filter((shown) => shown.value.type === "percent" && /error_ratio|before_deploy|previous/.test(shown.label.key))
      .map((shown) => ({ name: `${name} ${one.ruleId}`, ratio: Number(shown.value.value), counts: shown.counts }))),
    ...flows.filter((one) => one.errorRatio !== null).map((one) => ({ name: `${name} ${one.edge}`, ratio: one.errorRatio!, counts: one.counts })),
  ]);
  assert.ok(rates.length > 50);
  for (const { name, ratio, counts } of rates) {
    assert.ok(counts, name);
    assert.ok(Math.abs(counts.part / counts.of - ratio) < 0.001, `${name}: ${counts.part} of ${counts.of} is not ${ratio}`);
  }
});

test("every rule that shows a share of the requests shows the counts too", () => {
  const isShare = ({ value: { type, value } }: { value: { type: string; value: unknown } }, rule: Rule): boolean => {
    const def = type === "percent" ? rule.values[String(value).slice(1)] : undefined;
    return def !== undefined && "shareBefore" in def;
  };
  const alone = design.rules.flatMap((rule) => rule.evidence.flatMap((one) => [one, ...(one.compare ? [one.compare] : [])]).filter((one) => isShare(one, rule)).map(() => rule.id));
  assert.deepEqual(alone, [], "a share worked out in one piece has no counts");
});

test("a problem says when it was noticed, and a beginning only where the data knows it", () => {
  const all = steps.flatMap(({ expected }) => expected.findings);
  const known = design.rules.filter((rule) => rule.began).map((rule) => rule.id);
  assert.deepEqual(all.filter((one) => one.beganAt !== null && !known.includes(one.ruleId)).map((one) => one.id), []);
  assert.ok(all.every((one) => one.beganAt === null || one.beganAt <= one.startedAt));
  const incident = steady({ more: [{ type: "event", kind: "provider.incident", id: "provider.incident:i1", sourceId: "i1", at: stamp(-30), endAt: null, target: SUPABASE, itemId: "SB-7", severity: "warning", confidence: "confirmed",
    message: { key: "event.provider.incident", params: { node: { type: "node", value: SUPABASE } } } }] });
  const found = last(incident, 10).findings.find((one) => one.ruleId === "sb-7.provider-incident")!;
  assert.deepEqual([found.beganAt, found.startedAt], [stamp(-30), stamp(0)]);
  assert.equal(last(steady({ functions: traffic(720, { ratio: 0.3, from: 5 }) })).findings.find((one) => one.status === "open")!.beganAt, null, "failures begin somewhere between two looks");
});

test("a title names the time of the deploy and never says that it was just now", () => {
  const found = steps.flatMap(({ expected }) => expected.findings).filter((one) => one.ruleId === "pc-7.deploy-regression");
  assert.ok(found.length > 0 && found.every((one) => one.title.params?.["time"]?.type === "time"));
  const world = steady({ functions: traffic(720, { ratio: 0.3, from: 0 }), more: [deploy(0)] });
  const titles = play(world, 0, 28).moments.flatMap((one) => one.findings.filter(({ ruleId, status }) => ruleId === "pc-7.deploy-regression" && status === "open").map(({ title }) => title.params!["time"]!.value));
  assert.deepEqual([...new Set(titles)], [stamp(0)], "the time stays while the deploy gets older");
  const titlesOf = (texts: Texts) => Object.entries(texts).filter(([key]) => /^(rule|advisor)\..+\.title$/.test(key)).map(([, text]) => JSON.stringify(text));
  assert.deepEqual([...titlesOf(design.texts.ko), ...titlesOf(design.texts.en)].filter((one) => /방금|\bjust\b/i.test(one)), []);
});

test("a suspicion says what is suspected, and only a suspicion does", () => {
  for (const { name, expected } of steps) for (const one of expected.findings) assert.equal(one.doubt?.key ?? null, one.confidence === "suspected" ? `rule.${one.ruleId}.doubt` : null, name);
  assert.match(String(design.texts.ko["rule.pc-7.deploy-regression.doubt"]), /배포 때문인지는/);
  assert.match(String(design.texts.en["rule.pc-7.deploy-regression.doubt"]), /if the deploy caused it/);
});

// ── A calm hour ─────────────────────────────────────────────────────

const glanceAt = (world: World, minute = 60, told?: Finding[]): Glance => {
  const { states, findings } = play(world, minute - 60, minute).moments.at(-1)!;
  const input = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules, registry: design.registry, world: collectedAt(world, minute), now: timeOf(minute) };
  return glanceOf(input, states, told ?? findings, headlineOf(input, told ?? findings, states));
};

const DAYS = 9;
/** Half an hour each with 540 requests, for nine days: 18 a minute are usual. */
const usualDays: IngestItem = { type: "metric", metric: "http.requests", target: DATA_API, start: stamp(-DAYS * 24 * 60), stepSec: 1800, quality: "measured", values: Array.from({ length: DAYS * 48 }, () => 540) };

test("the places we watch are the ones with a rule that decides, and all fine means every one of them", () => {
  for (const { name, expected: { glance, states, nodes, headline } } of steps) {
    const decided = nodes.filter((node) => design.rules.some((rule) => rule.decides?.includes(node.kind)) && node.presence === "present").map((node) => node.id);
    const watched = states.filter((one) => decided.includes(one.target) && one.verdict !== "not_applicable");
    assert.equal(glance.watched, watched.length, name);
    assert.deepEqual([...glance.fine, ...glance.opens].toSorted(), watched.filter((one) => one.health === "ok" && one.verdict === "clear").map((one) => one.target).toSorted(), name);
    if (glance.unread.length) assert.notEqual(headline.tone, "calm", name);
  }
});

test("the hour shows one watched place, minute by minute, and never a sum over places", () => {
  for (const { name, expected: { glance, nodes }, asOf } of steps) {
    if (!glance.hour) { assert.equal(name, "lost-connection 3", "only without internet there is no hour"); continue; }
    const { place, start, stepSec, requests, failures } = glance.hour;
    assert.ok(nodes.some((node) => node.id === place && node.presence === "present"), name);
    assert.equal(stepSec * requests.length, 3600, name);
    const end = seconds(start) + 3600;
    assert.ok(end <= seconds(asOf) && seconds(asOf) - end <= 600, `${name}: the hour ends ${end}`);
    assert.ok(failures === null || failures <= requests.reduce<number>((sum, one) => sum + (one ?? 0), 0), name);
  }
});

test("a minute that was not read is marked and is no zero, and then nothing is compared with usual", () => {
  const gap = (load: Traffic): Traffic => (minute) => (minute >= 20 && minute < 30 ? null : load(minute));
  const [whole, holed] = [steady({ more: [usualDays] }), steady({ api: gap(traffic(1080)), more: [usualDays] })].map((world) => glanceAt(world).hour!);
  assert.deepEqual([whole!.place, whole!.requests.includes(null), whole!.isAsUsual, whole!.usualPerMinute], [DATA_API, false, true, 18]);
  assert.deepEqual([holed!.requests.filter((one) => one === null).length, holed!.isAsUsual], [10, false]);
  assert.equal(holed!.requests.slice(20, 30).every((one) => one === null), true);
});

test("about as usual is said only within the limits of the rules for a surge", () => {
  const hourWith = (perHour: number, told?: Finding[]) => glanceAt(steady({ api: (minute) => traffic(minute >= 0 ? perHour : 1080)(minute), more: [usualDays] }), 60, told).hour!;
  assert.deepEqual([1080, 1300, 900].map((perHour) => hourWith(perHour).isAsUsual), [true, true, true]);
  assert.deepEqual([6000, 100].map((perHour) => hourWith(perHour).isAsUsual), [false, false]);
  assert.deepEqual([6000, 100].map((perHour) => hourWith(perHour, []).isAsUsual), [false, false], "also before a problem is open");
  const learning = glanceAt(steady()).hour!;
  assert.deepEqual([learning.usualPerMinute, learning.isAsUsual], [null, false], "nothing to compare with yet");
});

test("nobody came is a zero and no share", () => {
  const { hour } = glanceAt(worldOf({ from: -240, to: 120, functions: quiet, api: quiet, auth: quiet }));
  assert.deepEqual([hour!.requests.every((one) => one === 0), hour!.failures], [true, 0]);
  for (const { name, expected } of steps) for (const one of expected.flows) assert.ok(one.errorRatio === null || one.counts!.of > 0, name);
});

// ── The hour of every place ─────────────────────────────────────────

const hourAt = (world: World, place: string, minute = 60) => glanceAt(world, minute).hours.find((one) => one.place === place)!;
const without = (load: Traffic, isOut: (minute: number) => boolean): Traffic => (minute) => (isOut(minute) ? null : load(minute));

test("every place with counts has an hour of its own up to now, and no other place has one", () => {
  const { on } = design.vocabulary.metrics.find((one) => one.name === "http.requests")!;
  for (const { name, asOf, expected: { glance, nodes } } of steps) {
    assert.deepEqual(glance.hours.map((one) => one.place), nodes.filter((node) => node.presence === "present" && on.includes(node.kind)).map((node) => node.id), name);
    for (const { start, stepSec, requests, failed } of glance.hours) {
      const end = seconds(start) + stepSec * requests.length;
      assert.ok(end >= seconds(asOf) && end - stepSec < seconds(asOf), name);
      assert.equal(failed.length, requests.length, name);
      assert.ok(failed.every((one, i) => one === null || (requests[i] !== null && one <= requests[i]!)), name);
    }
  }
});

test("a minute nobody read, a minute that is not read yet and a minute without a visit are three things", () => {
  const { requests, readTo } = hourAt(steady({ api: without(quiet, (minute) => (minute >= 20 && minute < 30) || minute >= 55) }), DATA_API);
  assert.equal(readTo, stamp(55));
  assert.deepEqual([requests.length, requests.slice(0, 20), requests.slice(20, 30), requests.slice(30, 55)], [60, Array(20).fill(0), Array(10).fill(null), Array(25).fill(0)]);
  assert.deepEqual(requests.slice(55), Array(5).fill(null), "after readTo nothing is made up");
});

test("while a place stays unread, the last time it was read stays where it was", () => {
  const stopped = steady({ api: without(traffic(1080), (minute) => minute >= 0) });
  const { requests, readTo } = hourAt(stopped, DATA_API, 90);
  assert.deepEqual([readTo, requests.every((one) => one === null)], [stamp(0), true]);
});

test("failures that were not read together with the requests are null and no zero", () => {
  const failures = Array.from({ length: 180 }, (_, i) => (i >= 90 ? null : 0));
  const world = steady();
  const series = world.series.map((one) => (one.metric === "http.server_errors" && one.target === DATA_API && !one.dims ? { ...one, start: stamp(-60), values: failures } : one));
  const { requests, failed } = hourAt({ ...world, series }, DATA_API);
  assert.deepEqual([requests.includes(null), failed.slice(0, 30), failed.slice(30)], [false, Array(30).fill(0), Array(30).fill(null)]);
  const asked = world.series.map((one) => (one.metric === "http.requests" && one.target === DATA_API && !one.dims ? { ...one, start: stamp(-60), values: failures.map((_, i) => (i === 70 ? null : 5)) } : one));
  const holed = hourAt({ ...world, series: asked }, DATA_API);
  assert.deepEqual([holed.requests[10], holed.failed[10], holed.failed[11]], [null, null, 0], "failures alone tell nothing");
});

test("values that come once an hour give the last whole hour and the running one", () => {
  const world = steady();
  const kept = world.series.filter((one) => one.target !== DATA_API);
  const hourly = (metric: string, value: number): IngestItem => ({ type: "metric", metric, target: DATA_API, start: stamp(-240), stepSec: 3600, values: Array(5).fill(value), quality: "measured" });
  const coarse = addItems({ ...world, series: kept }, [hourly("http.requests", 700), hourly("http.server_errors", 7)]);
  const { start, stepSec, requests, failed, readTo } = hourAt(coarse, DATA_API, 60);
  assert.deepEqual([start, stepSec, requests, failed, readTo], [stamp(-60), 3600, [700, 700], [7, 7], stamp(60)]);
});

test("the ring shows the place the headline speaks of", () => {
  for (const { name, expected: { headline, findings, glance } } of steps) {
    const places = glance.hours.map((one) => one.place);
    assert.ok(places.length === 0 ? glance.ring === null : places.includes(glance.ring!), name);
    const { link } = headline;
    const about = link?.kind === "finding" ? findings.find((one) => one.id === link.id)!.targets.filter((one) => places.includes(one)) : [];
    if (about.length) assert.equal(glance.ring, about[0], name);
  }
  const { ring } = glanceAt(steady({ functions: traffic(720, { ratio: 0.5, from: 40 }) }));
  assert.equal(ring, FUNCTIONS);
  assert.equal(glanceAt(steady()).ring, DATA_API);
});

test("an unread place says since when nothing is known of it, and a provider when it last answered", () => {
  const { expected: { glance, monitor } } = steps.find(({ name }) => name === "lost-connection 2")!;
  assert.deepEqual(glance.unread.map((one) => one.since), Array(4).fill("2026-12-16T09:59:50Z"));
  assert.deepEqual(monitor.providers, [{ provider: "vercel", lastCheckedAt: "2026-12-16T10:04:50Z" }, { provider: "supabase", lastCheckedAt: "2026-12-16T09:59:50Z" }]);
  const never = readJson<DemoScenario>("fixtures/map/logs-unread.json").steps[0]!.expected.glance.unread;
  assert.ok(never.length > 0 && never.every((one) => one.since === null), "never read");

  const world = collectedAt(steady(), 60);
  const input = { ...design, texts: design.texts.ko, world, now: timeOf(60) };
  const state = { ...last(steady()).states.find((one) => one.target === DATA_API)!, health: "unknown", verdict: "unavailable", reason: "timeout" } as const;
  assert.deepEqual(unreadPlaces(input, [state]), [{ place: DATA_API, reason: "timeout", since: null }], "its log is read, something else is missing");
  const looked = { ...world, coverage: world.coverage.map((row) => (row.itemId === "IN-1" ? { ...row, lastSuccessAt: stamp(-200) } : row)) };
  assert.ok(world.coverage.some((row) => row.itemId === "IN-1" && row.capability === "on"));
  assert.deepEqual(monitorOf({ ...input, world: looked }).providers, monitorOf(input).providers, "the app's own look at the site is no answer of Vercel");
});

// ── Partly read, still working ──────────────────────────────────────

test("if one part can't be read and the rest is fine, the headline says so and names the place and the reason", () => {
  const steps4 = steps.filter(({ expected }) => expected.headline.message.key === "headline.some_unread");
  assert.ok(steps4.length);
  for (const { name, expected: { headline, glance } } of steps4) {
    assert.equal(headline.tone, "unknown", name);
    const { node, reason, count: more } = headline.detail!.params!;
    assert.deepEqual([node!.value, (reason!.value as { key: string }).key], [glance.unread[0]!.place, `reason.${glance.unread[0]!.reason}`], name);
    assert.equal(more?.value ?? 0, glance.unread.length - 1, name);
  }
});

test("the title says how many places can't be read, out of how many", () => {
  const without = (world: World, isLost: (target: string) => boolean): World =>
    ({ ...world, coverage: world.coverage.map((row) => (row.capability === "on" && isLost(row.target) ? { ...row, reading: "unavailable", reason: "timeout", lastAttemptAt: stamp(0) } : row)) });
  const said = (world: World) => {
    const input = { ...design, texts: design.texts.ko, rulesOff: [], acks: {}, world, now: timeOf(5) };
    const { message } = headlineOf(input, [], statesOf(input, [], tick(input, {}, timeOf(5))));
    return [message.key, message.params ?? null];
  };
  const some = (unread: number, all: number) => ["headline.some_unread", { count: { type: "count", value: all }, unread: { type: "count", value: unread } }];
  const none = ["headline.unknown", null];
  const both = steady();
  assert.deepEqual(said(without(both, (target) => target === NODE.auth)), some(1, 6));
  const vercel = without(both, (target) => target === NODE.functions);
  assert.deepEqual(said({ ...vercel, coverage: vercel.coverage.map((row) => (row.target === NODE.auth ? { ...row, reading: "unavailable", reason: "timeout", lastAttemptAt: stamp(0) } : row)) }), some(2, 6), "places of both providers");
  assert.deepEqual(said(without(both, () => true)), none, "nothing was read, so there is nothing to compare with");
  // A project without functions, and nothing of Supabase
  const own = Object.values(both.memory).find((one) => one.provider === "vercel")!;
  const memory = { [own.id]: { ...own, calls: {}, places: Object.fromEntries(Object.entries(own.places).filter(([kind]) => kind !== "vercel.functions")) } };
  const siteOnly = { ...both, memory, topology: mapOf(memory, timeOf(5), both.events) };
  assert.deepEqual(siteOnly.topology.nodes.filter((one) => one.presence !== "absent" && one.kind !== "client").map((one) => one.id), [NODE.site]);
  assert.deepEqual(said(without(siteOnly, () => true)), none, "a site alone");
});

test("a provider that doesn't answer is named, and a missing permission is not called silence", () => {
  const said = (lost: (target: string) => boolean, reasonOf: (target: string) => StatusReason) => {
    const both = steady();
    const world: World = { ...both, coverage: both.coverage.map((row) => (row.capability === "on" && lost(row.target) ? { ...row, reading: "unavailable", reason: reasonOf(row.target), lastAttemptAt: stamp(0) } : row)) };
    const input = { ...design, texts: design.texts.ko, rulesOff: [], acks: {}, world, now: timeOf(5) };
    const { tone, message, detail } = headlineOf(input, [], statesOf(input, [], tick(input, {}, timeOf(5))));
    assert.equal(tone, "unknown");
    return [message.key, message.params?.["node"]?.value ?? null, detail?.key, detail?.params?.["unread"]?.value ?? null];
  };
  const isSupabase = (target: string) => target.endsWith("@r2");
  assert.deepEqual(said(isSupabase, () => "timeout"), ["headline.silent", SUPABASE, "headline.some_unread", 4]);
  assert.deepEqual(said(isSupabase, () => "missing_permission"), ["headline.no_permission", SUPABASE, "headline.some_unread", 4]);
  assert.deepEqual(said((target) => target === NODE.auth, () => "missing_permission").slice(0, 2), ["headline.no_permission", SUPABASE]);
  assert.equal(said((target) => target === NODE.auth, () => "timeout")[0], "headline.some_unread", "the others of the provider still answer");
  assert.equal(said(isSupabase, (target) => (target === NODE.auth ? "missing_permission" : "timeout"))[0], "headline.some_unread", "two reasons");
  assert.equal(said(isSupabase, () => "provider_error")[0], "headline.some_unread", "an error is an answer");
  assert.notEqual(said((target) => target === NODE.site || target === NODE.functions, () => "timeout")[0], "headline.silent", "the app opens the site itself, so its silence is not the provider's");
});

/** Ten minutes in which nobody looked, within the hour before the scenes below */
const unwatched = (minute: number): boolean => minute < -20 || minute >= -10;

test("after a deployment the headline says that things go on as before once that can be seen", () => {
  const momentAt = (minute: number, setup: Partial<Setup> = {}) => play(steady({ more: [deploy(0)], ...setup }), 0, minute).moments.at(-1)!;
  assert.equal(momentAt(2).headlineKey, "headline.deployed", "two minutes tell nothing");
  assert.equal(momentAt(6).headlineKey, "headline.as_before");
  assert.equal(momentAt(12).headlineKey, "headline.calm", "it is no news any more");
  const only = (after: (minute: number) => ReturnType<Traffic>): Partial<Setup> => ({ functions: (minute) => (minute < 0 ? { requests: 12, errors: 0 } : after(minute)) });
  assert.equal(momentAt(6, only(() => ({ requests: 30, errors: 0 }))).headlineKey, "headline.deployed", "many more requests");
  assert.equal(momentAt(6, only(() => ({ requests: 4, errors: 0 }))).headlineKey, "headline.deployed", "far fewer requests");
  assert.notEqual(momentAt(8, only((minute) => ({ requests: 12, errors: Number(minute === 2) }))).headlineKey, "headline.as_before", "one failure where there was none");
  assert.notEqual(momentAt(8, only((minute) => (minute > 3 ? null : { requests: 12, errors: 0 }))).headlineKey, "headline.as_before", "not all of it was read");
  assert.equal(momentAt(8, { functions: quiet, api: quiet, auth: quiet }).headlineKey === "headline.as_before", false, "nothing is counted");
  const slower = (ms: (minute: number) => number) => ({ more: [deploy(0), { ...count("http.latency_ms", DATA_API, -240, Array.from({ length: 360 }, (_, i) => ms(i - 240)), { stat: "p95" }) }] });
  assert.equal(momentAt(6, slower(() => 100)).headlineKey, "headline.as_before");
  assert.equal(momentAt(6, slower((minute) => (minute < 0 ? 100 : 200))).headlineKey, "headline.deployed", "answers take twice as long");
  assert.equal(momentAt(6, { isOn: unwatched }).headlineKey, "headline.deployed", "part of the hour was not read, and that has to be told");
  // A place that always fails a little is held to the same: enough time, nothing missing, no slower.
  const always = (last: number): Partial<Setup> => ({ functions: (minute) => (minute > last ? null : { requests: 100, errors: 1 }) });
  assert.equal(momentAt(6, always(60)).headlineKey, "headline.as_before");
  assert.equal(momentAt(2, always(60)).headlineKey, "headline.deployed", "two minutes tell nothing here either");
  assert.notEqual(momentAt(9, always(3)).headlineKey, "headline.as_before", "its last minutes were not read");
});

test("it counts only the places where requests are counted", () => {
  const input = { ...design, texts: design.texts.ko, rulesOff: [], acks: {}, now: timeOf(6), world: collectedAt(steady({ more: [deploy(0)] }), 6) };
  const { message, detail } = headlineOf(input, [], statesOf(input, [], tick(input, {}, input.now)));
  // Six places are watched. The site and the database count no requests, and nobody calls the storage here. At the sign-in service too few came to compare.
  assert.deepEqual([message.key, detail!.params!["places"]!.value], ["headline.as_before", 2]);
});

test("when a problem is over the headline says so for ten minutes, and how long it lasted", () => {
  const { moments } = play(steady({ functions: traffic(720, { ratio: 0.3, from: 0, until: 15 }) }), 0, 60);
  const [first] = moments.filter((one) => one.closed.length);
  assert.ok(first, "the problem ends");
  const told = moments.filter((one) => one.headlineKey === "headline.over").map((one) => one.minute);
  const ended = first.findings.find((one) => one.status === "resolved" && one.recovery)!;
  const end = (seconds(ended.resolvedAt!) - timeOf(0)) / 60;
  assert.ok(told.length > 0 && told.length <= 10 && told.every((minute) => minute >= end && minute < end + 10), `${told} after ${end}`);
  assert.ok(moments.every((one) => one.headlineKey !== "headline.over" || one.findings.every((finding) => finding.status !== "open" || finding.nature === "preventive")), "nothing is open");
  const input = { ...design, texts: design.texts.ko, rulesOff: [], acks: {}, now: timeOf(told[0]!), world: collectedAt(steady(), told[0]!) };
  const sayOf = (findings: Finding[]) => headlineOf(input, findings, statesOf(input, findings, tick(input, {}, input.now)));
  const { message, detail, link } = sayOf([ended]);
  assert.deepEqual([message.key, message.params!["duration"]!.value], ["headline.over", seconds(ended.resolvedAt!) - seconds(ended.startedAt)]);
  assert.deepEqual([detail!.params!["what"]!.value, link], [ended.recovery, { kind: "finding", id: ended.id, openedAt: ended.startedAt }]);
  assert.equal(sayOf([{ ...ended, recovery: null }]).message.key, "headline.calm", "nobody saw it end");
  // What was not read in between has to be told, so the sentence stays the plain one.
  const holey = { ...input, world: collectedAt(steady({ isOn: unwatched }), told[0]!) };
  const afterGap = headlineOf(holey, [ended], statesOf(holey, [ended], tick(holey, {}, holey.now)));
  assert.deepEqual([afterGap.message.key, afterGap.detail?.key], ["headline.calm", "headline.part_unread"]);
});

test("the site only opens while requests to it fail behind it, and is fine again afterwards", () => {
  for (const { name, expected: { glance, flows } } of steps) {
    const behind = flows.some((one) => one.edge.startsWith("client>site@") && one.failing);
    assert.deepEqual([glance.opens.length > 0, glance.fine.some((one) => one.startsWith("site@"))], behind ? [true, false] : [false, glance.fine.some((one) => one.startsWith("site@"))], name);
  }
  assert.ok(steps.some(({ expected }) => expected.glance.opens.length));
});

test("a line that counts places says which ones it counts", () => {
  const lost = steps.filter((one) => one.name.startsWith("lost-connection"));
  const lines = lost.flatMap(({ expected }) => expected.timeline.map((one) => one.message)).filter((one) => one.key.startsWith("event.unread"));
  const many = lines.filter((one) => "count" in (one.params ?? {}));
  assert.ok(many.length > 0 && many.every((one) => one.params!["group"]?.type === "node"));
  for (const texts of [design.texts.ko, design.texts.en]) {
    const plain = ["event.unread_many", "event.unread_now_many"].map((key) => JSON.stringify(texts[key]));
    assert.ok(plain.every((one) => /살펴보는 곳 중|of the places we watch/.test(one)));
  }
});

// ── Words ───────────────────────────────────────────────────────────

test("every sentence of the home screen is there in both languages with the same values", () => {
  const { ko, en } = design.texts;
  const keys = Object.keys(ko).filter((key) => key.startsWith("home."));
  assert.ok(keys.length >= 36);
  for (const key of keys) assert.deepEqual(placeholders(ko[key]!), placeholders(en[key]!), key);
  assert.deepEqual([ko["home.data_api_opened"], ko["node.supabase.data_api"]], ["Data API(데이터 창구)", "Data API"]);
});

test("the two AI actions have names of their own, and one sentence says that asking changes nothing", () => {
  const { ko, en } = design.texts;
  assert.deepEqual([ko["action.ask_ai"], ko["action.copy_for_ai"], ko["ui.ai_unchanged"]], ["AI에게 물어보기", "AI용으로 복사", "물어봐도 서비스는 바뀌지 않아요"]);
  assert.deepEqual([en["action.ask_ai"], en["action.copy_for_ai"], en["ui.ai_unchanged"]], ["Ask AI", "Copy for AI", "Asking doesn't change anything in your service"]);
});

// ── For the engine ──────────────────────────────────────────────────

test("a 404 has a meaning for every read with a token, and the check finds one that is missing", () => {
  const asked = design.collectors.filter((one) => one.auth !== "none");
  assert.ok(asked.every((one) => one.onStatus?.["404"] === "missing_permission"));
  for (const { id } of asked) {
    const collectors = design.collectors.map((one) => (one.id === id ? { ...one, onStatus: { "401": "token_invalid" as const } } : one));
    assert.ok(checkCollectors({ ...design, collectors }).some((error) => error.includes(id) && error.includes("404")), id);
  }
});

test("no read needs more tries than its limit allows", () => {
  for (const one of design.collectors) assert.ok(one.tries >= 1 && one.tries <= placesFor(one, design.budgets), `${one.id}: ${one.tries} of ${placesFor(one, design.budgets)}`);
  const collectors = design.collectors.map((one) => (one.id === "supabase.metrics" ? { ...one, tries: 3 } : one));
  assert.ok(checkCollectors({ ...design, collectors }).some((error) => error.includes("supabase.metrics") && error.includes("3번")));
  assert.deepEqual(design.budgets.budgets.filter((one) => one.limitPer === "route").map((one) => one.name), ["supabase.default", "vercel.default"]);
});

test("a time of which nothing was read is unknown, also beside a deploy", () => {
  const world = worldOf({ from: -60, to: 10, functions: (minute) => (minute >= 0 ? null : { requests: 12, errors: 0 }) });
  const read = (split?: { at: number; side: "before" | "after" }, windowSec = 600, now = timeOf(5)) =>
    readMetric(world, design.vocabulary, { metric: "http.requests", target: FUNCTIONS }, { agg: "sum", windowSec, offsetSec: 0, now, ...(split ? { split } : {}) });
  assert.equal(read({ at: timeOf(0), side: "after" }), undefined, "nothing after the deploy was read");
  assert.equal(read({ at: timeOf(0), side: "before" }), 120);
  assert.equal(read({ at: timeOf(0) - 30, side: "after" }, 600, timeOf(0)), undefined, "half a cell is not a zero");
  assert.equal(read(undefined, 30, timeOf(0)), undefined, "nor is a window that is shorter than a cell");
});

test("a failed read, every key the app refuses and a refusal on the way have a text that blames nobody", () => {
  for (const texts of [design.texts.ko, design.texts.en]) {
    for (const key of ["read_failed", "key_empty", "key_too_long", "key_not_a_key", "key_service_role", "key_secret", "key_not_supabase", "key_not_vercel"]) assert.equal(typeof texts[`error.${key}`], "string", key);
    assert.doesNotMatch(String(texts["reason.blocked_on_the_way"]), /토큰|Supabase|Vercel|서비스|token|service/i);
  }
});

test("the database keeps the name of an AI key and the source of an event, and a coverage may begin unknown", () => {
  const database = new DatabaseSync(":memory:");
  database.exec(readFileSync(join(STAGE1, "contracts/schema.sql"), "utf8"));
  const columns = (table: string) => database.prepare(`SELECT name, "notnull" AS required FROM pragma_table_info('${table}')`).all() as { name: string; required: number }[];
  const has = (table: string, name: string) => columns(table).find((one) => one.name === name)?.required;
  assert.deepEqual([has("ai_setup", "secret_ref"), has("event", "source_id"), has("coverage", "since_ms")], [0, 1, 0]);
  database.close();
});

test("one failure is told, also where there are too few requests to judge", () => {
  const once: Traffic = (minute) => ({ requests: minute % 6 === 0 ? 5 : 0, errors: minute === 30 ? 1 : 0 });
  const [key, health] = stateOf(last(steady({ functions: once })), FUNCTIONS);
  assert.equal(key, "summary.requests_failed");
  const few: Traffic = (minute) => ({ requests: minute % 10 === 0 ? 1 : 0, errors: minute === 30 ? 1 : 0 });
  const undecided = stateOf(last(steady({ from: -20, functions: few })), FUNCTIONS);
  assert.deepEqual([undecided[0], undecided[2] !== "clear"], ["summary.requests_failed", true]);
  assert.notEqual(health, "critical");
});

// ── What the first review made happen ───────────────────────────────

const allUnread = (world: World, reason: StatusReason, at: number, only: string[] | null = null): World => addItems(world, world.coverage
  .filter((row) => row.capability === "on" && (!only || only.includes(row.itemId)))
  .map(({ since: _, ...row }) => ({ ...row, reading: "unavailable" as const, reason, lastSuccessAt: stamp(at - 1), lastAttemptAt: stamp(at) })));

test("every reason a read can be lost for opens one of the problems about lost reads", () => {
  // No other rule speaks of these: the headline does, or there is nothing to do about them.
  const untold: StatusReason[] = ["app_was_off", "pc_sleep", "retention_expired", "stream_gap", "log_line_limit", "low_traffic", "warming_up", "no_history",
    "learning_baseline", "requests_stopped", "no_rule", "rule_off", "site_blocks_probe", "no_domain", "no_functions", "no_edge_functions", "plan_not_free", "plan_free", "plan_unknown",
    "no_recent_deploy", "not_checked_yet", "not_connected", "not_built", "network_down"];
  const told = ["a-6.reconnect", "a-6.no-data", "a-6.permission-lost"].flatMap((id) => (design.rules.find((rule) => rule.id === id)!.values.items as { coverage: StatusReason[] }).coverage);
  assert.deepEqual([...told, ...untold].toSorted(), [...STATUS_REASONS].toSorted());
});

test("a refusal on the way is told like any other lost read, and is no recovery", () => {
  const refused = play(allUnread(steady(), "blocked_on_the_way", 0), 0, 60).moments;
  assert.ok(refused.at(-1)!.open.includes("a-6.no-data"));
  const before = play(allUnread(steady(), "token_invalid", 0), 0, 40);
  assert.ok(before.moments.at(-1)!.open.includes("a-6.reconnect"));
  const after = play(allUnread(steady(), "blocked_on_the_way", 41), 41, 90, { before: before.state, log: before.log });
  assert.deepEqual(after.moments.flatMap((one) => one.closed), []);
});

test("a new deploy that repairs the failures ends the problem, and the user hears it", () => {
  const broken: Traffic = (minute) => traffic(720, { ratio: 1 / 3, from: 0, until: 20 })(minute);
  const { moments } = play(steady({ functions: broken, more: [deploy(0), deploy(20)] }), 0, 60);
  const told = moments.flatMap((one) => one.open);
  assert.deepEqual([...new Set(told)], ["pc-7.deploy-regression"], "one trouble has one name");
  assert.ok(moments.every((one) => one.headlineKey !== "headline.unconfirmed"));
  const isOver = moments.flatMap((one) => one.notices.filter((notice) => notice.kind === "recovered").map(() => one.minute));
  assert.deepEqual(isOver, [31]);
});

test("a deploy does not confirm what can't be read at all", () => {
  const broken = steady({ functions: (minute) => (minute < 10 ? traffic(720, { ratio: 1 / 3, from: 0 })(minute) : null), more: [deploy(0), deploy(10)] });
  const finding = play(broken, 0, 40).moments.at(-1)!.findings.find((one) => one.ruleId === "pc-7.deploy-regression")!;
  assert.deepEqual([finding.status, finding.unconfirmedSince !== null], ["open", true]);
});

const supabaseIncident: IngestItem = { type: "event", kind: "provider.incident", id: "provider.incident:i1", sourceId: "i1", at: stamp(0), endAt: null, target: SUPABASE, itemId: "SB-7", severity: "warning", confidence: "confirmed",
  message: { key: "event.provider.incident", params: { node: { type: "node", value: SUPABASE } } } };

test("what could be checked is not called fine while a problem is open, seen by the user or not", () => {
  const world = allUnread(steady({ more: [supabaseIncident] }), "provider_error", 0, ["SB-1"]);
  for (const acknowledgeAt of [undefined, 20]) {
    const { moments } = play(world, 0, 60, { acknowledgeAt });
    assert.ok(moments.at(-1)!.open.includes("sb-7.provider-incident"));
    assert.deepEqual(moments.filter((one) => one.open.includes("sb-7.provider-incident") && one.headlineKey === "headline.some_unread").map((one) => one.minute), []);
  }
  const alone = play(allUnread(steady(), "provider_error", 0, ["SB-1"]), 0, 60).moments.at(-1)!;
  assert.equal(alone.headlineKey, "headline.some_unread", "the lost read itself is what the sentence says");
});

test("a problem that comes back names the deploy it came back with", () => {
  const twice: Traffic = (minute) => traffic(720, { ratio: (minute >= 0 && minute < 12) || minute >= 60 ? 1 / 3 : 0 })(minute);
  const { moments } = play(steady({ functions: twice, more: [deploy(0), deploy(60)] }), 0, 85);
  const times = moments.flatMap((one) => one.findings.filter(({ ruleId, status }) => ruleId === "pc-7.deploy-regression" && status === "open").map(({ title, reopened }) => [title.params!["time"]!.value, reopened].join(" ")));
  assert.deepEqual([...new Set(times)], [`${stamp(0)} 0`, `${stamp(60)} 1`]);
});

test("the hour is right when its cells have two lengths or its failures were not read", () => {
  const api = NODE.api;
  const cellsOf = (metric: string, from: number, stepSec: number, values: number[]): IngestItem => ({ type: "metric", metric, target: api, start: stamp(from), stepSec, values, quality: "measured" });
  const only = (more: IngestItem[]) => glanceAt(addItems(worldOf({ from: -60, to: 60, functions: quiet, auth: quiet, api: () => null }), more)).hour!;
  const pieces = (metric: string, value: number) => [cellsOf(metric, 0, 300, Array.from({ length: 10 }, () => value * 5)), cellsOf(metric, 50, 60, Array.from({ length: 10 }, () => value))];
  const mixed = only([...pieces("http.requests", 2), ...pieces("http.server_errors", 1)]);
  assert.deepEqual([mixed.stepSec, mixed.requests, mixed.failures], [300, Array.from({ length: 12 }, () => 10), 60]);
  const unread = only([cellsOf("http.requests", 0, 60, Array.from({ length: 60 }, () => 5)), cellsOf("http.server_errors", 59, 60, [0])]);
  assert.deepEqual([unread.requests.includes(null), unread.failures], [false, null]);
});

test("nothing is as usual where usually nobody comes", () => {
  const never: IngestItem = { type: "metric", metric: "http.requests", target: DATA_API, start: stamp(-DAYS * 24 * 60), stepSec: 1800, quality: "measured", values: Array.from({ length: DAYS * 48 }, () => 0) };
  const hour = glanceAt(steady({ api: (minute) => traffic(minute >= 0 ? 5040 : 0)(minute), more: [never] }), 60, []).hour!;
  assert.deepEqual([hour.usualPerMinute, hour.isAsUsual], [0, false]);
});

// ── Reading what was collected ──────────────────────────────────────

const longer = (metric: string, target: string, from: number, stepSec: number, values: (number | null)[], dims?: Record<string, string>): IngestItem =>
  ({ type: "metric", metric, target, ...(dims ? { dims } : {}), start: stamp(from), stepSec, values, quality: "measured" });
const holding = (...items: IngestItem[]): World => addItems(EMPTY, items);
const each = (length: number, value: number): number[] => Array.from({ length }, () => value);
const requestsIn = (world: World, minute: number, windowSec: number, agg: "sum" | "avg" | "max" = "sum", metric = "http.requests") =>
  readMetric(world, design.vocabulary, { metric, target: DATA_API }, { agg, windowSec, offsetSec: 0, now: timeOf(minute) });

test("a few minutes seen live do not hide the hour they are part of", () => {
  const hour = longer("http.requests", DATA_API, 0, 3600, [600]);
  assert.equal(requestsIn(holding(hour, count("http.requests", DATA_API, 50, each(10, 10))), 60, 3600), 600, "ten minutes");
  assert.equal(requestsIn(holding(hour, count("http.requests", DATA_API, 0, each(57, 11))), 60, 3600), 627, "57 of 60 minutes count themselves");
  assert.equal(requestsIn(holding(hour, count("http.requests", DATA_API, 12, each(48, 13))), 60, 3600), 624, "80 % are enough if the hour knows of nothing more");
  assert.equal(requestsIn(holding(hour, count("http.requests", DATA_API, 13, each(47, 13))), 60, 3600), 600, "a minute less is not");
  assert.equal(requestsIn(holding(hour, count("http.requests", DATA_API, 1, each(59, 10))), 60, 3600), 600, "the hour knows what came in the minute that is missing");
  assert.equal(requestsIn(holding(hour, count("http.requests", DATA_API, 0, each(60, 9))), 60, 3600), 540, "nothing is missing in the minutes");
  const cpu = [longer("host.cpu_ratio", DATA_API, 0, 3600, [0.9]), count("host.cpu_ratio", DATA_API, 12, each(48, 0.5))];
  assert.equal(requestsIn(holding(...cpu), 60, 3600, "max", "host.cpu_ratio"), 0.5, "a measurement is not a sum: the finer ones say more");
});

test("an hour that sticks out of the time asked about takes nothing away from the minutes inside it", () => {
  const world = holding(longer("http.requests", DATA_API, 0, 3600, [600]), count("http.requests", DATA_API, 55, each(10, 1)));
  assert.equal(requestsIn(world, 65, 600), 10);
  assert.equal(requestsIn(world, 60, 300), 5, "not even in the moment the hour is over");
});

test("half hours are a copy for the usual value and never hide an hour or the minutes", () => {
  const halves = longer("http.requests", DATA_API, 0, 1800, [1, 1]);
  assert.equal(requestsIn(holding(halves, longer("http.requests", DATA_API, 0, 3600, [600])), 60, 3600), 600);
  assert.equal(requestsIn(holding(halves, count("http.requests", DATA_API, 0, each(60, 5))), 60, 3600), 300);
  assert.equal(requestsIn(holding(halves), 60, 3600), 2);
});

test("a day gives way to its hours only when most of them were read", () => {
  const day = longer("http.requests", DATA_API, -360, 86400, [1000]);
  assert.equal(requestsIn(holding(day, longer("http.requests", DATA_API, -360, 3600, each(5, 1))), 1080, 86400), 1000);
  assert.equal(requestsIn(holding(day, longer("http.requests", DATA_API, -360, 3600, each(24, 1))), 1080, 86400), 24);
});

test("in an average an hour weighs more than a minute", () => {
  const world = holding(longer("host.cpu_ratio", DATA_API, 0, 3600, [0.2]), count("host.cpu_ratio", DATA_API, 1, each(60, 0.8)));
  assert.equal(Math.round(Number(requestsIn(world, 60, 7200, "avg", "host.cpu_ratio")) * 100), 50);
});

const shareBefore = (world: World, minute: number, atLeast = 100) => readShareBefore(world, design.vocabulary,
  { part: "http.server_errors", whole: "http.requests", target: DATA_API, beforeSec: 600, atLeast, withinSec: 86400, now: timeOf(minute) });

test("a share before is not known where nobody read the failures", () => {
  const requests = count("http.requests", DATA_API, 0, each(60, 10));
  assert.equal(shareBefore(holding(requests), 60), undefined);
  assert.equal(shareBefore(holding(requests, count("http.server_errors", DATA_API, 0, each(60, 0))), 60), 0);
  assert.equal(shareBefore(holding(requests, count("http.server_errors", DATA_API, 0, each(60, 1))), 60), 0.1);
  assert.equal(shareBefore(holding(requests, count("http.server_errors", DATA_API, 45, each(15, 0))), 60), undefined, "read for half of the time");
  assert.equal(shareBefore(holding(count("http.requests", DATA_API, 0, each(60, 0)), count("http.server_errors", DATA_API, 0, each(60, 0))), 60, 0), undefined, "no request has no share");
});

test("a list that was read to its end long ago can't say any more that nothing is there", () => {
  const list = (minute: number, complete: boolean, keys: string[]): IngestItem => ({
    type: "objects", set: "advisor.security", target: SUPABASE, asOf: stamp(minute), complete, objects: keys.map((key) => ({ key, groupKey: "g", level: "WARN", label: key })),
  });
  const world = holding(list(0, true, ["a"]), list(1440, false, ["b"]), list(3000, false, []));
  const at = (minute: number) => { const found = readObjects(world, "advisor.security", SUPABASE, timeOf(minute)); return found && [found.complete, found.objects.map((one) => one.key)]; };
  assert.deepEqual(at(2880), [true, ["a", "b"]], "two days");
  assert.deepEqual(at(3000), [false, ["a", "b"]], "longer");
});

const EDGE = NODE.edgeFunctions;
/** Edge Functions as a provider tells of them that gives one value an hour. */
const hourly = (from: number, requests: number[], failed: number[]): World => worldOf({ from: -240, to: 240, functions: traffic(720), api: traffic(1080), more: [
  listed("supabase.functions", { id: SUPABASE, provider: "supabase" }, timeOf(-240), ["supabase.edge_functions"]),
  { type: "coverage", itemId: "SB-6", target: EDGE, capability: "on", reading: "ok", reason: null, lastSuccessAt: stamp(0), lastAttemptAt: stamp(0), staleAfter: null },
  ...[["http.requests", requests], ["http.server_errors", failed], ["http.client_errors", requests.map(() => 0)]].map(([metric, values]) => longer(String(metric), EDGE, from, 3600, values as number[])),
] });

test("failures that come as one value an hour are seen at any minute of the next one", () => {
  const world = hourly(-240, each(4, 120), [0, 0, 0, 30]);
  for (const minute of [1, 15, 45, 59]) {
    const moment = play(world, minute, minute + 1).moments.at(-1)!;
    const state = moment.states.find((one) => one.target === EDGE)!;
    assert.notEqual(state.health, "ok", `minute ${minute}`);
    assert.deepEqual([state.summary.key, Object.values(state.summary.params ?? {}).map((one) => one.value)], ["summary.failed", [120, 30]], `minute ${minute}`);
  }
});

/** An hour that came as one value, or was partly seen live as well, and twenty good minutes after it. */
const EDGE_METRICS = ["http.requests", "http.server_errors", "http.client_errors"];
const cardAfter = (hours: number[], live: { from: number; values: number[][] }, minute: number, byHour = EDGE_METRICS) => {
  const world = addItems(hourly(-60, [], []), [
    ...EDGE_METRICS.flatMap((metric, i) => (byHour.includes(metric) ? [longer(metric, EDGE, 0, 3600, [hours[i]!])] : [count(metric, EDGE, 0, each(60, hours[i]! / 60))])),
    ...EDGE_METRICS.flatMap((metric, i) => (byHour.includes(metric) || live.from >= 60 ? [count(metric, EDGE, live.from, live.values[i]!)] : [])),
  ]);
  const { summary, health, verdict } = play(world, minute, minute + 1).moments.at(-1)!.states.find((one) => one.target === EDGE)!;
  return { key: summary.key, values: Object.values(summary.params ?? {}).map((one) => one.value), health, verdict };
};
const TWENTY_GOOD = { from: 60, values: [each(20, 20), each(20, 0), each(20, 0)] };

test("an hour in one value that sticks out of the last hour is not counted as read", () => {
  for (const failed of [30, 100]) {
    const card = cardAfter([120, failed, 0], TWENTY_GOOD, 80);
    assert.deepEqual([card.key, card.values], ["summary.requests_part", [1200, 400]], `${failed} failed`);
  }
});

test("failures of an hour are told although most of its minutes were read and show none", () => {
  const card = cardAfter([120, 30, 0], { from: 12, values: [each(48, 2), each(48, 0), each(48, 0)] }, 60);
  assert.deepEqual([card.key, card.values], ["summary.failed", [120, 30]]);
  assert.notEqual(card.health, "ok");
});

test("requests are not said to be fine while their failures come only by the hour", () => {
  const card = cardAfter([120, 100, 0], { from: 60, values: [each(20, 20), [], each(20, 0)] }, 80, ["http.server_errors"]);
  assert.deepEqual([card.key, card.health, card.verdict], ["summary.unavailable", "unknown", "unavailable"]);
});

test("five minutes of a place that gives one value an hour hold that value, not nothing", () => {
  const world = hourly(-240, each(4, 120), [0, 0, 0, 30]);
  const { requests, serverErrors } = seen({ world, vocabulary: design.vocabulary, now: timeOf(15) }, EDGE, 300);
  assert.deepEqual([requests, serverErrors], [120, 30]);
});

test("a place that gives one value an hour is not told to be quiet between two of them", () => {
  const state = play(hourly(-240, each(4, 120), each(4, 0)), 30, 31).moments.at(-1)!.states.find((one) => one.target === EDGE)!;
  assert.ok(!["summary.quiet", "summary.unavailable"].includes(state.summary.key), state.summary.key);
});

test("database errors that were read twice are counted once", () => {
  const twice = [0, 1].flatMap(() => [count("db.errors", DATABASE, 0, each(60, 6)), count("db.errors", DATABASE, 0, each(60, 6), { sqlstate: "23505" }), count("db.errors", DATABASE, 0, each(60, 0), { sqlstate: "42501" })]);
  const others = [count("db.errors", DATABASE, 0, each(60, 6)), count("db.errors", DATABASE, 0, each(60, 6), { sqlstate: "42501" }), count("db.errors", DATABASE, 0, each(60, 0), { sqlstate: "23505" })];
  const reasonOf = (more: IngestItem[]) => stateOf(last(steady({ more })), DATABASE)[3];
  assert.equal(reasonOf(others), "no_rule");
  assert.equal(reasonOf(twice), null);
  // Half of the errors are duplicates. Counting those twice would hide the other half.
  const mixed = [count("db.errors", DATABASE, 0, each(60, 12)), ...[0, 1].map(() => count("db.errors", DATABASE, 0, each(60, 6), { sqlstate: "23505" }))];
  assert.equal(reasonOf(mixed), "no_rule");
});

test("a place first used today tells its one failure", () => {
  const once: Traffic = (minute) => ({ requests: minute >= 0 && minute < 50 ? 1 : 0, errors: minute === 20 ? 1 : 0 });
  const world = worldOf({ from: -240, to: 120, functions: traffic(720), api: traffic(1080), auth: once });
  const news: IngestItem = { type: "event", id: "place.first_seen:x", kind: "place.first_seen", sourceId: "x", at: stamp(0), endAt: stamp(0), target: NODE.auth, itemId: null, severity: "info", confidence: "confirmed", message: { key: "event.place.first_seen" } };
  const input = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules, registry: design.registry, world: addItems(world, [news]), now: timeOf(60), dayStart: timeOf(-60) };
  const state = statesOf(input, [], {}).find((one) => one.target === NODE.auth)!;
  assert.deepEqual([state.summary.key, Object.values(state.summary.params ?? {}).map((one) => one.value)], ["summary.requests_failed", [50, 1]]);
});

test("what nobody tried to read is not told as a failed reading, and the project that was read is not blamed", () => {
  const sites = steady().topology.nodes.filter((one) => one.kind === "vercel.site" || one.kind === "vercel.functions").map((one) => one.id);
  for (const [capability, reason, key] of [["unsupported", "not_built", "headline.partly_unread"], ["on", "not_connected", "headline.partly_unread"], ["on", "provider_error", "headline.unknown_where"]] as const) {
    const world = steady({ functions: () => null as never });
    const without = addItems(world, world.coverage.filter((row) => sites.includes(row.target))
      .map(({ since: _, ...row }) => ({ ...row, capability, reading: capability === "on" ? "unavailable" as const : null, reason, lastAttemptAt: stamp(0) })));
    const input = { ...design, texts: design.texts.ko, rulesOff: [], acks: {}, world: { ...without, series: [] }, now: timeOf(1), dayStart: timeOf(-60) };
    const { tone, message, detail } = headlineOf(input, [], statesOf(input, [], {}));
    assert.deepEqual([tone, message.key, detail!.key], ["unknown", "headline.unknown", key], reason);
    assert.ok(sites.includes(String(detail!.params!.node!.value)), reason);
  }
});

test("a problem that comes back later leaves its earlier time in the timeline", () => {
  const status = (at: number, value: string) => fact("supabase.project_status", SUPABASE, value, timeOf(at));
  const given = (at: number, ingest: IngestItem[]) => ({ atMs: 0, asOf: stamp(at), caption: { ko: "", en: "" }, ingest });
  const { coverage } = steady();
  const first = [...baseline(design.registry, timeOf(-10), false), ...coverage.map(({ since: _, ...row }): IngestItem => ({ ...row, staleAfter: null }))];
  const steps = [given(0, [...first, status(0, "INACTIVE")]), given(30, [status(30, "ACTIVE_HEALTHY")]), given(60, []), given(150, [status(150, "INACTIVE")]), given(160, [])] as never;
  const shown = momentsOf(steps, design).map((moment) => shownAt(moment).timeline.filter((one) => one.findingId?.startsWith("sb-1.project-stopped")).map((one) => [one.kind, one.at]));
  assert.equal(shown[2]!.length, 2);
  assert.deepEqual(shown[4]!.slice(1), shown[2], "the first time is told as before");
  assert.deepEqual(shown[4]!.map(([kind]) => kind), ["finding.opened", "finding.resolved", "finding.opened"]);
});

test("a problem that stood behind another one is not told later as if it had been shown", () => {
  const given = (at: number, ingest: IngestItem[]) => ({ atMs: 0, asOf: stamp(at), caption: { ko: "", en: "" }, ingest });
  const at = (minute: number, status: string, healthy: number): IngestItem[] => [
    fact("supabase.project_status", SUPABASE, status, timeOf(minute)),
    { type: "metric", metric: "service.healthy", target: NODE.auth, start: stamp(minute - 15), stepSec: 300, values: [healthy, healthy, healthy], quality: "measured" },
  ];
  const { coverage } = steady();
  const first = [...baseline(design.registry, timeOf(-10), false), ...coverage.map(({ since: _, ...row }): IngestItem => ({ ...row, staleAfter: null }))];
  // The project stands still, and so does the sign-in. Much later only the sign-in fails.
  const steps = [given(0, [...first, ...at(0, "INACTIVE", 0)]), given(20, at(20, "ACTIVE_HEALTHY", 1)), given(150, at(150, "ACTIVE_HEALTHY", 0)), given(160, [])] as never;
  const shown = momentsOf(steps, design).map((moment) => shownAt(moment).timeline.filter((one) => one.findingId?.startsWith("sb-1.service-down")).map((one) => one.kind));
  assert.deepEqual(shown, [[], [], ["finding.opened"], ["finding.opened"]]);
});

// ── Several collectors, one item ────────────────────────────

const itemOf = (id: string) => design.registry.items.find((one) => one.id === id)!;
const answered = (minute: number, more: Partial<Answer> = {}): Answer =>
  ({ capability: "on", reading: "ok", reason: null, lastSuccessAt: stamp(minute), lastAttemptAt: stamp(minute), staleAfter: stamp(minute + 10), ...more });
const failed = (reason: Answer["reason"]): Answer => answered(5, { reading: "unavailable", reason, lastSuccessAt: stamp(0) });

test("only the collectors that decide can make an item unread", () => {
  const api = (answers: Record<string, Answer>) => readingOf(itemOf("SB-4"), DATA_API, answers);
  const others = { "supabase.logs.repeats": failed("timeout"), "supabase.usage_recent": failed("rate_limited") };
  assert.equal(api({ "supabase.logs.edge": answered(5), ...others }).reading, "ok");
  const lost = api({ "supabase.logs.edge": failed("timeout"), "supabase.logs.repeats": answered(5), "supabase.usage_recent": answered(5) });
  assert.deepEqual([lost.reading, lost.reason], ["unavailable", "timeout"], "the counts say nothing about failures");
});

test("an item that needs two collectors is as good as the worse of them", () => {
  const disk = (answers: Record<string, Answer>) => readingOf(itemOf("DB-6"), DATA_API, answers);
  assert.deepEqual([disk({ "supabase.disk": answered(5) }).reading, disk({ "supabase.disk": answered(5) }).reason], ["unavailable", "not_checked_yet"]);
  const half = disk({ "supabase.disk": answered(5), "supabase.readonly": failed("provider_error") });
  assert.deepEqual([half.reading, half.reason], ["unavailable", "provider_error"]);
  const both = disk({ "supabase.disk": answered(2), "supabase.readonly": answered(7) });
  assert.deepEqual([both.reading, both.lastSuccessAt, both.lastAttemptAt, both.staleAfter], ["ok", stamp(2), stamp(7), stamp(12)], "as old as the older one");
  const denied = answered(5, { capability: "needs_setup", reading: null, reason: "missing_permission", missingPermissions: ["Read-only mode"], lastSuccessAt: null });
  const locked = disk({ "supabase.disk": answered(5), "supabase.readonly": denied });
  assert.deepEqual([locked.capability, locked.reading, locked.missingPermissions, locked.lastSuccessAt], ["needs_setup", null, ["Read-only mode"], null]);
});

test("a missing permission speaks before every other reason", () => {
  const denied = answered(5, { capability: "needs_setup", reading: null, reason: "missing_permission", missingPermissions: ["Organizations"], lastSuccessAt: null });
  const of = (first: Answer, second: Answer) => readingOf(itemOf("OP-4"), DATABASE, { "supabase.organization": first, "supabase.backups": second });
  for (const other of [answered(5), failed("provider_error"), failed("not_checked_yet"), denied]) {
    for (const { reason, missingPermissions } of [of(other, denied), of(denied, other)]) assert.deepEqual([reason, missingPermissions], ["missing_permission", ["Organizations"]], other.reason ?? "read");
  }
});

test("a key that is no longer good speaks before a missing permission, and what was not tried comes last", () => {
  const denied = answered(5, { capability: "needs_setup", reading: null, reason: "missing_permission", missingPermissions: ["Organizations"] });
  const of = (first: Answer, second: Answer) => readingOf(itemOf("OP-4"), DATABASE, { "supabase.organization": first, "supabase.backups": second }).reason;
  for (const reason of ["token_invalid", "token_expired"] as const) assert.deepEqual([of(denied, failed(reason)), of(failed(reason), denied)], [reason, reason]);
  assert.deepEqual([of(failed("not_checked_yet"), failed("timeout")), of(failed("timeout"), failed("provider_error"))], ["timeout", "timeout"]);
});

test("an item that does not apply is not called unread", () => {
  const free = answered(5, { capability: "not_applicable", reading: null, reason: "plan_free", staleAfter: null });
  const backups = readingOf(itemOf("OP-4"), DATA_API, { "supabase.organization": free, "supabase.backups": failed("provider_error") });
  assert.deepEqual([backups.capability, backups.reason], ["not_applicable", "plan_free"]);
});

test("an old answer cannot hide behind a collector that does not decide", () => {
  const without = (id: string, readBy: string[]) => checkRegistry({ ...design, registry: { ...design.registry, items: design.registry.items.map((one) => (one.id === id ? { ...one, readBy } : one)) } });
  assert.deepEqual(checkRegistry(design), []);
  for (const [id, readBy] of [["DB-6", ["supabase.disk"]], ["OP-1", ["vercel.project"]], ["SB-4", []], ["SB-4", ["supabase.metrics"]]] as const) assert.notDeepEqual(without(id, [...readBy]), [], id);
});

test("a minute that is not over yet was not read, also where the values come back after a silence", () => {
  const isSilent = (minute: number) => minute < 60;
  const world = worldOf({ from: -240, to: 120, functions: (minute) => (isSilent(minute) ? null : { requests: 1, errors: 0 }) });
  const readAt = (sec: number) => lastHour({ world, vocabulary: design.vocabulary, now: timeOf(60) + sec }, "http.requests", FUNCTIONS).readSec;
  assert.deepEqual([readAt(0), readAt(59), readAt(60), readAt(125)], [0, 0, 60, 120]);
});
