// 검사 스크립트와 규칙 엔진이 제 일을 하는지 본다. 일부러 틀린 자료를 넣어 잡히는지도 확인한다.
//   node --test selftest.ts

import assert from "node:assert/strict";
import { test } from "node:test";
import type { IngestItem, InventoryObject, MetricSeries } from "../../docs/stage1/contracts/ingest.ts";
import type { Rule } from "../../docs/stage1/contracts/rules.ts";
import { evaluate } from "./lib/conditions.ts";
import { checkCollectors, checkRules, checkTexts } from "./lib/cross.ts";
import { backupReads, baseline, byMinute, coverage, deployed, DemoData, NODE, SUPABASE, topology } from "./lib/demo-data.ts";
import type { Answers } from "./lib/conditions.ts";
import { fold, tick, visibleFindings, type EngineState } from "./lib/engine.ts";
import { formatMessage, formatParam } from "./lib/format.ts";
import { headlineOf, statesOf } from "./lib/home.ts";
import { checkPromises, sceneNames } from "./lib/promises.ts";
import { withoutAppTexts } from "./lib/app-texts.ts";
import { demoMessages } from "./lib/demo-messages.ts";
import { advanceTo, compareWithEngine, engineOf, momentsOf, shownAt, type Moment, type Shown } from "./lib/replay.ts";
import { fineWithFew } from "./lib/state-check.ts";
import { learningDaysLeft } from "./lib/monitor.ts";
import { trendOf } from "./lib/trend.ts";
import { carriedDifferences, combinationsOf, press, unitsOf } from "./lib/touched.ts";
import { check, type Schemas } from "./lib/json-schema.ts";
import { jsonFiles, loadDemos, loadDesign, readJson, type Design } from "./lib/load.ts";
import { addItems, EMPTY, readMetric, readObjects, readUsual, seconds, type World } from "./lib/world.ts";

const design = loadDesign();
const START = seconds("2026-12-15T06:00:00Z");

function engineFor(world: World, rules: Rule[] = design.rules) {
  return { world, vocabulary: design.vocabulary, texts: design.texts.ko, rules };
}

const stamp = (time: number): string => new Date(time * 1000).toISOString().replace(".000Z", "Z");

/** 배포 뒤 함수가 30% 실패해 PC-7이 열린 상태 */
function regression(): { world: World; state: EngineState; at: number } {
  const data = new DemoData(23);
  const at = START + 720;
  const world = addItems(addItems(EMPTY, [...baseline(design.registry, START, false), ...data.history(START)]),
    [deployed("t", START + 60), ...data.span(START + 60, at, 60, { functionErrorRatio: 0.3 })]);
  return { world, state: run(world, START, at), at };
}

function run(world: World, from: number, to: number, state: EngineState = {}): EngineState {
  let current = state;
  for (let now = from; now <= to; now += 60) current = tick(engineFor(world), current, now);
  return current;
}

function openRules(world: World, state: EngineState): string[] {
  return visibleFindings(engineFor(world), state).filter((one) => one.status === "open").map((one) => one.ruleId);
}

function healthyWorld(): World {
  return addItems(EMPTY, [...baseline(design.registry, START, false), ...new DemoData(1).history(START)]);
}

function withRule(id: string, change: (rule: Rule) => Rule): Design {
  return { ...design, rules: design.rules.map((rule) => (rule.id === id ? change(rule) : rule)) };
}

test("형식 검사: 모르는 칸, 빠진 칸, 틀린 값을 잡는다", () => {
  const schemas: Schemas = Object.fromEntries(jsonFiles("contracts/schema").map((path) => [path.split("/").at(-1)!, readJson(path)]));
  const item = (value: unknown) => check("ingest.schema.json", "IngestItem", value, schemas).length;
  const good: IngestItem = { type: "fact", fact: "supabase.plan", target: SUPABASE, value: "free", at: "2026-12-15T06:00:00Z" };
  assert.equal(item(good), 0);
  assert.notEqual(item({ ...good, token: "x" }), 0);
  assert.notEqual(item({ ...good, at: undefined }), 0);
  assert.notEqual(item({ ...good, at: "어제" }), 0);
});

test("교차 검사: 없는 지표, 없는 번역, 토큰을 엉뚱한 곳에 보내는 정의를 잡는다", () => {
  const wrongMetric = withRule("db-7.cpu", (rule) => ({ ...rule, values: { ...rule.values, extra: { metric: "없는.지표", agg: "sum", windowSec: 60 } } }));
  assert.ok(checkRules(wrongMetric).some((error) => error.includes("없는.지표")));
  const wrongTitle = withRule("db-7.cpu", (rule) => ({ ...rule, title: { key: "rule.none.title" } }));
  assert.ok(checkRules(wrongTitle).some((error) => error.includes("번역이 없는 키")));
  const { ["ui.close"]: _, ...en } = design.texts.en;
  assert.ok(checkTexts({ ...design, texts: { ...design.texts, en: { ...en, "node.client": "{x}" } } }).length > 0);
  const leaking = design.collectors.map((one) => (one.id === "probe.site" ? { ...one, auth: "supabase_token" as const } : one));
  assert.ok(checkCollectors({ ...design, collectors: leaking }).some((error) => error.includes("보낼 수 없다")));
});

test("읽는 간격이 모름 기준보다 긴 수집 정의를 잡는다(7-5)", () => {
  const at = design.collectors.findIndex((one) => one.outputs.metrics?.length && (one.schedule.hiddenSec ?? 0) < 600);
  const collectors = design.collectors.map((one, i) => (i === at ? { ...one, schedule: { ...one.schedule, hiddenSec: 7200 } } : one));
  assert.deepEqual(checkCollectors(design).filter((error) => error.includes("모름이 된다")), []);
  assert.equal(checkCollectors({ ...design, collectors }).filter((error) => error.includes("모름이 된다")).length, 1);
});

test("몇 분 동안의 값인지 알 수 없는 근거를 잡는다(10-7)", () => {
  const rules = design.rules.map((rule) => (rule.id === "a-10.failing-now" ? { ...rule, values: { ...rule.values, errorsTen: { shareBefore: ["http.server_errors", "http.requests"] as [string, string], beforeSec: 3600, atLeast: 20, withinSec: 86400 } } } : rule));
  assert.deepEqual(checkRules(design).filter((error) => error.includes("몇 분 동안")), []);
  assert.ok(checkRules({ ...design, rules }).some((error) => error.includes("errorsTen이(가) 몇 분 동안")));
});

