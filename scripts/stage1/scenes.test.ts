// 옳은 답을 적은 장면들(7-1). 엔진을 다시 쓰면(Rust) 이 장면을 모두 통과해야 한다.
// 이름 앞의 번호는 docs/gap-plan.md의 번호다. registry/promises.json이 이 번호로 약속과 장면을 잇는다.
//   node --test scenes.test.ts

import assert from "node:assert/strict";
import { test } from "node:test";
import type { CoverageUpdate, IngestItem, InventoryObject, MonitorEvent } from "../../docs/stage1/contracts/ingest.ts";
import { cardFacts, cardLists, cardOf, cardTrends } from "./lib/card.ts";
import { coverageRows } from "./lib/monitor.ts";
import { correctedNow, skewOf } from "./lib/clock.ts";
import { advisor, deployed, fact, NODE, SUPABASE, VERCEL } from "./lib/demo-data.ts";
import { fold, tick, type EngineState } from "./lib/engine.ts";
import { headlineOf, statesOf } from "./lib/home.ts";
import { deliveryOf } from "./lib/notify.ts";
import { lookBack } from "./lib/off-gap.ts";
import { MAX_ROUTES, OTHER_ROUTE, routeLabel, routeOf } from "./lib/route.ts";
import { DEFAULT_WITHIN, OPENS_WITHIN, RULE_SCENES, SCENE_SPAN, sceneWorld } from "./lib/rule-scenes.ts";
import {
  count, design, evenly, randomTraffic, HOUR, play, quiet, stamp, timeOf, traffic, worldOf, ZERO, deploy, type Moment, type Setup, type Traffic,
} from "./lib/scenes.ts";
import type { Rule } from "../../docs/stage1/contracts/rules.ts";
import { mainDomain, openingOf, watchable } from "./lib/site.ts";
import { timelineOf } from "./lib/timeline.ts";
import { addItems, type World } from "./lib/world.ts";

const FINE = /문제 없어요|괜찮아요/;
const DAY = 24 * HOUR;
const openAt = (moments: Moment[], rule?: string) => moments.find((one) => (rule ? one.open.includes(rule) : one.open.length > 0))?.minute ?? Infinity;
const told = (moments: Moment[], kind?: string) => moments.flatMap((one) => one.notices).filter((one) => !kind || one.kind === kind);
const toldAt = (moments: Moment[]) => moments.find((one) => one.notices.length > 0)?.minute ?? Infinity;
const stateOf = (moment: Moment, target: string) => moment.states.find((one) => one.target === target)!;
const says = (moments: Moment[], target: "functions" | "api") => moments.filter((one) => FINE.test(one[target])).map((one) => one.minute);
const calmAt = (moments: Moment[]) => moments.filter((one) => one.tone === "calm" || FINE.test(one.headline)).map((one) => one.minute);

/** 어느 쪽 노드도, 첫 문장도 괜찮다고 하지 않는다. */
function assertNeverFine(moments: Moment[], target: "functions" | "api"): void {
  assert.deepEqual(calmAt(moments), [], "첫 문장이 괜찮다고 했다");
  assert.deepEqual(says(moments, target), [], "노드가 문제 없다고 했다");
}
const steadyWorld = (setup: Partial<Setup> = {}): World => worldOf({ from: -240, to: 360, functions: traffic(720), api: traffic(1080), ...setup });

test("0-0 건강한 서비스는 괜찮다고 하고 알림을 보내지 않는다", () => {
  const { moments } = play(steadyWorld(), 0, 120);
  assert.ok(moments.every((one) => one.tone === "calm"));
  assert.ok(FINE.test(moments[60]!.functions));
  assert.equal(told(moments).length, 0);
});

const HEALTHY = play(sceneWorld(), SCENE_SPAN.from - 10, SCENE_SPAN.to).state;
for (const rule of design.rules) {
  test(`rule:${rule.id} 그 일이 생기면 정한 시간 안에 열리고, 없으면 열리지 않는다`, () => {
    const { from, to } = SCENE_SPAN;
    const isOpen = (state: EngineState) => Object.entries(state).some(([key, entry]) => key.startsWith(`${rule.id}|`) && entry.finding?.status === "open");
    const scene = RULE_SCENES[rule.id];
    assert.ok(scene, "장면이 없다");
    const limit = Math.min(to, from + (OPENS_WITHIN[rule.id] ?? DEFAULT_WITHIN));
    assert.ok(isOpen(play(sceneWorld(scene), from - 10, limit).state), `${limit}분 안에 열리지 않았다`);
    assert.ok(!isOpen(HEALTHY), "건강한 서비스에서 열렸다");
  });
}

// ── 1. 괜찮다는 말 ─────────────────────────────────────────────

test("1-1 켜기 전부터 모두 실패 중이면 10분 안에, 갑자기 몰려 15%가 실패하면 90분 안에 알린다", () => {
  const { moments } = play(worldOf({ from: 0, to: 60, functions: traffic(720, { ratio: 1 }) }), 1, 60);
  assert.ok(toldAt(moments) <= 10, `${toldAt(moments)}분`);
  assertNeverFine(moments, "functions");
  const [before, after] = [traffic(40), traffic(3000, { ratio: 0.15, from: 0 })];
  const surge = play(worldOf({ from: -240, to: 120, functions: (minute) => (minute < 0 ? before : after)(minute) }), 0, 120).moments;
  assert.ok(toldAt(surge) <= 90, `${toldAt(surge)}분`);
});

test("1-2 켠 직후와 배포 직후, 판단하기 전에는 괜찮다고 하지 않는다", () => {
  for (const minute of [20, 30, 60]) {
    const world = worldOf({ from: 0, to: minute + 60, functions: traffic(720, { ratio: 0.23, from: minute }), more: [deploy(minute)] });
    const { moments } = play(world, 1, minute + 60);
    const hit = openAt(moments, "pc-7.deploy-regression");
    assert.ok(hit - minute <= 10, `배포 ${hit - minute}분 뒤`);
    assert.deepEqual(calmAt(moments).filter((one) => one > minute + 1), []);
    assert.notEqual(stateOf(moments[0]!, NODE.functions).verdict, "clear");
    assert.deepEqual(calmAt(moments).filter((one) => one <= 2), [], "켜자마자 괜찮다고 했다");
  }
});

test("3-1 모두 4xx면 알리지는 못해도 괜찮다고 하지 않는다", () => {
  const requests = evenly(1020);
  const world = steadyWorld({ api: (minute) => ({ requests: requests(minute), errors: 0, clientErrors: minute >= 0 ? requests(minute) : 0 }) });
  const { moments } = play(world, 0, 120);
  assertNeverFine(moments.slice(3), "api");
  assert.equal(stateOf(moments.at(-1)!, NODE.api).reason, "no_rule");
});

test("3-2 읽는 규칙이 없는 DB 에러가 쏟아지면 괜찮다고 하지 않는다", () => {
  const errors = (each: number, dims?: Record<string, string>) => count("db.errors", NODE.database, -240, Array.from({ length: 600 }, (_, i) => (i >= 240 ? each : 0)), dims);
  const { moments } = play(steadyWorld({ more: [errors(100), errors(100, { sqlstate: "42501" })] }), 0, 60);
  assert.deepEqual(calmAt(moments.slice(3)), []);
  assert.equal(stateOf(moments.at(-1)!, NODE.database).reason, "no_rule");
});