test("규칙이나 장면을 하나라도 지우면 약속 검사가 잡는다", () => {
  const p0 = [...design.promises.promises.map((one) => one.item), ...design.promises.outside.flatMap((one) => one.items)];
  const scenes = sceneNames();
  assert.deepEqual(checkPromises(design, p0, scenes), []);
  for (const { id } of design.rules) assert.ok(checkPromises({ ...design, rules: design.rules.filter((rule) => rule.id !== id) }, p0, scenes).length > 0, id);
  for (const scene of new Set(design.promises.promises.flatMap((one) => one.scenes))) {
    const left = scenes.filter((name) => name !== scene && !name.startsWith(`${scene} `));
    assert.ok(checkPromises(design, p0, left).length > 0, scene);
  }
});

test("조건은 참, 거짓, 모름을 구분한다", () => {
  const both = { all: [{ value: "a", gte: 1 }, { value: "b", gte: 1 }] };
  assert.equal(evaluate(both, { a: 0, b: undefined }), false);
  assert.equal(evaluate(both, { a: 1, b: undefined }), undefined);
  assert.equal(evaluate({ any: both.all }, { a: 1, b: undefined }), true);
  assert.equal(evaluate({ not: { value: "a", gte: 1 } }, { a: undefined }), undefined);
});

test("에러가 난 분은 1분 칸에서만 세고, 더 긴 칸이면 모른다고 한다", () => {
  const minutes = (stepSec: number, values: number[]) => {
    const world = addItems(EMPTY, [{ type: "metric", metric: "http.server_errors", target: NODE.api, start: "2026-12-15T06:00:00Z", stepSec, values, quality: "measured" }]);
    return readMetric(world, design.vocabulary, { metric: "http.server_errors", target: NODE.api }, { agg: "minutes", windowSec: 600, offsetSec: 0, now: START + 600 });
  };
  assert.equal(minutes(60, [0, 0, 0, 2, 1, 1, 0, 0, 0, 5]), 4);
  assert.equal(minutes(300, [0, 5]), undefined);
});

test("구간의 80%를 못 읽으면 합계를 0이 아니라 모름으로 돌려준다", () => {
  const values = [1, 1, 1, 1, null, null, null, 1, 1, 1];
  const world = addItems(EMPTY, [{ type: "metric", metric: "http.requests", target: NODE.api, start: "2026-12-15T06:00:00Z", stepSec: 60, values, quality: "measured" }]);
  const read = (windowSec: number) => readMetric(world, design.vocabulary, { metric: "http.requests", target: NODE.api }, { agg: "sum", windowSec, offsetSec: 0, now: START + 600 });
  assert.equal(read(600), undefined);
  assert.equal(read(180), 3);
});

test("7일이 안 되면 평소값 대신 배우는 중이라고 답한다", () => {
  const week = (days: number) => addItems(EMPTY, [{ type: "metric", metric: "http.requests", target: NODE.api, start: new Date((START - days * 86400) * 1000).toISOString().replace(".000Z", "Z"), stepSec: 1800, values: Array.from({ length: days * 48 }, () => 60), quality: "measured" }]);
  const read = (days: number) => readUsual(week(days), design.vocabulary, { metric: "http.requests", target: NODE.api }, { windowSec: 1800, now: START });
  assert.equal(read(5), "learning");
  assert.deepEqual(read(9), { value: 60 });
});

test("건강한 서비스에서는 아무 문제도 나오지 않는다", () => {
  const world = healthyWorld();
  assert.deepEqual(openRules(world, run(world, START - 600, START)), []);
});

test("데이터가 끊기면 열린 문제를 닫지 않고, 화면은 확인 불가로 바뀐다", () => {
  const { world: broken, state: opened } = regression();
  assert.deepEqual(openRules(broken, opened), ["pc-7.deploy-regression"]);

  const rows = coverage(design.registry, START + 720, false).map((row) => (row.itemId === "AP-4" ? { ...row, reading: "unavailable" as const, reason: "network_down" as const } : row));
  const cut = addItems(broken, rows);
  const later = run(cut, START + 780, START + 4000, opened);
  assert.ok(openRules(cut, later).includes("pc-7.deploy-regression"));

  const quiet = addItems(healthyWorld(), rows);
  const input = { ...engineFor(quiet), registry: design.registry, now: START };
  const states = statesOf(input, [], {});
  assert.equal(states.find((state) => state.target === NODE.functions)?.health, "unknown");
  assert.equal(headlineOf(input, [], states).tone, "unknown");
});

test("함수가 없는 서비스에서는 함수 규칙이 돌지 않는다", () => {
  // 배포를 두 번 이어서 온전히 읽었는데 함수가 없었다.
  const world = addItems(healthyWorld(), [...topology(START, false), ...topology(START + 60, false)]);
  assert.ok(!Object.keys(run(world, START, START)).some((key) => key.includes(NODE.functions)));
});

test("장애로 요청이 끊기면 정상으로 돌아왔다고 닫지 않는다", () => {
  const { world, state, at } = regression();
  const zeros = Array.from({ length: 60 }, () => 0);
  const silent = addItems(world, ["http.requests", "http.server_errors"].map((metric): IngestItem =>
    ({ type: "metric", metric, target: NODE.functions, start: stamp(at), stepSec: 60, values: zeros, quality: "measured" })));
  const later = run(silent, at + 60, at + 3600, state);
  assert.ok(openRules(silent, later).includes("pc-7.deploy-regression"));
});

test("흐름도에서 사라진 대상의 문제는 닫고 하루 뒤 잊는다", () => {
  const { world, state, at } = regression();
  const gone = addItems(world, [...topology(at, false), ...topology(at + 60, false)]);
  const key = Object.keys(state).find((one) => one.startsWith("pc-7") && state[one]!.finding)!;
  const next = tick(engineFor(gone), state, at + 60);
  assert.equal(next[key]?.finding?.status, "resolved");
  assert.equal(next[key]?.finding?.recovery, null, "대상이 사라졌을 뿐인데 정상으로 돌아왔다고 말하면 안 된다");
  assert.equal(tick(engineFor(gone), next, at + 2 * 86400)[key], undefined);
});

/** 심하게 실패하다가(위험) 조금 나아지고(주의) 끝나는 배포 문제 */
function easedRegression(): { world: World; eased: EngineState; settled: EngineState } {
  const { world, state, at } = regression();
  const data = new DemoData(29);
  const better = addItems(world, data.span(at, at + 720, 60, { functionErrorRatio: 0.03 }));
  const eased = run(better, at + 60, at + 720, state);
  const calm = addItems(better, data.span(at + 720, at + 2700, 60, {}));
  return { world: calm, eased, settled: run(calm, at + 780, at + 2700, eased) };
}

const deployFinding = (state: EngineState) => Object.values(state).find((entry) => entry.finding?.ruleId === "pc-7.deploy-regression")?.finding;

test("문제가 가라앉아도 가장 높았던 등급을 기억한다", () => {
  const { eased, settled } = easedRegression();
  assert.equal(deployFinding(eased)?.peakSeverity, "critical");
  assert.equal(deployFinding(settled)?.status, "resolved");
  assert.equal(deployFinding(settled)?.peakSeverity, "critical");
});

test("끝난 문제는 원래 제목이 아니라 끝났다는 문장으로 말한다", () => {
  const { eased, settled } = easedRegression();
  assert.equal(deployFinding(eased)?.recovery, null);
  assert.equal(deployFinding(settled)?.recovery?.key, "rule.pc-7.deploy-regression.resolved");
});

/** 규칙 하나만 돌린다. 처음 상태로 문제를 연 뒤 다른 상태로 바꾸고 지켜본 결과를 돌려준다. */
function closingOf(ruleId: string, first: IngestItem[], then: IngestItem[], watchSec = 1200) {
  const rules = design.rules.filter((rule) => rule.id === ruleId);
  const go = (world: World, from: number, to: number, state: EngineState = {}) => {
    let current = state;
    for (let now = from; now <= to; now += 60) current = tick(engineFor(world, rules), current, now);
    return current;
  };
  const before = addItems(healthyWorld(), first);
  const opened = go(before, START, START + 120);
  const find = (state: EngineState) => Object.values(state).find((entry) => entry.finding)?.finding;
  assert.equal(find(opened)?.status, "open", `${ruleId}이(가) 열리지 않았다`);
  return find(go(addItems(before, then), START + 180, START + 180 + watchSec, opened));
}

const factOf = (fact: string, target: string, value: string | null, at: number): IngestItem => ({ type: "fact", fact, target, value, at: stamp(at) });
const gauge = (metric: string, target: string, value: number, from: number, minutes = 30): IngestItem =>
  ({ type: "metric", metric, target, start: stamp(from), stepSec: 60, values: Array.from({ length: minutes }, () => value), quality: "measured" });

test("멈춘 프로젝트가 복구에 실패하면 다시 켜졌다고 말하지 않는다", () => {
  const status = (value: string, at: number) => [factOf("supabase.project_status", SUPABASE, value, at)];
  const stopped = status("INACTIVE", START);
  assert.equal(closingOf("sb-1.project-stopped", stopped, status("RESTORE_FAILED", START + 150))?.recovery, null);
  assert.ok(closingOf("sb-1.project-stopped", stopped, status("ACTIVE_HEALTHY", START + 150))?.recovery);
  assert.equal(closingOf("sb-1.project-unhealthy", status("RESTORING", START), status("INACTIVE", START + 150))?.recovery, null);
});

test("내 인터넷이 끊겼다고 죽은 사이트가 다시 열렸다고 말하지 않는다", () => {
  const down = [gauge("probe.control_ok", NODE.client, 1, START - 600, 40), gauge("probe.ok", NODE.site, 0, START - 300, 40), factOf("probe.failure", NODE.site, "connect", START)];
  const offline = [gauge("probe.control_ok", NODE.client, 0, START + 120)];
  assert.equal(closingOf("in-1.site-down", down, offline)?.status, "open");
  const back = closingOf("in-1.site-down", down, [gauge("probe.ok", NODE.site, 1, START + 120), factOf("probe.failure", NODE.site, null, START + 150)]);
  assert.equal(back?.status, "resolved");
  assert.ok(back?.recovery);
});

test("글자가 빠졌던 사이트가 아예 죽으면 글자가 돌아왔다고 말하지 않는다", () => {
  const wrong = [gauge("probe.ok", NODE.site, 0, START - 300, 40), factOf("probe.failure", NODE.site, "keyword", START)];
  const dead = closingOf("in-1.wrong-content", wrong, [factOf("probe.failure", NODE.site, "connect", START + 150)]);
  assert.deepEqual([dead?.status, dead?.recovery], ["resolved", null]);
});

test("배포 실패는 새 배포가 연결됐을 때만 끝났다고 말한다", () => {
  const event = (kind: "deployment.failed" | "deployment.live", time: number): IngestItem => ({ ...deployed("x", time), kind, id: `${kind}:x` } as IngestItem);
  const failed = [event("deployment.failed", START)];
  assert.equal(closingOf("op-1.deploy-failed", failed, [], 4200)?.recovery, null);
  assert.ok(closingOf("op-1.deploy-failed", failed, [event("deployment.live", START + 900)], 4200)?.recovery);
});

test("못 읽는 까닭만 바뀌었을 때 다시 읽는다고 말하지 않는다", () => {
  const rows = (reason: "token_expired" | "network_down") => coverage(design.registry, START, false).filter((row) => row.itemId === "SB-1")
    .map((row): IngestItem => ({ ...row, reading: "unavailable", reason }));
  assert.equal(closingOf("a-6.reconnect", rows("token_expired"), rows("network_down"))?.recovery, null);
  assert.ok(closingOf("a-6.reconnect", rows("token_expired"), coverage(design.registry, START + 150, false))?.recovery);
});

test("끝났다는 문장이 없는 규칙을 잡는다", () => {
  const { ["rule.db-7.cpu.resolved"]: _, ...ko } = design.texts.ko;
  assert.ok(checkRules({ ...design, texts: { ...design.texts, ko } }).some((error) => error.includes("rule.db-7.cpu.resolved")));
});

test("유료 플랜에서도 백업이 늦으면 알린다", () => {
  const paid = coverage(design.registry, START, false).map((row): IngestItem =>
    row.itemId === "SB-2" ? { ...row, capability: "not_applicable", reading: null, reason: "plan_not_free" }
      : row.itemId === "OP-4" ? { ...row, capability: "on", reading: "ok", reason: null } : row);
  const world = addItems(healthyWorld(), [...paid,
    { type: "fact", fact: "supabase.plan", target: SUPABASE, value: "pro", at: stamp(START) },
    { type: "metric", metric: "backup.age_hours", target: SUPABASE, start: stamp(START), stepSec: 3600, values: [80], quality: "measured" }]);
  assert.ok(openRules(world, run(world, START, START + 60)).includes("pc-14.backup-late"));
});