/** 4단계에서 만들 4xx 규칙의 초안(3-1). 형식으로 적을 수 있는지와, 앱을 끄거나 오래 이어져도 도는지만 본다. */
const CLIENT_ERRORS: Rule = {
  ...design.rules.find((rule) => rule.id === "a-10.failing-now")!, id: "a-10.client-errors",
  values: {
    errors: { metric: "http.client_errors", agg: "sum", windowSec: 3600 },
    requests: { metric: "http.requests", agg: "sum", windowSec: 3600 },
    ratio: { divide: ["errors", "requests"] },
    before: { shareBefore: ["http.client_errors", "http.requests"], beforeSec: 3600, atLeast: 20, withinSec: 7 * 86400 },
  },
  minimum: { value: "requests", gte: 4 },
  levels: [{ severity: "warning", when: { all: [{ value: "errors", gte: 5 }, { value: "ratio", gte: 0.5 }, { value: "before", lte: 0.1 }] }, forSec: 0 }],
  holdWhen: { value: "ratio", gte: 0.1 },
  worseBy: "ratio", evidence: [{ label: { key: "evidence.errors" }, value: { type: "count", value: "$errors" } }],
};
const allRefused = (from: number, isOn: (minute: number) => boolean = () => true): Traffic => (minute) => {
  const row = traffic(12)(minute)!;
  return isOn(minute) ? { ...row, clientErrors: minute >= from ? row.requests : 0 } : null;
};
const refusedOpen = (moments: Moment[]) => moments.filter((one) => one.open.includes("a-10.client-errors")).map((one) => one.minute);

test("3-1 4xx 규칙의 형식: 밤에 껐다 켜도 앞 자료와 견주고, 오래 이어져도 닫지 않는다", () => {
  const rules = [CLIENT_ERRORS];
  // 밤새 14시간 꺼 두었고, 켜기 5시간 전부터 모두 4xx였다.
  const isOn = (minute: number) => minute < -14 * HOUR || minute >= 0;
  const night = play(worldOf({ from: -38 * HOUR, to: 121, functions: allRefused(-5 * HOUR, isOn), isOn }), 0, 120, { rules }).moments;
  assert.ok(refusedOpen(night)[0]! <= 60, `${refusedOpen(night)[0]}분`);
  // 여섯 시간 이어진다. 실패 자신이 앞 자료에 섞여도 열려 있다.
  const long = play(worldOf({ from: -24 * HOUR, to: 6 * HOUR + 1, functions: allRefused(0) }), 0, 6 * HOUR, { rules }).moments;
  const open = refusedOpen(long);
  assert.ok(open[0]! <= 45, `${open[0]}분`);
  assert.equal(open.length, 6 * HOUR - open[0]! + 1);
  // 한 번도 멀쩡한 것을 본 적이 없으면 열지 않는다. "늘 그런 서비스"와 가를 수 없다.
  const never = play(worldOf({ from: -5 * HOUR, to: 121, functions: allRefused(-5 * HOUR) }), 0, 120, { rules }).moments;
  assert.deepEqual(refusedOpen(never), []);
  assertNeverFine(never, "functions");
});

test("3-3 파일 저장소의 5xx는 규칙이 없어도 괜찮다고 하지 않는다", () => {
  const storage = Array.from({ length: 600 }, (_, i) => (i >= 240 ? 10 : 0));
  const world = steadyWorld({ more: [count("http.requests", NODE.storage, -240, storage), count("http.server_errors", NODE.storage, -240, storage)] });
  const { moments } = play(world, 0, 60);
  assert.deepEqual(calmAt(moments.slice(3)), []);
  assert.equal(stateOf(moments.at(-1)!, NODE.storage).summary.key, "summary.failed");
});

test("3-6 요청이 며칠째 끊겨 있어도 괜찮다고 하지 않는다", () => {
  const world = steadyWorld({ to: 6 * DAY, functions: (minute) => (minute < 0 ? traffic(720) : quiet)(minute) });
  for (const day of [0.9, 1.1, 2.5, 4.5, 5.9]) {
    const { moments } = play(world, day * DAY, day * DAY + 5);
    assertNeverFine(moments, "functions");
    assert.equal(stateOf(moments.at(-1)!, NODE.functions).reason, "requests_stopped");
  }
});

test("3-6 오던 요청이 뚝 끊기면 괜찮다고 하지 않는다", () => {
  const { moments } = play(steadyWorld({ functions: (minute) => (minute < 0 ? traffic(720) : quiet)(minute) }), 0, 120);
  assertNeverFine(moments.slice(15), "functions");
  assert.equal(stateOf(moments.at(-1)!, NODE.functions).reason, "requests_stopped");
});

test("1-4 수집이 조용히 멈추면 15분 안에 확인 불가라고 한다", () => {
  const { moments } = play(steadyWorld({ to: 0 }), 0, 60, { stopsAt: 0 });
  assertNeverFine(moments.slice(15), "functions");
  assert.equal(stateOf(moments.at(-1)!, NODE.functions).reason, "no_new_data");
  assert.ok(openAt(moments, "a-6.no-data") <= 45, "읽지 못한다고 알리지 않았다");
});

test("1-4 PC 시계가 10분 빠르면 서버 시각에 맞추고, 맞추지 못해도 괜찮다고 하지 않는다", () => {
  const samples = [600, 601, 640, 599, 600].map((ahead) => ({ pc: ZERO + ahead, server: ZERO }));
  assert.equal(correctedNow(ZERO + 600, skewOf(samples)), ZERO);
  assert.equal(skewOf([{ pc: ZERO + 90, server: ZERO }]), 0, "2분 안은 응답이 늦은 것일 수 있다");
  // 자료는 서버 시각 30분까지 왔고 PC는 41분이라고 한다.
  const world = steadyWorld({ to: 30 });
  const pc = 41;
  const minute = (correctedNow(timeOf(pc), 11 * 60) - ZERO) / 60;
  assert.equal(play(world, minute, minute, { stopsAt: 30, before: play(world, 0, 29).state }).moments[0]!.tone, "calm", "맞춘 시각인데 판단하지 못했다");
  assert.deepEqual(calmAt(play(world, pc, pc, { stopsAt: 30 }).moments), [], "틀린 시각인데 괜찮다고 했다");
});

/** 0분부터 이 까닭으로 읽지 못하는 항목 */
function blocked(world: World, itemIds: string[] | null, reason: CoverageUpdate["reason"]): World {
  return addItems(world, world.coverage.filter((row) => row.capability === "on" && (!itemIds || itemIds.includes(row.itemId))).map(({ since: _, ...row }): CoverageUpdate =>
    ({ ...row, reading: "unavailable", reason, lastSuccessAt: stamp(-1), lastAttemptAt: stamp(0) })));
}

test("1-4 내 인터넷이 끊기면 장애라고 알리지 않고 인터넷이 끊겼다고 한다", () => {
  const off = steadyWorld({ to: 0, more: [count("probe.control_ok", NODE.client, 1, Array.from({ length: 60 }, () => 0)), count("probe.ok", NODE.site, 1, Array.from({ length: 60 }, () => 0))] });
  const { moments } = play(blocked(off, null, "network_down"), 1, 60);
  assert.equal(told(moments).length, 0);
  assert.equal(moments.at(-1)!.headlineKey, "headline.offline");
});

test("1-5 막 읽기 시작함, 평소를 배우는 중, 읽지 않음, 요청이 적음을 서로 다르게 적는다", () => {
  const { state } = play(worldOf({ from: 0, to: 60, functions: traffic(720), api: traffic(1080) }), 1, 3);
  const quiet = play(worldOf({ from: -240, to: 60, functions: traffic(2) }), 0, 5).state;
  const said = (from: EngineState, rule: string, target: string) => {
    const { verdict, reason } = from[`${rule}|${target}`]!;
    return [verdict, reason];
  };
  assert.deepEqual(said(state, "a-10.failing-now", NODE.functions), ["unavailable", "warming_up"]);
  assert.deepEqual(said(state, "sb-4.traffic-down", NODE.api), ["learning", "learning_baseline"]);
  assert.deepEqual(said(state, "in-1.health-failing", NODE.site), ["unavailable", "not_checked_yet"]);
  assert.deepEqual(said(quiet, "in-2.cert-expiring", NODE.site), ["unavailable", "no_new_data"]);
  assert.deepEqual(said(quiet, "a-10.failing-now", NODE.functions), ["insufficient", "low_traffic"]);
});