test("같은 구간을 다시 받거나 합친 값이 함께 있어도 두 번 세지 않는다", () => {
  const one = (stepSec: number, values: number[]): IngestItem =>
    ({ type: "metric", metric: "http.requests", target: NODE.api, start: stamp(START), stepSec, values, quality: "measured" });
  const minutes = Array.from({ length: 60 }, () => 2);
  const world = addItems(addItems(EMPTY, [one(60, minutes), one(3600, [120])]), [one(60, minutes)]);
  const query = { metric: "http.requests", target: NODE.api };
  assert.equal(readMetric(world, design.vocabulary, query, { agg: "sum", windowSec: 3600, offsetSec: 0, now: START + 3600 }), 120);
});

const lint = (key: string, level: InventoryObject["level"]): InventoryObject => ({ key, groupKey: "rls_disabled_in_public", level, label: key });
const advisors = (time: number, complete: boolean, objects: InventoryObject[]): IngestItem =>
  ({ type: "objects", set: "advisor.security", target: SUPABASE, asOf: stamp(time), complete, objects });

test("일부만 읽은 목록 때문에 대상이 사라진 것으로 보지 않는다", () => {
  const world = addItems(EMPTY, [advisors(START, true, [lint("a", "ERROR"), lint("b", "ERROR")]), advisors(START + 60, false, [lint("b", "ERROR")])]);
  assert.equal(readObjects(world, "advisor.security", SUPABASE, START + 60)?.objects.length, 2);
  assert.equal(readObjects(world, "advisor.security", SUPABASE, START + 3 * 86400), undefined);
});

test("모두 의도했다고 답하면 접고, 등급이 오르면 다시 묻는다", () => {
  const world = addItems(healthyWorld(), [advisors(START, true, [lint("a", "ERROR")])]);
  const opened = run(world, START, START);
  const status = (level: InventoryObject["level"]): string | undefined => {
    const answers: Answers = { "advisor.security|a": { answer: "intended", level, at: stamp(START) } };
    const next = tick({ ...engineFor(world), answers }, opened, START + 60);
    return Object.values(next).find((entry) => entry.finding?.ruleId === "pc-10.open-data")?.finding?.status;
  };
  assert.equal(status("ERROR"), "accepted");
  assert.equal(status("WARN"), "open");
});

/** 인증서가 곧 끝나는 서비스. 미리 챙길 일이고 남은 날이 줄면 위험으로 오른다. */
function expiring(daysLeft: number, at: number): IngestItem {
  return { type: "metric", metric: "tls.days_left", target: NODE.site, start: stamp(at), stepSec: 60, values: Array.from({ length: 30 }, () => daysLeft), quality: "measured" };
}

const certOf = (state: EngineState) => Object.values(state).find((entry) => entry.finding?.ruleId === "in-2.cert-expiring")?.finding;

test("접어 둔 일은 홈의 문장과 노드에서 빠지고, 꺼내면 돌아온다", () => {
  const world = addItems(healthyWorld(), [expiring(10, START - 300)]);
  const opened = run(world, START, START + 120);
  const id = certOf(opened)!.id;
  const homeOf = (state: EngineState) => {
    const input = { ...engineFor(world), registry: design.registry, now: START + 120 };
    const findings = visibleFindings(input, state);
    const states = statesOf(input, findings, state);
    return { detail: headlineOf(input, findings, states).detail?.key, site: states.find((one) => one.target === NODE.site) };
  };
  const folded = tick(engineFor(world), fold(opened, id, true, START + 120), START + 180);
  assert.deepEqual([homeOf(opened).detail, homeOf(opened).site?.health], ["headline.todo", "info"]);
  assert.deepEqual([homeOf(folded).detail, homeOf(folded).site?.health], [undefined, "ok"]);
  assert.deepEqual(homeOf(folded).site?.findingIds, [id], "노드 카드에서는 접어 둔 일도 찾을 수 있어야 한다");
  assert.equal(homeOf(fold(folded, id, false, START + 180)).detail, "headline.todo");
});

test("접어 둔 일도 등급이 오르면 저절로 다시 나온다", () => {
  const world = addItems(healthyWorld(), [expiring(10, START - 300)]);
  const opened = run(world, START, START + 120);
  const folded = fold(opened, certOf(opened)!.id, true, START + 120);
  const same = run(world, START + 180, START + 600, folded);
  assert.equal(certOf(same)?.foldedAt, stamp(START + 120));
  const worse = run(addItems(world, [expiring(1, START + 180)]), START + 180, START + 600, folded);
  assert.deepEqual([certOf(worse)?.severity, certOf(worse)?.foldedAt], ["critical", null]);
});

test("접어 둔 문제는 새로 생긴 다른 문제를 덮지 않는다", () => {
  const paid = coverage(design.registry, START, false).map((row): IngestItem =>
    row.itemId === "SB-2" ? { ...row, capability: "not_applicable", reading: null, reason: "plan_not_free" }
      : row.itemId === "OP-4" ? { ...row, capability: "on", reading: "ok", reason: null } : row);
  const world = addItems(healthyWorld(), [...paid,
    factOf("supabase.plan", SUPABASE, "pro", START), factOf("backup.last_status", SUPABASE, "failed", START),
    { type: "metric", metric: "backup.age_hours", target: SUPABASE, start: stamp(START), stepSec: 3600, values: [50], quality: "measured" }]);
  const opened = run(world, START, START + 60);
  assert.deepEqual(openRules(world, opened), ["pc-14.backup-late"]);
  const late = Object.values(opened).find((entry) => entry.finding?.ruleId === "pc-14.backup-late")!.finding!;
  assert.equal(late.severity, "warning");
  assert.ok(openRules(world, fold(opened, late.id, true, START + 60)).includes("pc-14.backup-failed"));
});

test("지금 벌어진 일, 위험, 의도를 묻는 문제는 접을 수 없다", () => {
  const idOf = (state: EngineState, ruleId: string) => Object.values(state).find((entry) => entry.finding?.ruleId === ruleId)!.finding!.id;
  const incident = regression().state;
  assert.throws(() => fold(incident, idOf(incident, "pc-7.deploy-regression"), true, START));
  const critical = run(addItems(healthyWorld(), [expiring(1, START - 300)]), START, START + 120);
  assert.throws(() => fold(critical, idOf(critical, "in-2.cert-expiring"), true, START));
  const asking = run(addItems(healthyWorld(), [advisors(START, true, [{ ...lint("a", "WARN"), groupKey: "function_search_path_mutable" }])]), START, START);
  assert.throws(() => fold(asking, idOf(asking, "sb-3.review"), true, START));
  assert.throws(() => fold(incident, "없는 문제", true, START));
});