test("1-3 켜기 전부터 조금씩 실패하는 동안 노드는 실패라는데 첫 문장이 괜찮다고 하지 않는다", () => {
  // 요청이 적으면 10분 안에 실패가 하나도 없을 때가 많다. 720분 가운데 5%까지만 봐준다.
  for (const [perHour, ratio] of [[30, 0.2], [20, 0.15], [60, 0.13], [720, 0.03]] as const) {
    const load = randomTraffic(perHour * 31 + ratio * 1000, perHour, 0, 12 * HOUR + 1, () => ratio);
    const { moments } = play(worldOf({ from: 0, to: 12 * HOUR + 1, functions: load }), 1, 12 * HOUR);
    const clash = moments.filter((one) => one.tone === "calm" && /실패했어요/.test(one.functions)).length;
    assert.ok(clash <= 36, `시간당 ${perHour}건 ${ratio * 100}%: ${clash}분`);
  }
});

test("1-3 실패가 정말 끝나면 첫 문장이 돌아온다", () => {
  for (const [perHour, within] of [[30, 45], [60, 30], [720, 20]] as const) {
    const { moments } = play(steadyWorld({ functions: traffic(perHour, { ratio: 0.2, from: -120, until: 0 }), to: 120 }), -10, 119, { rulesOff: ["a-10.failing-now", "a-10.errors-up"] });
    const back = moments.find((one) => one.minute > 0 && one.tone === "calm")?.minute ?? Infinity;
    assert.ok(back <= within, `시간당 ${perHour}건: ${back}분 뒤`);
  }
});

test("1-5 요청이 적어도 사이트가 열리는 것을 알면 그 사실을 먼저 말한다", () => {
  const world = worldOf({ from: -240, to: 60, functions: traffic(2), api: traffic(2) });
  const last = play(world, 0, 60).moments.at(-1)!;
  assert.deepEqual([last.headlineKey, last.tone], ["headline.site_only", "unknown"]);
  // 사이트를 확인하지 못하거나, 사이트가 안 열리거나, 적은 요청이 실패하면 그 말을 하지 않는다.
  const down = play(worldOf({ from: -240, to: 60, functions: traffic(2), isUp: (minute) => minute < 0 }), 0, 60, { rulesOff: ["in-1.site-down"] }).moments;
  const failing = play(worldOf({ from: -240, to: 60, functions: traffic(3, { ratio: 1, from: 0 }) }), 30, 60).moments;
  for (const moments of [down.slice(3), failing]) assert.ok(moments.every((one) => one.headlineKey !== "headline.site_only"));
});

test("1-4 인터넷이 막 끊겼을 때 사이트가 죽었다고 하지 않는다", () => {
  const zeros = Array.from({ length: 20 }, () => 0);
  const { moments } = play(steadyWorld({ to: 1, more: [count("probe.control_ok", NODE.client, 1, zeros), count("probe.ok", NODE.site, 1, zeros)] }), 3, 8);
  assert.ok(moments.every((one) => one.headlineKey === "headline.offline"));
});

test("1-3 들어오는 연결선이 실패하면 노드도 첫 문장도 괜찮다고 하지 않는다", () => {
  // 서버에서 만드는 화면의 요청만 다섯에 하나씩 실패한다. 모든 요청 가운데서는 100건에 하나라 노드의 수로는 눈에 띄지 않는다.
  const everyFourth = Array.from({ length: 400 }, (_, i) => (i % 4 === 0 ? 1 : 0));
  const values = (metric: string, value: number | number[], dims?: Record<string, string>) => count(metric, NODE.api, -240, typeof value === "number" ? Array.from({ length: 400 }, () => value) : value, dims);
  const { moments } = play(addItems(steadyWorld(), [
    values("http.requests", 20), values("http.server_errors", everyFourth), values("http.requests", 19, { caller: "browser" }), values("http.server_errors", 0, { caller: "browser" }),
    values("http.requests", 1, { caller: "server_page" }), values("http.server_errors", everyFourth, { caller: "server_page" }),
  ]), 0, 60);
  assertNeverFine(moments, "api");
  const failed = stateOf(moments.at(-1)!, NODE.api).summary.params?.failed;
  assert.ok(failed && Number(failed.value) > 0, "실패가 0건이라고 했다");
});

test("1-5 시간당 2건이면 판단하지 못한다고 한다", () => {
  const { moments } = play(worldOf({ from: -240, to: 60, functions: traffic(2) }), 0, 60);
  assertNeverFine(moments, "functions");
  const state = stateOf(moments.at(-1)!, NODE.functions);
  assert.deepEqual([state.verdict, state.reason, state.summary.key], ["insufficient", "low_traffic", "summary.undecided"]);
});

test("1-6 꺼져 있던 새벽의 40분 장애를 지난 일로 보여 주고, 되짚지 못한 곳을 적는다", () => {
  const [offAt, onAt] = [0, 8 * HOUR];
  const isOn = (minute: number) => minute < offAt || minute >= onAt;
  const load = traffic(1080, { ratio: 0.6, from: 120, until: 160 });
  const world = worldOf({ from: -240, to: onAt + 10, api: load, functions: (minute) => (isOn(minute) ? traffic(720)(minute) : null), isOn });
  const { state } = play(world, -30, offAt);
  const engine = { world, vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules };
  const { gap, state: after } = lookBack(engine, state, timeOf(offAt), timeOf(onAt));
  assert.equal(gap.findings.length, 1);
  assert.equal(gap.findings[0]!.targets[0], NODE.api);
  assert.deepEqual([gap.backfill, ...gap.unseen.toSorted()], ["partial", NODE.database, NODE.functions, NODE.site].toSorted((a, b) => (a === "partial" ? -1 : b === "partial" ? 1 : a.localeCompare(b))));
  const { moments, state: awake } = play(world, onAt + 1, onAt + 5, { before: after });
  assert.equal(told(moments).length, 0, "이미 끝난 일을 알렸다");
  const input = { ...engine, registry: design.registry, now: timeOf(onAt + 5), offGap: { sec: (onAt - offAt) * 60, found: gap.findings.length, unseen: gap.unseen.length } };
  const headline = headlineOf(input, [], statesOf(input, [], awake));
  assert.equal(headline.detail?.key, "headline.off_gap_found");
});

test("1-7 고친 뒤 다시 고장 나면 10분 안에 다시 알린다", () => {
  for (const rest of [20, 50]) {
    const first = traffic(720, { ratio: 1, from: -rest - 50, until: -rest });
    const second = traffic(720, { ratio: 1, from: 0 });
    const { moments } = play(steadyWorld({ functions: (minute) => (minute < 0 ? first : second)(minute) }), -rest - 50, 60);
    const again = moments.filter((one) => one.minute >= 0 && one.open.length > 0)[0]!;
    assert.ok(again.minute <= 10, `${rest}분 쉰 뒤 ${again.minute}분`);
    assert.ok(told(moments.filter((one) => one.minute < 0)).length > 0);
    const wasRecovered = moments.some((one) => one.minute < again.minute && one.notices.some((notice) => notice.kind === "recovered"));
    const reopened = told(moments.filter((one) => one.minute >= 0 && one.minute <= 10), "opened").length;
    assert.equal(reopened, wasRecovered ? 1 : 0, "정상화를 알렸으면 다시 열린 것도 한 번 알린다");
  }
});

// ── 2. 토큰 ──────────────────────────────────────────────────

test("2-1 토큰이 만료되거나 권한이 빠지면 바로 알린다", () => {
  for (const [reason, rule] of [["token_invalid", "a-6.reconnect"], ["missing_permission", "a-6.permission-lost"]] as const) {
    const { moments } = play(blocked(steadyWorld(), ["OP-1", "AP-4"], reason), 0, 5);
    assert.ok(openAt(moments, rule) <= 1);
    assert.equal(told(moments, "opened").length, 1);
  }
  const vercel = design.collectors.filter((one) => one.auth === "vercel_token");
  for (const one of vercel) assert.deepEqual(one.onBody?.map(({ status, reason }) => [status, reason]), [["403", "token_invalid"]], one.id);
});

test("2-2 만료 3일 전과 1일 전에 한 번씩 알린다", () => {
  const hours = Array.from({ length: 5 * 24 }, (_, i) => 4.5 - i / 24);
  const days: IngestItem = { type: "metric", metric: "token.days_left", target: VERCEL, start: stamp(0), stepSec: 3600, values: hours, quality: "measured" };
  const rules = design.rules.filter((rule) => rule.id === "a-6.token-expiring");
  const { moments } = play(steadyWorld({ more: [days] }), 0, 4 * DAY, { rules });
  assert.deepEqual(told(moments).map((one) => [one.kind, one.severity]), [["opened", "info"], ["worse", "warning"]]);
});

// ── 3, 10. 카드와 주소 ────────────────────────────────────────

const cardInput = (world: World) => ({ world, vocabulary: design.vocabulary, registry: design.registry, texts: design.texts.ko, now: timeOf(5) });

test("3-5 정책 없는 테이블 9개는 카드에 보이고 알리지 않는다", () => {
  const objects = Array.from({ length: 9 }, (_, i): InventoryObject => ({ key: `t${i}`, groupKey: "rls_enabled_no_policy", level: "INFO", label: `public.t${i}` }));
  const world = steadyWorld({ more: [advisor(objects, timeOf(0))] });
  const list = cardLists(cardInput(world), NODE.database).find((one) => one.set === "advisor.security")!;
  assert.equal(list.groups?.[0]?.subjects.length, 9);
  assert.equal(list.groups?.[0]?.title.key, "advisor.rls_enabled_no_policy.title");
  assert.equal(told(play(world, 0, 30).moments).length, 0);
});

test("a list that was only read in part and is empty is not known, and never \"nothing was found\"", () => {
  const cardWith = (complete: boolean) => {
    const world = addItems({ ...steadyWorld(), objects: [] }, [{ type: "objects", set: "advisor.security", target: SUPABASE, asOf: stamp(1), complete, objects: [] }]);
    const card = cardOf({ ...cardInput(world), rules: design.rules.filter((rule) => rule.id === "sb-3.review") }, {}, NODE.database);
    return [card.lists.find((one) => one.set === "advisor.security")!.groups, card.coverage.find((row) => row.itemId === "SB-3")!.verdict];
  };
  assert.deepEqual(cardWith(true), [[], "clear"]);
  assert.deepEqual(cardWith(false), [null, "unavailable"]);
});

test("the reason that is told does not depend on the order in which the places were judged", () => {
  const entry = (reason: string) => ({ verdict: "unavailable", reason, finding: null }) as unknown as EngineState[string];
  const [auth, storage] = [[`sb-1.service-down|${NODE.auth}`, entry("no_new_data")], [`sb-1.service-down|${NODE.storage}`, entry("warming_up")]] as const;
  const reasonIn = (state: EngineState) => {
    const input = { ...cardInput(steadyWorld()), rules: design.rules.filter((rule) => rule.id === "sb-1.service-down") };
    return cardOf(input, state, SUPABASE).coverage.find((row) => row.itemId === "SB-1")!.verdictReason;
  };
  assert.deepEqual([reasonIn(Object.fromEntries([auth, storage])), reasonIn(Object.fromEntries([storage, auth]))], ["no_new_data", "no_new_data"]);
});

test("an older reading that arrives after a newer one changes neither the value nor the time beside it", () => {
  const world = addItems({ ...steadyWorld(), facts: [] }, [fact("supabase.plan", SUPABASE, "pro", timeOf(3)), fact("supabase.plan", SUPABASE, "free", timeOf(1))]);
  const shown = cardFacts({ ...cardInput(world), now: timeOf(5) }, SUPABASE).find((one) => one.fact === "supabase.plan")!;
  assert.deepEqual([shown.value, shown.at], [{ type: "term", value: "pro" }, stamp(3)]);
});

test("while a problem is ending its item doesn't say that there is none", () => {
  const verdictWith = (finding: unknown) => {
    const input = { ...cardInput(steadyWorld()), rules: design.rules.filter((rule) => rule.id === "sb-1.service-down") };
    const state = { [`sb-1.service-down|${NODE.auth}`]: { verdict: "clear", reason: null, finding } } as unknown as EngineState;
    return coverageRows(input, state, NODE.auth, "supabase.auth").find((row) => row.itemId === "SB-1")!.verdict;
  };
  assert.deepEqual([null, { status: "resolved" }].map(verdictWith), ["clear", "clear"]);
  assert.equal(verdictWith({ id: `sb-1.service-down|${NODE.auth}`, ruleId: "sb-1.service-down", status: "open", targets: [NODE.auth] }), "firing");
});

test("of two cells that end together the finer one is the newest, whichever comes first", () => {
  const long: IngestItem = { type: "metric", metric: "db.connections", target: NODE.database, start: stamp(0), stepSec: 3600, values: [9], quality: "measured" };
  const fine: IngestItem = { ...long, start: stamp(-5), stepSec: 300, values: [1, 2] };
  const stepWith = (items: IngestItem[]) =>
    cardTrends({ ...cardInput(addItems({ ...steadyWorld(), series: [] }, items)), now: timeOf(0) }, NODE.database).find((one) => one.metric === "db.connections")!.stepSec;
  assert.deepEqual([stepWith([long, fine]), stepWith([fine, long])], [300, 300]);
});

test("10-8 글자 상태는 아는 낱말로 바꾸고, 모르는 값과 아직 읽지 못한 것을 가른다", () => {
  const world = steadyWorld({ more: [fact("vercel.plan", VERCEL, "새로운 플랜", timeOf(1))] });
  const valueOf = (target: string, name: string, from = world) => cardFacts(cardInput(from), target).find((one) => one.fact === name)?.value;
  assert.deepEqual(valueOf(SUPABASE, "supabase.plan"), { type: "term", value: "pro" });
  assert.deepEqual(valueOf(VERCEL, "vercel.plan"), { type: "text", value: "새로운 플랜" });
  assert.equal(valueOf(SUPABASE, "supabase.plan", { ...world, facts: [] }), null);
  assert.equal(cardLists(cardInput({ ...world, objects: [] }), NODE.site)[0]?.groups, null);
});

test("6-1 ID가 다른 요청은 한 경로로 모으고, 상한을 넘으면 그 밖에 모은다", () => {
  assert.equal(routeOf("/orders/123"), routeOf("/orders/456?email=a@b.c"));
  assert.equal(routeOf("/u/3f2b8c1e-1a2b-4c3d-9e8f-0123456789ab/"), "/u/[id]");
  assert.equal(routeOf("/invite/kim%40shop.example"), "/invite/[id]");
  assert.equal(routeOf("/api/checkout"), "/api/checkout");
  assert.equal(routeOf("/"), "/");
  assert.equal(routeOf("/api/v1/createOrder/"), "/api/v1/createOrder");
  // 아는 모양의 낱말만 남기고 나머지는 모두 묶는다. 사람이나 비밀이 오는 자리는 낱말이어도 묶는다.
  const secret = ["eyJhbGciOiJIUzI1NiJ9.eyJlbWFpbCI6ImtpbUB4LmNvbSJ9.abc123", "john.smith", "김철수", "%EA%B9%80", "+821012345678", "sk_live.4eC39HqLyjWZ", "AbCdEfGhIjKlMnOpQrStUvWx", "aB3xK9pQ2", "cus_9s6XKzk", "abc=="];
  for (const one of secret) assert.equal(routeOf(`/api/${one}/edit`), "/api/[id]/edit", one);
  for (const parent of ["users", "reset", "invite"]) assert.equal(routeOf(`/${parent}/kim`), `/${parent}/[id]`);
  const known = new Set(Array.from({ length: MAX_ROUTES }, (_, i) => `/page${i}`));
  assert.equal(routeLabel("/new", known), OTHER_ROUTE);
  assert.equal(routeLabel("/page3", known), "/page3");
});