test("평소를 배우는 동안에는 고정 기준으로 본다", () => {
  const minutes = (metric: string, value: number): IngestItem =>
    ({ type: "metric", metric, target: NODE.api, start: stamp(START), stepSec: 60, values: Array.from({ length: 30 }, () => value), quality: "measured" });
  const world = addItems(EMPTY, [...baseline(design.registry, START, false), minutes("http.requests", 10), minutes("http.latency_ms", 4000)]);
  assert.ok(openRules(world, run(world, START + 600, START + 1500)).includes("sb-4.slow"));
});

test("읽는 중이면 괜찮다고 말하지 않고, 꺼져 있던 시간을 덧붙인다", () => {
  const world = healthyWorld();
  const input = { ...engineFor(world), registry: design.registry, now: START };
  const states = statesOf(input, [], run(world, START - 600, START));
  assert.equal(headlineOf({ ...input, starting: true }, [], states).tone, "starting");
  const detail = (found: number, unseen: number) => headlineOf({ ...input, offGap: { sec: 7200, found, unseen } }, [], states).detail?.key;
  assert.deepEqual([detail(0, 2), detail(1, 2), detail(0, 0)], ["headline.off_gap", "headline.off_gap_found", "headline.off_gap_clear"]);
});

test("뜸한 요청을 0건으로 적지 않는다", () => {
  const show = (value: number) => formatParam({ type: "count", value }, { locale: "ko", texts: design.texts.ko, nodeName: (id) => id });
  assert.deepEqual([show(0.2), show(3), show(12.4), show(1234)], ["0.2", "3", "12", "1,234"]);
});

test("모든 문장이 두 언어로 만들어진다", () => {
  const message = { key: "headline.todo", params: { count: { type: "count" as const, value: 2 } } };
  for (const locale of ["ko", "en"] as const) {
    assert.match(formatMessage(message, { locale, texts: design.texts[locale], nodeName: (id) => id }), /2/);
  }
});

test("앱에만 있는 문구는 시안에 넣지 않는다", () => {
  const app = { "card.a": "가", "flow.a": "가", "home.a": "가", "node_card.a": "가", "play.a": "가", "preview.a": "가", "today.a": "가" };
  const shared = { "node.client": "가", "node_hint.client": "가", "demo.normal.name": "가", "ui.timeline": "가" };
  assert.deepEqual(withoutAppTexts({ ...app, ...shared }), shared);
});

test("시안이 쓰는 문구는 빠지지 않는다", () => {
  // 앱의 문구는 문구 파일에 계속 늘어난다. 그래서 개수나 전체가 아니라, 빠진 것이 모두 앱의 것인지 본다.
  for (const texts of [design.texts.ko, design.texts.en]) {
    const left = withoutAppTexts(texts);
    const gone = Object.keys(texts).filter((key) => !(key in left));
    assert.deepEqual(gone.filter((key) => !/^(card|flow|home|node_card|play|preview|today)\./.test(key)), []);
  }
});

test("데모의 모든 단계에 흐름도의 돌과 길, 오늘 있었던 일이 있다", () => {
  for (const { id, steps } of loadDemos()) {
    for (const { asOf, expected } of steps) {
      const known = [...expected.groups, ...expected.nodes].map((one) => one.id);
      assert.deepEqual(expected.states.filter((state) => !known.includes(state.target)), [], id);
      assert.deepEqual(expected.flows.map((flow) => flow.edge), expected.edges.map((edge) => edge.id), id);
      assert.ok(expected.edges.length > 0 && expected.edges.every((edge) => known.includes(edge.from) && known.includes(edge.to)), id);
      assert.ok(expected.timeline.every((entry) => seconds(entry.at) <= seconds(asOf)), id);
      assert.deepEqual(expected.findings.filter((one) => !expected.timeline.some((entry) => entry.findingId === one.id)), [], id);
      assert.ok(expected.monitor.lastCheckedAt !== null && seconds(expected.monitor.lastCheckedAt) <= seconds(asOf), id);
    }
  }
});

test("데모의 문장 검사가 돌의 이름과 오늘 있었던 일까지 본다", () => {
  const demo = loadDemos().find((one) => one.id === "deploy-regression")!;
  const keys = demoMessages(demo).map((message) => message.key);
  for (const key of ["node.supabase.database", "node.group.vercel", "event.deployment.live"]) assert.ok(keys.includes(key), key);
});

const eachStep = () => loadDemos().flatMap(({ id, steps }) => steps.map((step, i) => ({ at: `${id} 단계 ${i + 1}`, ...step })));

test("데모의 돌마다 카드가 있고, 숫자마다 구간이 있다", () => {
  for (const { at, asOf, expected } of eachStep()) {
    assert.deepEqual(expected.details.map((one) => one.target), expected.states.map((one) => one.target), at);
    for (const { target, trends, coverage } of expected.details) {
      assert.ok(target === "storage@r2" || trends.length > 0 || target === "vercel@r1", `${at} ${target}`);
      assert.ok(coverage.length > 0, `${at} ${target}`);
      for (const trend of trends) {
        const where = `${at} ${target} ${trend.metric}`;
        const isCount = design.vocabulary.metrics.find((one) => one.name === trend.metric)!.kind === "count";
        const isOfProblem = expected.findings.some((one) => one.status === "open" && one.evidence.some((shown) => shown.metric === trend.metric && shown.target === target && shown.windowSec === trend.windowSec));
        assert.ok(!isCount || isOfProblem || trend.windowSec === Math.max(3600, trend.stepSec) || (trend.windowSec! < 3600 && trend.values.includes(null)), `${where}: 세는 값은 최근 1시간이거나 하루거나 열린 문제의 구간이다`);
        assert.ok(trend.values.length > 0 && trend.values.some((value) => value !== null), where);
        assert.ok(seconds(trend.start) + trend.values.length * trend.stepSec <= seconds(asOf), `${where}: 앞날의 칸이 있다`);
      }
    }
  }
});