test("10-1 첫 화면은 열리고 헬스 주소만 500이면 알린다", () => {
  const { moments } = play(sceneWorld(RULE_SCENES["in-1.health-failing"]), 0, 10);
  assert.ok(openAt(moments, "in-1.health-failing") <= 5);
  assert.equal(openAt(moments, "in-1.site-down"), Infinity);
});

test("10-3 스테이징이 살아 있어도 운영이 죽으면 순서와 상관없이 알린다", () => {
  const down = count("probe.ok", NODE.site, 1, Array.from({ length: 30 }, () => 0));
  const staging = count("probe.ok", NODE.site, 1, Array.from({ length: 30 }, () => 1), { domain: "staging.shop.example" });
  for (const more of [[down, staging], [staging, down]]) {
    assert.ok(openAt(play(steadyWorld({ to: 1, more }), 1, 20).moments, "in-1.site-down") <= 5);
  }
  const names = [{ name: "shop.vercel.app" }, { name: "*.shop.example" }, { name: "www.shop.example" }, { name: "shop.example" }].map((one) => ({ ...one, verified: true, redirect: null }));
  assert.equal(mainDomain(names), "shop.example");
  assert.equal(mainDomain(names.toReversed()), "shop.example");
  assert.equal(mainDomain(names, "www.shop.example"), "www.shop.example");
  assert.ok(watchable(names).every((one) => !one.name.startsWith("*")));
});

test("10-3 로그인 벽과 봇 차단은 장애도 정상도 아니다", () => {
  for (const status of [401, 403, 429]) assert.deepEqual(openingOf({ status }), { ok: null, reason: "site_blocks_probe" });
  assert.equal(openingOf({ status: 200, headers: { "x-vercel-mitigated": "challenge" } }).ok, null);
  assert.deepEqual([openingOf({ status: 204 }).ok, openingOf({ status: 307 }).ok, openingOf({ status: 404 }).ok, openingOf({ status: 500 }).ok], [1, 1, 0, 0]);
  assert.deepEqual(openingOf({ status: 200, hasKeyword: false }), { ok: 0, failure: "keyword" });
  const { moments } = play(blocked(steadyWorld(), ["IN-1"], "site_blocks_probe"), 0, 60);
  assert.deepEqual([calmAt(moments), told(moments)], [[], []]);
});

test("10-10 DB 구조와 설정이 바뀐 것이 타임라인에 나온다", () => {
  const changed = (kind: MonitorEvent["kind"], minute: number): MonitorEvent =>
    ({ type: "event", id: `${kind}:1`, kind, sourceId: "1", at: stamp(minute), endAt: stamp(minute), target: SUPABASE, itemId: null, severity: "info", confidence: "confirmed", message: { key: `event.${kind}` } });
  const world = steadyWorld({ more: [changed("database.schema_changed", 1), changed("settings.changed", 2)] });
  assert.deepEqual(timelineOf(world, [], timeOf(5)).map((one) => one.kind), ["settings.changed", "database.schema_changed"]);
  assert.ok(["schema_changes", "settings_changes"].every((id) => design.registry.blindSpots.some((one) => one.id === id)));
});

// ── 8. 원인과 회복 ────────────────────────────────────────────

test("5-1 로그가 빈 답으로 바뀌면 가라앉았다고 하지 않는다", () => {
  const load = traffic(720, { ratio: 0.4, from: 0 });
  for (const empty of [{ requests: 0, errors: 0 }, null]) {
    const { moments } = play(steadyWorld({ functions: (minute) => (minute < 60 ? load(minute) : empty) }), 0, 360);
    assert.ok(moments.every((one) => one.closed.length === 0));
    assert.equal(told(moments, "recovered").length, 0);
  }
});

test("5-1 확인이 끊긴 동안 열린 문제를 닫지 않는다", () => {
  const world = steadyWorld({ isUp: (minute) => minute < 0 });
  const before = play(world, 0, 30);
  const { moments } = play(blocked(world, ["IN-1"], "provider_error"), 31, 180, { before: before.state, log: before.log });
  assert.ok(moments.every((one) => one.open.includes("in-1.site-down")));
  assert.ok(moments.at(-1)!.findings.find((one) => one.ruleId === "in-1.site-down")!.unconfirmedSince !== null);
});

test("8-1 에러를 고친 배포를 원인이라고 하지 않는다", () => {
  const { moments } = play(worldOf({ from: -300, to: 60, functions: traffic(3600, { ratio: 0.2, from: -20, until: 0 }), more: [deploy(0)] }), -21, 60);
  assert.equal(openAt(moments, "pc-7.deploy-regression"), Infinity);
  assert.ok(openAt(moments) < 0);
});

test("8-1 실패가 먼저 시작된 뒤 나간 무관한 배포를 원인이라고 하지 않는다", () => {
  for (const perHour of [720, 3600]) for (const ratio of [0.4, 1]) for (const lead of [5, 10, 20]) {
    const world = worldOf({ from: -300, to: 61, functions: traffic(perHour, { ratio, from: -lead }), more: [deploy(0)] });
    const { moments } = play(world, -lead - 5, 60);
    const name = `시간당 ${perHour}건 ${ratio * 100}% ${lead}분 먼저`;
    assert.equal(openAt(moments, "pc-7.deploy-regression"), Infinity, name);
    assert.ok(moments.filter((one) => one.minute >= 5).every((one) => one.open.length > 0), `${name}: 실패 카드가 없다`);
  }
});

test("8-2 요청이 끊긴 것을 회복이라고 하지 않고, 성공을 보면 회복이라고 한다", () => {
  for (const perHour of [60, 720]) {
    const load = traffic(perHour, { ratio: 0.5, from: 0 });
    const cut = play(worldOf({ from: -240, to: 180, functions: (minute) => (minute < 60 ? load : quiet)(minute) }), 0, 180).moments;
    assert.ok(cut.every((one) => one.closed.length === 0));
    assertNeverFine(cut.slice(15), "functions");
    const fixed = play(worldOf({ from: -240, to: 180, functions: traffic(perHour, { ratio: 0.5, from: 0, until: 60 }) }), 0, 180).moments;
    assert.equal(told(fixed, "recovered").length, 1);
  }
});

test("8-2 5xx가 4xx로 바뀐 것을 회복이라고 하지 않는다", () => {
  const load: Traffic = (minute) => (minute < 60 ? traffic(720, { ratio: 0.5, from: 0 })(minute) : { requests: 12, errors: 0, clientErrors: 12 });
  const { moments } = play(steadyWorld({ functions: load }), 0, 240);
  assert.equal(told(moments, "recovered").length, 0);
  assertNeverFine(moments.slice(15), "functions");
});

test("8-2 원래 4xx가 많은 서비스도 고치면 닫히고, 다음 장애를 다시 알린다", () => {
  const load: Traffic = (minute) => {
    const isBad = minute >= 0 && (minute < 60 || (minute >= 200 && minute < 260));
    return isBad ? { requests: 12, errors: 6, clientErrors: 3 } : { requests: 12, errors: 0, clientErrors: 7 };
  };
  const { moments } = play(steadyWorld({ to: 400, functions: load }), 0, 400);
  assert.ok(told(moments, "recovered").length >= 1, "나아졌다고 하지 않았다");
  assert.ok(told(moments.filter((one) => one.minute >= 200 && one.minute <= 215), "opened").length === 1, "두 번째 장애를 알리지 않았다");
});

test("8-2 프로젝트가 다시 켜져도 안의 서비스가 죽어 있으면 숨기지 않는다", () => {
  const more = [
    fact("supabase.project_status", SUPABASE, "INACTIVE", timeOf(0)), fact("supabase.project_status", SUPABASE, "ACTIVE_HEALTHY", timeOf(20)),
    count("service.healthy", NODE.auth, 1, Array.from({ length: 100 }, () => 0)),
  ];
  const { moments } = play(steadyWorld({ more }), 0, 90);
  assert.deepEqual(calmAt(moments.slice(5)), []);
  assert.ok(moments.at(-1)!.open.includes("sb-1.service-down"));
});