test("세는 값의 1분 칸을 더하면 지금 값과 같다", () => {
  const trends = eachStep().flatMap(({ at, expected }) => expected.details.flatMap(({ trends: all }) => all.map((trend) => ({ at, ...trend }))));
  const byMinute = trends.filter((one) => one.stepSec === 60 && one.current?.type === "count" && !one.values.includes(null));
  assert.ok(byMinute.length > 50);
  for (const { at, metric, values, current, windowSec } of byMinute) {
    assert.equal(values.length, 60, `${at} ${metric}`);
    assert.equal(values.slice(-windowSec! / 60).reduce<number>((sum, value) => sum + value!, 0), current!.value, `${at} ${metric}`);
  }
});

test("카드의 평소는 구간이 걸친 30분 칸을 모두 겹친 만큼 더한다", () => {
  // 날마다 05:30부터 30분만 100건이고 나머지는 30분에 10건이다. 05:05~06:05의 평소는 25분의 10건 + 100건 + 5분의 10건이다.
  const from = seconds("2026-12-05T00:00:00Z");
  const now = seconds("2026-12-15T06:05:00Z");
  const days = Array.from({ length: 10 * 48 + 12 }, (_, i) => (i % 48 === 11 ? 100 : 10));
  const world = addItems(EMPTY, [{ type: "metric", metric: "http.requests", target: NODE.api, start: stamp(from), stepSec: 1800, values: days, quality: "measured" }]);
  const trend = trendOf({ world, vocabulary: design.vocabulary, now }, "http.requests", NODE.api);
  assert.deepEqual(trend!.usual, { type: "count", value: 110 });
});

test("개수에는 소수가 없다", () => {
  const isWhole = (value: number | null) => value === null || Number.isInteger(value);
  for (const { at, expected } of eachStep()) {
    for (const { metric, current, usual, values } of expected.details.flatMap((one) => one.trends)) {
      if (design.vocabulary.metrics.find((one) => one.name === metric)!.unit !== "count") continue;
      const shown = [current, usual].map((one) => (one ? Number(one.value) : null));
      assert.ok([...shown, ...values].every(isWhole), `${at} ${metric}`);
    }
  }
});

test("데모에는 누를 수 있는 것의 모든 조합이 하나씩 있다", () => {
  const counts = eachStep().filter(({ expected }) => expected.touched.length > 0).map(({ at, expected }) => {
    const names = expected.touched.map(({ folded, intended }) => JSON.stringify([folded, intended]));
    assert.equal(new Set(names).size, names.length, at);
    for (const { folded, intended } of expected.touched) {
      assert.ok(folded.length + intended.length > 0, at);
      assert.deepEqual([folded, intended], [folded.toSorted(), intended.toSorted()], at);
    }
    const keys = new Set(expected.touched.flatMap(({ folded, intended }) => [...folded, ...intended]));
    return [at, keys.size, expected.touched.length];
  });
  assert.deepEqual(counts, [["open-table 단계 2", 2, 3], ["open-table 단계 3", 8, 7], ["pause-risk 단계 1", 1, 1], ["pause-risk 단계 2", 2, 3]]);
});

test("putting a card away or saying it is intended changes the screen", () => {
  for (const { at, expected } of eachStep()) {
    const before = JSON.stringify([expected.headline, expected.states, expected.findings]);
    for (const { headline, states, findings, folded, intended } of expected.touched) {
      assert.notEqual(JSON.stringify([headline, states, findings]), before, `${at}: ${[...folded, ...intended].join(", ")}`);
      for (const id of folded) assert.ok(findings.find((one) => one.id === id)?.foldedAt, `${at}: ${id}`);
    }
  }
});

test("a value the app could not read, or does not have, is never shown as 0", () => {
  const { steps } = loadDemos().find((one) => one.id === "lost-connection")!;
  const offline = steps[2]!.expected;
  assert.ok(offline.details.flatMap((one) => one.trends).every((one) => one.current === null));
  assert.ok(offline.flows.every((one) => one.perMinute === null && one.errorRatio === null && one.latencyMs === null));
  for (const { at, expected } of eachStep()) {
    for (const { coverage } of expected.details) {
      for (const row of coverage) {
        if (row.capability === "on" && row.reading !== "ok") assert.equal(row.verdict, "unavailable", `${at} ${row.itemId}`);
        if (row.capability === "not_applicable") assert.equal(row.verdict, "not_applicable", `${at} ${row.itemId}`);
      }
    }
  }
});

test("조합은 빈 것을 빼고 모두 만든다", () => {
  const [a, b] = [{ folded: ["나"], intended: [] }, { folded: [], intended: ["라", "다"] }];
  assert.deepEqual(combinationsOf([]), []);
  assert.deepEqual(combinationsOf([a, b]), [a, { folded: [], intended: ["다", "라"] }, { folded: ["나"], intended: ["다", "라"] }]);
});

test("아니요와 잘 모르겠어요는 답만 바꾸고, 앞 단계에서 누른 것은 그대로 이어진다", () => {
  const { steps } = loadDemos().find((one) => one.id === "open-table")!;
  const moment = momentsOf(steps, design)[1]!;
  const plain = (shown: Shown): string => JSON.stringify(shown, (name, value: unknown) => (["answer", "answeredAt", "updatedAt"].includes(name) ? null : value));
  const asked = unitsOf(moment).find((unit) => unit.intended.length > 0)!;
  for (const answer of ["not_intended", "unsure"] as const) assert.equal(plain(shownAt(press(moment, asked, answer))), plain(shownAt(moment)), answer);
  assert.notEqual(plain(shownAt(press(moment, asked))), plain(shownAt(moment)));
  assert.deepEqual(loadDemos().flatMap((demo) => carriedDifferences(demo.steps, design)), []);
});

test("누를 수 있는 것이 넷이 되면 멈춘다", () => {
  const { steps } = loadDemos().find((one) => one.id === "pause-risk")!;
  const moment = momentsOf(steps, design).at(-1)!;
  const copies = Object.fromEntries(Object.entries(moment.state).flatMap(([key, entry]) => (entry.finding ? [0, 1].map((n) => [`${key}${n || ""}`, { ...entry, finding: { ...entry.finding!, id: `${entry.finding!.id}${n || ""}` } }]) : [[key, entry]])));
  assert.throws(() => unitsOf({ ...moment, state: copies }), /3개까지만/);
});

test("마지막 확인은 단계마다 새롭고, 끊기면 끊기기 전에 머문다", () => {
  const ago = (id: string) => loadDemos().find((one) => one.id === id)!.steps.map(({ asOf, expected }) => seconds(asOf) - seconds(expected.monitor.lastCheckedAt!));
  assert.deepEqual(ago("normal"), [10, 10, 10]);
  assert.deepEqual(ago("lost-connection"), [10, 310, 970, 10]);
});