test("8-2 이미 끝난 에러를 다른 이름으로 새로 알리지 않는다", () => {
  const load: Traffic = (minute) => ({ requests: 12, errors: minute >= 0 && minute < 10 ? 12 : minute % 17 === 0 ? 1 : 0 });
  const { moments } = play(steadyWorld({ functions: load, more: [deploy(0)] }), 0, 300);
  assert.equal(told(moments, "opened").length, 1);
});

test("8-2 원인 하나가 풀려도 이어지는 문제를 숨기지 않는다", () => {
  const more = [fact("dns.status", NODE.site, "failed", timeOf(0)), fact("dns.status", NODE.site, "ok", timeOf(40))];
  const { moments } = play(steadyWorld({ isUp: (minute) => minute < 0, more }), 0, 120);
  assert.deepEqual(calmAt(moments.slice(5)), []);
  assert.ok(moments.slice(5).every((one) => one.open.length > 0), "열린 문제가 화면에서 사라졌다");
  assert.deepEqual([told(moments, "opened").length, told(moments, "recovered").length], [1, 0]);
});

test("8-2 다시 읽지 못하게 된 뒤에는 정상화됐다고 알리지 않는다", () => {
  const world = steadyWorld({ isUp: (minute) => minute < 0 || (minute >= 10 && minute < 20) || minute >= 30 });
  const before = play(world, 0, 40);
  const { moments } = play(blocked(world, ["IN-1"], "provider_error"), 41, 180, { before: before.state, log: before.log });
  assert.equal(told(moments, "recovered").length, 0);
});

test("8-3 꺼져 있는 사이 고친 문제를 지금 일이라고 하지 않고 다시 알리지 않는다", () => {
  const [offAt, onAt] = [60, 9 * HOUR];
  const isOn = (minute: number) => minute < offAt || minute >= onAt;
  const load = traffic(720, { ratio: 0.4, from: 0, until: 200 });
  const world = worldOf({ from: -240, to: onAt + 60, functions: (minute) => (isOn(minute) ? load(minute) : null), isOn, more: [deploy(0)] });
  const before = play(world, -30, offAt);
  assert.ok(before.moments.at(-1)!.open.length > 0);
  const { moments } = play(world, onAt, onAt + 60, { before: before.state, log: before.log });
  assert.ok(moments[0]!.findings.filter((one) => one.status === "open").every((one) => one.unconfirmedSince !== null));
  assert.equal(moments[0]!.headlineKey, "headline.unconfirmed");
  assert.equal(told(moments, "reminder").length + told(moments, "opened").length, 0);
  assert.equal(moments.at(-1)!.open.length, 0);
});

test("8-3 꺼지기 전에 한 번 읽은 상태로 꺼져 있던 동안의 문제를 지어내지 않는다", () => {
  const [offAt, onAt] = [60, 9 * HOUR];
  const world = steadyWorld({ to: onAt, more: [fact("dns.status", NODE.site, "failed", timeOf(offAt - 1))] });
  const engine = { world, vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules };
  const { gap, state } = lookBack(engine, play(world, 0, offAt).state, timeOf(offAt), timeOf(onAt));
  assert.deepEqual([gap.findings.length, Object.values(state).filter((one) => one.finding?.status === "open").length], [0, 0]);
});

test("1-6 상태와 지표를 함께 보는 규칙은 꺼져 있던 동안에도 돈다", () => {
  const rules = design.rules.filter((rule) => ["db-6.free-quota", "pc-14.no-backup"].includes(rule.id));
  const [offAt, onAt] = [0, 4 * HOUR];
  const world = sceneWorld(RULE_SCENES["db-6.free-quota"]);
  const engine = { world, vocabulary: design.vocabulary, texts: design.texts.ko, rules };
  const { state } = lookBack(engine, {}, timeOf(offAt), timeOf(Math.min(onAt, SCENE_SPAN.to)));
  const entry = Object.entries(state).find(([id]) => id.startsWith("db-6.free-quota|"))![1];
  assert.equal(entry.verdict, "firing");
});

test("8-3 꺼져 있던 시간을 문제가 이어진 시간으로 세지 않는다", () => {
  const [offAt, onAt] = [60, 9 * HOUR];
  const world = steadyWorld({ to: onAt + 60, more: [fact("dns.status", NODE.site, "failed", timeOf(offAt - 1))] });
  const before = play(world, 0, offAt);
  assert.equal(openAt(before.moments, "in-3.dns-problem"), Infinity);
  const { moments } = play(world, onAt, onAt + 30, { before: before.state, log: before.log });
  assert.ok(openAt(moments, "in-3.dns-problem") > onAt, "켜자마자 이어진 문제라고 했다");
  assert.ok(openAt(moments, "in-3.dns-problem") < Infinity);
});

test("8-6 같은 배포를 다시 연결하면 타임라인에 둘 다 남고 뒤의 것은 되돌리기다", () => {
  const live = [["a", 1], ["b", 2], ["a", 3]].map(([id, minute]) => deployed(String(id), timeOf(Number(minute))));
  const rows = timelineOf(steadyWorld({ more: live }), [], timeOf(5)).filter((one) => one.kind === "deployment.live");
  assert.deepEqual(rows.map((one) => one.message.key), ["event.deployment.rolled_back", "event.deployment.live", "event.deployment.live"]);
});

test("8-7 첫날 급증의 제목에는 배수가 없다", () => {
  const { moments } = play(worldOf({ from: 0, to: 60, api: traffic(6000 + 600) }), 1, 60);
  const finding = moments.at(-1)!.findings.find((one) => one.ruleId === "sb-4.traffic-up")!;
  assert.equal(finding.title.key, "rule.sb-4.traffic-up.title_learning");
  assert.equal(finding.title.params?.times, undefined);
});

// ── 9. 알림 ──────────────────────────────────────────────────

test("9-1 같은 판단을 다시 해도 알림은 한 번이고, 실패하면 간격을 늘려 다시 보낸다", () => {
  const world = steadyWorld({ isUp: (minute) => minute < 0 });
  const whole = play(world, 0, 200);
  // 판단과 기록을 저장했다가 다시 켜고, 마지막 판단을 한 번 더 돌린다.
  const first = play(world, 0, 30);
  const { state, log } = JSON.parse(JSON.stringify({ state: first.state, log: first.log })) as Pick<typeof first, "state" | "log">;
  const second = play(world, 30, 200, { before: state, log });
  const kindsOf = (moments: Moment[]) => told(moments).map((one) => one.kind);
  assert.equal(kindsOf(first.moments).length, 1);
  assert.deepEqual([...kindsOf(first.moments), ...kindsOf(second.moments)], kindsOf(whole.moments));
  const sent = [...told(first.moments), ...told(second.moments)].map((one) => one.dedupeKey);
  assert.equal(new Set(sent).size, sent.length);
  assert.deepEqual([1, 2, 3, 9].map((attempts) => deliveryOf(503, attempts, 60)), [30, 120, 600, 3600].map((afterSec) => ({ result: "retry", afterSec })));
  assert.deepEqual(deliveryOf(429, 1, 60, 7), { result: "retry", afterSec: 7 });
  assert.equal(deliveryOf(null, 1, 60).result, "retry");
  assert.deepEqual(deliveryOf(null, 20, 7 * 3600), { result: "dropped", brokenChannel: false });
});

test("9-2 되다 안 되다 하면 6시간에 6번 넘게 알리지 않는다", () => {
  for (const [down, up] of [[5, 10], [3, 3], [5, 40]] as const) {
    const { moments } = play(steadyWorld({ from: -120, isUp: (minute) => (minute + 120) % (down + up) >= down }), 0, 360);
    assert.ok(told(moments).length >= 1 && told(moments).length <= 6, `${down}/${up}: ${told(moments).length}번`);
  }
});

test("9-2 같은 일을 다른 규칙이 이어받으면 다시 알리지 않는다", () => {
  const { moments } = play(steadyWorld({ functions: traffic(240, { ratio: 1, from: 0 }), more: [deploy(0)] }), 0, 60);
  assert.ok(new Set(moments.flatMap((one) => one.open)).size > 1, "이어받은 규칙이 없다");
  assert.equal(told(moments, "opened").length, 1);
});

test("9-2 정상화를 알린 뒤 다시 고장 나면 한 번 알린다", () => {
  const { moments } = play(steadyWorld({ isUp: (minute) => minute < 10 || (minute >= 20 && minute < 60) }), 0, 90);
  assert.deepEqual(told(moments).map((one) => one.kind), ["opened", "recovered", "opened"]);
});

const byShare = (perHour: number, shares: [from: number, ratio: number][]): Traffic => {
  const parts = shares.map(([from, ratio]) => ({ from, load: traffic(perHour, { ratio, from }) }));
  return (minute) => parts.findLast((one) => minute >= one.from)!.load(minute);
};

test("9-3 답하면 같은 에러를 보는 다른 규칙도 조용하고, 배포 뒤 나빠진 것은 알린다", () => {
  // 켜기 전부터 6%가 실패한다. 잠깐 줄었다가 되돌아오면 앞 한 시간의 두 배라 "늘었어요"가 새로 열린다. 답은 그 문제에도 이어진다.
  const load = byShare(720, [[-240, 0.06], [300, 0.025], [420, 0.065]]);
  const { moments } = play(worldOf({ from: -240, to: 700, functions: load }), 0, 699, { acknowledgeAt: 100 });
  assert.ok(moments.some((one) => one.minute > 420 && one.open.includes("a-10.errors-up")), "이어질 문제가 열리지 않았다");
  assert.ok(moments[101]!.findings.some((one) => one.status === "open" && one.acknowledgedAt !== null), "답한 문제가 없다");
  assert.equal(told(moments.slice(101)).length, 0);
  const world = worldOf({ from: -240, to: 700, functions: byShare(720, [[-240, 0.06], [400, 0.5]]), more: [deploy(400)] });
  assert.ok(told(play(world, 0, 699, { acknowledgeAt: 100 }).moments.slice(400)).length >= 1);
});

test("9-3 답한 규칙을 꺼도 그 답이 다른 규칙의 새 장애를 막지 않는다", () => {
  const load = byShare(720, [[-240, 0], [0, 0.05], [90, 0], [600, 1]]);
  const world = worldOf({ from: -240, to: 700, functions: load });
  const before = play(world, 0, 71, { acknowledgeAt: 70 });
  // 화면에 보이던 문제에만 답했다. 덮여서 보이지 않던 형제 문제에는 답이 없다.
  const acks = Object.fromEntries(Object.entries(before.acks).filter(([id]) => id.startsWith("a-10.errors-up|")));
  assert.equal(Object.keys(acks).length, 1);
  const { moments } = play(world, 72, 699, { before: before.state, log: before.log, acks, rulesOff: ["a-10.errors-up"] });
  assert.ok(told(moments.filter((one) => one.minute >= 600 && one.minute < 615)).length >= 1);
});

test("9-3 큰 장애에 한 답은 끝난 지 한 시간이 지나면 지워져 다음 장애를 알린다", () => {
  const load = byShare(600, [[-240, 0], [0, 0.6], [90, 0], [1200, 1], [1290, 0]]);
  const { moments } = play(worldOf({ from: -240, to: 1400, functions: load }), 0, 1399, { acknowledgeAt: 60 });
  assert.equal(told(moments.slice(61, 1200)).length, 0);
  assert.ok(told(moments.slice(1200, 1211)).length >= 1, "두 번째 장애를 10분 안에 알리지 않았다");
  const isUp = (minute: number) => !(minute >= 0 && minute < 30) && !(minute >= 300 && minute < 330);
  const site = play(steadyWorld({ isUp }), 0, 340, { acknowledgeAt: 10 }).moments;
  assert.ok(told(site.slice(300)).length >= 1, "다시 죽은 사이트를 알리지 않았다");
});

test("9-3 답한 장애가 이어지는 동안 요청이 적어 모르겠다고 하지 않는다", () => {
  const { moments } = play(worldOf({ from: -240, to: 200, functions: byShare(600, [[-240, 0], [0, 1]]) }), 0, 150, { acknowledgeAt: 65 });
  assert.equal(moments[90]!.headlineKey, "headline.acknowledged");
});

test("1-5 요청이 적어도 열리지 않는 사이트를 먼저 말한다", () => {
  const { moments } = play(worldOf({ from: -240, to: 60, functions: traffic(3), api: traffic(3), isUp: (minute) => minute < 0 }), 0, 30, { rulesOff: ["in-1.site-down"] });
  assert.equal(moments[20]!.headlineKey, "headline.site_failing");
});

test("1-3 첫 화면이 되다 안 되다 하면 괜찮다고도 잘 열린다고도 하지 않는다", () => {
  const patterns = [(minute: number) => minute % 2 === 0, (minute: number) => minute % 3 !== 0, (minute: number) => ![0, 3, 6].includes(minute % 10)];
  for (const perHour of [720, 3]) for (const opens of patterns) {
    const { moments } = play(worldOf({ from: -240, to: 120, functions: traffic(perHour), api: traffic(perHour), isUp: (minute) => minute < 0 || opens(minute) }), 0, 119);
    const fine = moments.filter((one) => one.minute >= 10 && ["headline.calm", "headline.site_only"].includes(one.headlineKey));
    assert.equal(fine.length, 0, `시간당 ${perHour}건: ${fine.length}분`);
  }
});

test("8-1 5분 칸으로 채운 기록에서도 먼저 시작한 실패를 배포 탓으로 하지 않는다", () => {
  const cells = (ofMinute: (minute: number) => number) => Array.from({ length: 50 }, (_, i) => [0, 1, 2, 3, 4].reduce((sum, k) => sum + ofMinute(-240 + i * 5 + k), 0));
  const series = (metric: string, ofMinute: (minute: number) => number): IngestItem =>
    ({ type: "metric", metric, target: NODE.functions, start: stamp(-240), stepSec: 300, values: cells(ofMinute), quality: "measured" });
  const failing = (minute: number) => (minute >= -10 ? 10 : 0);
  const base = worldOf({ from: -240, to: 10, more: [deploy(0)] });
  // 1분 칸으로 채워 둔 서버 함수의 값을 빼고 5분 칸만 남긴다.
  const rest = { ...base, series: base.series.filter((one) => !(one.target === NODE.functions && one.metric.startsWith("http."))) };
  const none = ["http.client_errors", "http.timeouts"].map((metric) => series(metric, () => 0));
  const world = addItems(rest, [series("http.requests", () => 10), series("http.server_errors", failing), ...none]);
  const { moments } = play(world, 10, 10);
  assert.ok(moments[0]!.open.includes("a-10.errors-up"));
  assert.ok(!moments[0]!.open.includes("pc-7.deploy-regression"));
});

test("8-1 배포 바로 앞의 짧은 에러 한 번이 배포 탓하기를 막지 않는다", () => {
  const load: Traffic = (minute) => ({ requests: 10, errors: minute === -5 ? 3 : minute >= 0 && minute % 5 < 4 ? 1 : 0 });
  const { moments } = play(worldOf({ from: -240, to: 60, functions: load, more: [deploy(0)] }), 0, 40);
  assert.ok(openAt(moments, "pc-7.deploy-regression") <= 12);
});

test("A-15 접어 둔 문제가 해결됐다가 한 시간 안에 다시 생기면 편 채로 보인다", () => {
  const rules = design.rules.filter((rule) => rule.id === "in-2.cert-expiring");
  const days = (minute: number) => (minute >= 60 && minute < 90 ? 60 : 10);
  const world = steadyWorld({ more: [count("tls.days_left", NODE.site, 0, Array.from({ length: 200 }, (_, i) => days(i)))] });
  const engine = { world, vocabulary: design.vocabulary, texts: design.texts.ko, rules };
  const first = play(world, 1, 30, { rules }).state;
  const id = Object.keys(first).find((key) => key.startsWith("in-2.cert-expiring|"))!;
  let state = fold(first, id, true, timeOf(30));
  const seen: [string, boolean][] = [];
  for (let minute = 31; minute < 150; minute += 1) {
    state = tick(engine, state, timeOf(minute));
    seen.push([state[id]!.finding!.status, state[id]!.finding!.foldedAt !== null]);
  }
  assert.deepEqual(seen[0], ["open", true]);
  assert.ok(seen.some(([status]) => status === "resolved"));
  assert.deepEqual(seen.at(-1), ["open", false]);
});