test("끊긴 동안의 칸은 0이 아니라 빈칸이고, 셈은 비지 않는다", () => {
  const [, late, offline, back] = loadDemos().find((one) => one.id === "lost-connection")!.steps.map((step) => step.expected);
  assert.deepEqual([late!, offline!, back!].map(({ monitor: { counts } }) => [counts.on, counts.unavailable]), [[6, 10], [0, 16], [16, 0]]);
  const requests = offline!.details.find((one) => one.target === "data_api@r2")!.trends.find((one) => one.metric === "http.requests")!;
  assert.deepEqual([requests.current, requests.values.slice(-16).every((value) => value === null)], [null, true]);
});

test("평소를 배우는 날은 규칙의 판단과 맞는다", () => {
  const [first] = loadDemos().find((one) => one.id === "normal")!.steps;
  const daysOf = (days: number) => {
    const now = seconds(first!.asOf);
    const from = now - days * 86400 - 3600;
    const cut = first!.ingest.flatMap((item): IngestItem[] => {
      if (item.type !== "metric") return [item];
      const skip = Math.max(0, Math.ceil((from - seconds(item.start)) / item.stepSec));
      return skip >= item.values.length ? [] : [{ ...item, start: new Date((seconds(item.start) + skip * item.stepSec) * 1000).toISOString(), values: item.values.slice(skip) }];
    });
    const world = addItems(EMPTY, cut);
    const usual = readUsual(world, design.vocabulary, { metric: "http.requests", target: NODE.api }, { windowSec: 3600, now });
    return [learningDaysLeft({ ...engineFor(world), registry: design.registry, now }), usual === "learning"];
  };
  assert.deepEqual([daysOf(3), daysOf(6), daysOf(8)], [[4, true], [1, true], [null, false]]);
});

test("5분 칸을 1분으로 나눠도 합이 같고, 못 읽은 칸은 못 읽은 채다", () => {
  const series: MetricSeries = { type: "metric", metric: "http.requests", target: NODE.api, start: stamp(START), stepSec: 300, values: [7, 13, null, 4], quality: "measured" };
  const [before, after] = byMinute([series], ["http.requests"], START + 300) as [MetricSeries, MetricSeries];
  assert.deepEqual([before.values, after.stepSec, after.values.length], [[7], 60, 15]);
  const five = (i: number) => after.values.slice(i * 5, i * 5 + 5);
  assert.deepEqual([five(0).reduce((a, b) => a! + b!, 0), five(1), five(2).reduce((a, b) => a! + b!, 0)], [13, [null, null, null, null, null], 4]);
  assert.deepEqual(byMinute([series], ["db.errors"], START + 300), [series]);
});

test("데모의 문장 검사가 누른 화면과 카드까지 본다", () => {
  const demo = loadDemos().find((one) => one.id === "open-table")!;
  const keys = demoMessages(demo).map((message) => message.key);
  for (const key of ["metric.http.requests", "fact.supabase.plan", "term.pro", "set.advisor.security", "item.SB-3", "verdict.firing"]) assert.ok(keys.includes(key), key);
  const broken = structuredClone(demo);
  broken.steps[1]!.expected.touched[0]!.headline.message.key = "headline.nothing";
  assert.ok(demoMessages(broken).some((message) => message.key === "headline.nothing"));
});

test("카드나 누른 화면을 손으로 고치면 엔진의 답과 다르다고 한다", () => {
  const demo = structuredClone(loadDemos().find((one) => one.id === "pause-risk")!);
  demo.steps[0]!.expected.details[1]!.facts = [];
  demo.steps[1]!.expected.touched.pop();
  assert.deepEqual(compareWithEngine(demo, design).map((one) => one.split(": ")[1]!.split("가")[0]), ["details", "touched"]);
});

test("the rush makes the map, the card and the headline say the same: slower answers, with nothing else over its limit", () => {
  const { steps } = loadDemos().find((one) => one.id === "traffic-surge")!;
  const slowRoads = steps.map(({ expected }) => expected.flows.filter((one) => one.slow).map((one) => one.edge.split(">")[1]!));
  assert.deepEqual(slowRoads.map((ends) => [...new Set(ends)]), [[], [], [NODE.api], []]);
  const { headline, findings } = steps[2]!.expected;
  assert.equal(headline.message.key, "rule.sb-4.slow.title");
  assert.deepEqual(findings.filter((one) => one.status === "open").map((one) => one.ruleId), ["sb-4.slow", "sb-4.traffic-up"]);
  assert.deepEqual(findings.find((one) => one.ruleId === "sb-4.traffic-up")!.evidence.map((one) => one.label.key), ["evidence.requests", "evidence.latency", "evidence.errors"]);
});

/** 문제 카드의 1분 막대가 읽는 것: 근거의 곳에 요청과 실패의 1분 칸이 함께 있어야 한다. 이보다 짧으면 막대를 그리지 않는다. */
const LEAST_BARS = 8;

test("지금 벌어진 일의 근거에는 막대를 그릴 1분 칸이 있다", () => {
  const drawn = eachStep().flatMap(({ at, asOf, expected }) => expected.findings.filter((one) => one.status === "open" && one.nature === "incident").map(({ ruleId, evidence }) => {
    const places = new Set(evidence.map((one) => one.target));
    const minutesOf = (target: string, metric: string) => {
      const trend = expected.details.find((one) => one.target === target)?.trends.find((one) => one.metric === metric && one.stepSec === 60);
      return new Set((trend?.values ?? []).flatMap((value, i) => (value === null ? [] : [seconds(trend!.start) + i * 60])));
    };
    const ready = [...places].filter((target) => target && ["http.server_errors", "http.timeouts"].some((failure) => {
      const failed = minutesOf(target, failure);
      return [...minutesOf(target, "http.requests")].filter((minute) => failed.has(minute) && minute >= seconds(asOf) - LEAST_BARS * 60).length === LEAST_BARS;
    }));
    assert.ok(ready.length > 0, `${at} ${ruleId}: 막대를 그릴 자료가 없다`);
    return ruleId;
  }));
  assert.deepEqual([...new Set(drawn)].toSorted(), ["ap-4.timeouts", "pc-5.duplicate-requests", "pc-7.deploy-regression", "sb-4.slow", "sb-4.traffic-up"]);
});

// ── What the demos promise ────────────────────────────────────────

/** Every minute in which a demo calls a place fine with fewer than ten requests, because its problem closes just then. There is none today. */
const FINE_WHILE_CLOSING: string[] = [];

test("no demo calls a place fine with too few requests, in any step or any minute between two steps", () => {
  const input = (moment: Moment) => ({ ...engineOf(moment), registry: design.registry, now: moment.now });
  let checked = 0;
  const found = loadDemos().flatMap(({ id, steps }) => {
    let moment = momentsOf(steps, design)[0]!;
    return steps.flatMap((step, i) => {
      const [from, to] = [moment.now, seconds(step.asOf)];
      const minutes = Array.from({ length: Math.max(1, Math.ceil((to - from) / 60)) }, (_, n) => Math.min(to, from + (n + 1) * 60));
      return minutes.flatMap((now, n) => {
        if (i > 0) moment = advanceTo(moment, { ...step, ingest: n === 0 ? step.ingest : [], asOf: stamp(now) });
        const { states } = shownAt(moment);
        checked += states.filter((one) => one.verdict === "clear").length;
        const shown = now === to ? [states, ...step.expected.touched.map((one) => one.states)] : [states];
        return shown.flatMap((one) => fineWithFew(input(moment), one, moment.state)).map(({ target }) => `${id} step ${i + 1} ${stamp(now)} ${target}`);
      });
    });
  });
  assert.ok(checked > 1000, "places that are fine were looked at");
  assert.deepEqual(found, FINE_WHILE_CLOSING);
});

test("the backup in a demo gets older with the clock", () => {
  const ages = (now: number, from = START - 1) => backupReads(START, from, now).flatMap((one) => (one.type === "metric" ? [[seconds(one.start) - START, one.values[0]]] : []));
  assert.deepEqual(ages(START), [[0, 10]]);
  assert.deepEqual(ages(START + 2 * 3600), [[0, 10], [3600, 11], [7200, 12]]);
  assert.deepEqual(ages(START + 3600 + 60, START + 60), [[3600, 11]], "only the hours since the last step");
  // On every card the backup was made at the same time of the day, whatever the step.
  for (const { id, steps } of loadDemos()) {
    const made = steps.flatMap(({ asOf, expected }) => expected.details.flatMap((one) => one.trends).filter((one) => one.metric === "backup.age_hours" && one.current?.type === "duration")
      .map((one) => Math.floor(seconds(asOf) / 3600) - Number(one.current!.value) / 3600));
    assert.ok(new Set(made).size <= 1, `${id}: ${made.join(", ")}`);
  }
});

const perMinute = (series: MetricSeries[], metric: string, target: string): Map<number, number | null> =>
  new Map(series.filter((one) => one.metric === metric && one.target === target && !one.dims && one.stepSec === 60).flatMap((one) => one.values.map((value, i) => [seconds(one.start) + i * 60, value] as const)));

test("the database of a demo commits at least once for every request that reaches it", () => {
  for (const seed of [11, 23, 46, 67]) {
    // Few requests, so that chance alone would often give fewer commits than requests.
    for (const scale of [0.05, 1]) {
      const series = new DemoData(seed, scale).span(START, START + 3600, 60, { volume: 3 });
      const commits = perMinute(series, "db.commits", NODE.database);
      const requests = [NODE.api, NODE.auth, NODE.storage].map((target) => perMinute(series, "http.requests", target));
      for (const [time, value] of commits) assert.ok(value! >= requests.reduce((sum, one) => sum + one.get(time)!, 0), `seed ${seed}, ${stamp(time)}`);
    }
  }
});

test("what the database counted while nobody could read it stays unknown, also after the connection is back", () => {
  const { steps } = loadDemos().find((one) => one.id === "lost-connection")!;
  const [cutAt, backAt] = [seconds(steps[0]!.asOf), seconds(steps[2]!.asOf)];
  const { trends } = steps[3]!.expected.details.find((one) => one.target === NODE.database)!;
  const counts = trends.filter((one) => ["db.errors", "db.commits"].includes(one.metric));
  assert.ok(counts.length > 0);
  for (const { metric, start, stepSec, values, windowSec } of counts) {
    const inside = values.filter((_, i) => seconds(start) + i * stepSec >= cutAt && seconds(start) + (i + 1) * stepSec <= backAt);
    assert.ok(inside.length > 0 && inside.every((value) => value === null), metric);
    assert.equal(windowSec, 3600 - (backAt - cutAt), `${metric} says for how long it was read`);
  }
  // The logs of the Data API can be read again, so its requests are there.
  const world = addItems(EMPTY, steps.flatMap((step) => step.ingest));
  const requests = perMinute(world.series, "http.requests", NODE.api);
  assert.ok(Array.from({ length: (backAt - cutAt) / 60 }, (_, i) => requests.get(cutAt + i * 60)).every((value) => typeof value === "number"));
});

test("the question about open tables asks whether they are open on purpose", () => {
  const { steps } = loadDemos().find((one) => one.id === "open-table")!;
  const prompts = steps.flatMap(({ expected }) => expected.findings.filter((one) => one.ruleId === "pc-10.open-data").map((one) => one.question!.prompt.key));
  assert.deepEqual([...new Set(prompts)], ["question.public"]);
  assert.match(design.texts.ko["question.public"] as string, /일부러 열어/);
  assert.match(design.texts.en["question.public"] as string, /open on purpose/);
});

/** Words that tell a person what to do about a problem. A list of words finds the plain cases only; a person reads the rest. */
const TELLS_WHAT_TO_DO = {
  ko: /세요|십시오|해결|고치(는 법|려면)|하면 (돼|됩|나아)/,
  en: /\b(fix|should|must|try to|need to|make sure|turn on|enable|upgrade|restart|roll back|solve)\b|^(add|change|increase|set|remove)\b/i,
};

test("no sentence of a demo tells how to repair something", () => {
  for (const locale of ["ko", "en"] as const) {
    const said = loadDemos().flatMap((demo) => demoMessages(demo).map((message) => formatMessage(message, { locale, texts: design.texts[locale], nodeName: (id) => id })));
    assert.deepEqual([...new Set(said)].filter((one) => TELLS_WHAT_TO_DO[locale].test(one)), []);
  }
  assert.match("Turn on Row Level Security", TELLS_WHAT_TO_DO.en);
  assert.match("행 보안을 켜세요", TELLS_WHAT_TO_DO.ko);
});