test("9-3 답한 규칙 하나만 봐도 두 배로 나빠지면 다시 알린다", () => {
  const rules = design.rules.filter((rule) => rule.id === "a-10.failing-now");
  const world = worldOf({ from: -240, to: 20 * HOUR, functions: byShare(300, [[-240, 0.06], [10 * HOUR, 0.18]]) });
  const { moments } = play(world, 0, 20 * HOUR, { rules, acknowledgeAt: 300 });
  assert.equal(told(moments.filter((one) => one.minute > 300 && one.minute < 10 * HOUR)).length, 0);
  assert.deepEqual(told(moments.filter((one) => one.minute >= 10 * HOUR)).map((one) => one.kind)[0], "worse");
});

test("9-3 벌어진 일에 답하면 재알림이 멈추고 답은 다시 열려도 이어진다", () => {
  const world = worldOf({ from: -240, to: 6 * HOUR, functions: traffic(720), api: traffic(1080), isUp: (minute) => minute < 0 || (minute >= 200 && minute < 240) });
  const plain = play(world, 0, 5 * HOUR).moments;
  assert.ok(told(plain, "reminder").length >= 3);
  const { moments } = play(world, 0, 5 * HOUR, { acknowledgeAt: 10 });
  assert.equal(told(moments.slice(10)).length, 0);
  assert.equal(moments.at(-1)!.headlineKey, "headline.acknowledged");
});

test("9-3 끈 규칙이 있는 노드는 문제 없다고 하지 않고, 감시가 끊긴 알림은 끌 수 없다", () => {
  const { moments } = play(steadyWorld(), 0, 60, { rulesOff: ["a-10.failing-now"] });
  assert.deepEqual(says(moments, "functions"), []);
  assert.equal(stateOf(moments.at(-1)!, NODE.functions).reason, "rule_off");
  const cut = play(blocked(steadyWorld(), ["OP-1", "AP-4"], "token_invalid"), 0, 5, { rulesOff: ["a-6.reconnect"] }).moments;
  assert.ok(told(cut).length > 0);
});

test("9-3 끈 규칙이 볼 장애가 나도 첫 문장이 괜찮다고 하지 않는다", () => {
  const broken = play(steadyWorld({ functions: traffic(720, { ratio: 1, from: 0 }) }), 0, 60, { rulesOff: ["a-10.failing-now", "a-10.errors-up"] }).moments;
  assertNeverFine(broken.slice(2), "functions");
  const down = play(steadyWorld({ isUp: (minute) => minute < 0 }), 0, 60, { rulesOff: ["in-1.site-down"] }).moments;
  assert.deepEqual(calmAt(down.slice(3)), []);
  assert.equal(stateOf(down.at(-1)!, NODE.site).summary.key, "summary.site_failing");
});

test("9-3 확인하지 못하는 동안 누른 확인했어요를 잃지 않는다", () => {
  const world = steadyWorld({ isUp: (minute) => minute < 0 });
  const before = play(world, 0, 30);
  const { moments } = play(blocked(world, ["IN-1"], "provider_error"), 31, 60, { before: before.state, log: before.log, acknowledgeAt: 40 });
  assert.ok(moments.at(-1)!.findings.find((one) => one.ruleId === "in-1.site-down")!.acknowledgedAt !== null);
  const fixed = play(steadyWorld({ isUp: (minute) => minute < 0 || minute >= 30 }), 0, 31, { acknowledgeAt: 31 });
  assert.ok(fixed.moments.at(-1)!.findings.find((one) => one.ruleId === "in-1.site-down")!.acknowledgedAt !== null);
});

test("9-3 헬스 주소 규칙을 꺼도 그 주소가 실패하면 괜찮다고 하지 않는다", () => {
  const { moments } = play(sceneWorld(RULE_SCENES["in-1.health-failing"]), 3, 60, { rulesOff: ["in-1.health-failing"] });
  assert.deepEqual(calmAt(moments), []);
});

test("9-5 지난주 알림과 타임라인은 지난주의 문제를 연다", () => {
  const week = 7 * DAY;
  const isDown = (minute: number) => (minute >= 0 && minute < 10) || (minute >= week && minute < week + 10);
  const world = worldOf({ from: -10, to: week + 60, functions: traffic(12), isUp: (minute) => !isDown(minute) });
  const past = play(world, 0, 30);
  const now = play(world, week - 5, week + 5, { before: past.state, log: past.log });
  // 저장해 둔 문제들(finding 테이블)에서 이름과 처음 열린 시각으로 찾는다.
  const saved = [past.moments.at(-1)!, now.moments.at(-1)!].flatMap((one) => one.findings);
  const find = (id: string, openedAt: string) => saved.filter((one) => one.id === id && one.startedAt === openedAt);
  const [first, second] = [told(past.moments, "opened")[0]!, told(now.moments, "opened")[0]!];
  assert.equal(first.findingId, second.findingId);
  assert.deepEqual(find(first.findingId, first.openedAt).map((one) => one.status), ["resolved"]);
  assert.deepEqual(find(second.findingId, second.openedAt).map((one) => one.status), ["open"]);
  const rows = timelineOf(world, saved, timeOf(week + 5)).filter((one) => one.kind === "finding.opened");
  assert.deepEqual(rows.map((one) => one.openedAt), [second.openedAt, first.openedAt]);
});

test("9-6 알림 주소가 막혔거나 사라지면 다시 보내지 않고 채널이 고장 났다고 한다", () => {
  for (const status of [401, 403, 404, 410]) assert.deepEqual(deliveryOf(status, 1, 0), { result: "dropped", brokenChannel: true });
  assert.deepEqual(deliveryOf(400, 1, 0), { result: "dropped", brokenChannel: false });
});

/** 날마다 02:00(한국 시각)부터 10분 동안 400건이 오는 배치. extra는 오늘만 더 오는 요청이다. */
function batchDay(extra: number): Moment[] {
  const batchAt = 2 * HOUR;
  const minuteOfDay = (minute: number) => (((ZERO / 60 + 9 * HOUR + minute) % DAY) + DAY) % DAY;
  const base = (minute: number) => (minuteOfDay(minute) >= batchAt && minuteOfDay(minute) < batchAt + 10 ? 41 : 1);
  const startAt = Array.from({ length: DAY }, (_, i) => i).find((minute) => minuteOfDay(minute) === batchAt)!;
  const from = startAt - 4 * HOUR;
  const halves = Array.from({ length: 9 * 48 }, (_, i) => from - 9 * DAY + i * 30);
  const values = halves.map((start) => Array.from({ length: 30 }, (_, i) => base(start + i)).reduce((sum, one) => sum + one, 0));
  const past: IngestItem = { type: "metric", metric: "http.requests", target: NODE.api, start: stamp(halves[0]!), stepSec: 1800, quality: "measured", values };
  const world = worldOf({ from, to: startAt + 2 * HOUR, api: (minute) => ({ requests: base(minute) + (minute >= startAt ? extra : 0), errors: 0 }), more: [past] });
  return play(world, startAt - HOUR, startAt + 2 * HOUR).moments;
}

test("9-9 날마다 도는 배치는 급증이 아니고, 평소와 다른 급증은 알린다", () => {
  assert.equal(told(batchDay(0)).length, 0);
  assert.ok(batchDay(0).every((one) => !one.open.includes("sb-4.traffic-up")));
  assert.ok(told(batchDay(100)).length > 0);
});
