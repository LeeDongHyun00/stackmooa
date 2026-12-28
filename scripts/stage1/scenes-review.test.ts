// 옳은 답을 적은 장면들(7-1)의 둘째 묶음. 따로 한 검토와 무작위 상황(random-scenes.test.ts)에서 나온 것이다. scenes.test.ts와 같은 뜻으로, Rust 엔진도 모두 통과해야 한다.
//   node --test scenes-review.test.ts

import assert from "node:assert/strict";
import { test } from "node:test";
import type { CoverageUpdate, IngestItem } from "../../docs/stage1/contracts/ingest.ts";
import type { EdgeFlow, Finding, TargetState } from "../../docs/stage1/contracts/screen.ts";
import { cardOf } from "./lib/card.ts";
import { advisor, fact, SUPABASE, NODE, VERCEL } from "./lib/demo-data.ts";
import { visibleFindings } from "./lib/engine.ts";
import { flowOf } from "./lib/flow.ts";
import { headlineOf, statesOf } from "./lib/home.ts";
import { countsOf, learningDaysLeft } from "./lib/monitor.ts";
import { lookBack } from "./lib/off-gap.ts";
import { falselyFine, fineWithFew, oldCardValues, oldFlows, quietGroups, silentCards, unsaidSlow } from "./lib/state-check.ts";
import { atItsWorst, remember, type Steps } from "./lib/steps.ts";
import { rememberUnread, unreadEntries, unreadTimes, type Unread } from "./lib/unread.ts";
import {
  CLIENT, collectedAt, count, DATA_API, DATABASE, deploy, design, FUNCTIONS, HOUR, play, quiet, randomTraffic, say, SITE, stamp, timeOf, traffic, worldOf,
  type Moment, type Setup, type Traffic,
} from "./lib/scenes.ts";
import { timelineOf } from "./lib/timeline.ts";
import { addItems, seconds, USUAL_STEP_SEC, type World } from "./lib/world.ts";

const DAY = 24 * HOUR;
const NO_NEWS = "headline.acknowledged";
const told = (moments: Moment[], kind?: string) => moments.flatMap((one) => one.notices).filter((one) => !kind || one.kind === kind);
const firstAt = (moments: Moment[], has: (one: Moment) => boolean): number => moments.find(has)?.minute ?? Infinity;
const lineOf = (moment: Moment, target: string) => moment.states.find((one) => one.target === target)!.summary;
const steadyWorld = (setup: Partial<Setup> = {}): World => worldOf({ from: -240, to: 400, functions: traffic(720), api: traffic(1080), ...setup });
const phases = (perHour: number, list: [from: number, ratio: number][]): Traffic => {
  const parts = list.map(([from, ratio]) => ({ from, load: traffic(perHour, { ratio, from }) }));
  return (minute) => parts.findLast((one) => minute >= one.from)!.load(minute);
};
const rejected = (perHour: number, from = 0): Traffic => (minute) => {
  const row = traffic(perHour)(minute)!;
  return { ...row, clientErrors: minute >= from ? row.requests : 0 };
};
function blocked(world: World, itemIds: string[], reason: CoverageUpdate["reason"], at = 0): World {
  return addItems(world, world.coverage.filter((row) => row.capability === "on" && itemIds.includes(row.itemId)).map(({ since: _, ...row }): CoverageUpdate =>
    ({ ...row, reading: "unavailable", reason, lastSuccessAt: stamp(at - 1), lastAttemptAt: stamp(at) })));
}

// ── 덮기 ─────────────────────────────────────────────────────

test("8-2 약한 문제가 더 심한 문제를 가리지 않고, 심한 것 하나만 알린다", () => {
  const more = [fact("dns.status", NODE.site, "wrong_target", timeOf(0))];
  for (const acknowledgeAt of [undefined, 60]) {
    const { moments } = play(steadyWorld({ more, isUp: (minute) => minute < 200 }), 0, 260, { acknowledgeAt });
    const after = moments.filter((one) => one.minute >= 203);
    assert.ok(after.every((one) => one.open.includes("in-1.site-down") && !one.open.includes("in-3.dns-problem")), "약한 문제가 앞에 섰다");
    assert.ok(after.every((one) => one.tone === "critical"));
    const sent = told(moments.filter((one) => one.minute >= 200 && one.minute < 210));
    assert.deepEqual(sent.map((one) => [one.kind, one.severity]), [["worse", "critical"]]);
  }
});

test("8-2 배포 뒤의 작은 문제가 한참 뒤 전부 실패로 번지면 더 나빠졌다고 알린다", () => {
  const world = steadyWorld({ functions: phases(720, [[-240, 0], [0, 0.05], [75, 1]]), more: [deploy(0)] });
  const { moments } = play(world, 0, 120);
  assert.ok(moments[40]!.open.includes("pc-7.deploy-regression"));
  assert.ok(told(moments.filter((one) => one.minute >= 75 && one.minute <= 90), "worse").length === 1, "15분 안에 알리지 않았다");
});

test("8-2 등급이 오르내려도 같은 고장의 이름이 번갈아 나오지 않는다", () => {
  // 조금 실패하다 12분 동안 절반이 실패하고, 그 뒤 요청이 다섯 배로 늘어 비율만 내려간다. 위험으로 올랐던 문제가 주의로 내려온다.
  const small = phases(720, [[-240, 0], [0, 0.04], [40, 0.5]]);
  const load: Traffic = (minute) => (minute < 52 ? small : traffic(3600, { ratio: 0.04, from: 52 }))(minute);
  const { moments } = play(steadyWorld({ functions: load, more: [deploy(0)] }), 0, 200);
  assert.ok(moments.some((one) => one.findings.some((finding) => finding.severity === "warning" && finding.peakSeverity === "critical")), "등급이 내려오는 장면이 아니다");
  const names = moments.flatMap((one) => one.open.filter((id) => id.startsWith("pc-7.") || id.startsWith("a-10.")).slice(0, 1));
  const changes = names.filter((name, i) => i > 0 && name !== names[i - 1]).length;
  assert.ok(names.includes("a-10.errors-up") && names.includes("pc-7.deploy-regression"), "이름이 둘 나오는 장면이 아니다");
  assert.equal(changes, 1);
});

test("8-2 크게 죽었다 살아난 뒤에도 일부가 계속 실패하면 카드를 숨기지 않는다", () => {
  const ratioAt = (minute: number) => (minute < 0 ? 0 : minute < 40 ? 1 : 0.1);
  const shown = [1, 2, 3, 4].map((seed) => {
    const more = [fact("supabase.project_status", SUPABASE, "INACTIVE", timeOf(0)), fact("supabase.project_status", SUPABASE, "ACTIVE_HEALTHY", timeOf(40))];
    const { moments } = play(worldOf({ from: -240, to: 300, functions: traffic(720), api: randomTraffic(seed, 120, -240, 300, ratioAt), more }), 0, 299);
    return moments.filter((one) => one.minute >= 75 && one.open.some((id) => id.startsWith("a-10."))).length;
  });
  assert.ok(shown.reduce((sum, one) => sum + one, 0) >= 0.6 * 4 * 225, `보인 시간 ${shown.join(", ")}분`);
});

// ── 첫 문장의 순서 ──────────────────────────────────────────────

test("9-3 한 곳에 답한 뒤 다른 곳이 실패하면 새로운 문제가 없다고 하지 않는다", () => {
  const down = (minute: number) => minute < 0;
  const elsewhere: [string, Partial<Setup>][] = [
    ["규칙이 열리지 않을 만큼 적은 실패", { functions: phases(20, [[-240, 0], [60, 0.4]]) }], ["모두 4xx", { functions: rejected(720, 60) }],
  ];
  for (const [name, setup] of elsewhere) {
    const { moments } = play(steadyWorld({ isUp: down, ...setup }), 0, 120, { acknowledgeAt: 10, rulesOff: ["a-10.failing-now", "a-10.errors-up"] });
    assert.equal(moments[40]!.headlineKey, NO_NEWS, name);
    assert.deepEqual(moments.filter((one) => one.minute >= 85 && one.headlineKey === NO_NEWS).map((one) => one.minute), [], name);
  }
});

test("9-3 멈춘 프로젝트에 답하면 그 안의 실패를 새로운 문제라고 하지 않는다", () => {
  const more = [fact("supabase.project_status", SUPABASE, "INACTIVE", timeOf(0))];
  const { moments } = play(steadyWorld({ api: traffic(1080, { ratio: 1, from: 0 }), more }), 0, 90, { acknowledgeAt: 20 });
  assert.ok(moments.filter((one) => one.minute >= 20).every((one) => one.headlineKey === NO_NEWS));
});

test("1-4 로그인 벽 때문에 첫 화면만 못 볼 때는 보이는 실패를 먼저 말한다", () => {
  const { moments } = play(blocked(steadyWorld({ functions: traffic(720, { ratio: 0.03, from: -60 }) }), ["IN-1"], "site_blocks_probe"), 0, 60, { rulesOff: ["a-10.failing-now", "a-10.errors-up"] });
  assert.equal(moments[30]!.headlineKey, "headline.some_failing");
  const fine = play(blocked(steadyWorld(), ["IN-1"], "site_blocks_probe"), 0, 60).moments;
  assert.equal(fine[30]!.headlineKey, "headline.unknown");
});

// ── A failure now, and places nobody can read ───────────────────────

/** The key never had the permission for the logs of Supabase, so no problem is open about it. Nobody reads the requests to its places. */
const withoutPermission = (setup: Partial<Setup> = {}): World => {
  const world = steadyWorld(setup);
  return addItems(world, world.coverage.filter((row) => row.capability === "on" && ["SB-4", "SB-5"].includes(row.itemId)).map(({ since: _, ...row }): CoverageUpdate =>
    ({ ...row, capability: "needs_setup", reading: null, reason: "missing_permission", lastSuccessAt: null, lastAttemptAt: stamp(-2 * DAY), staleAfter: null })));
};
const NO_ALARMS = { rulesOff: ["in-1.site-down", "in-1.site-flapping", "a-10.failing-now", "a-10.errors-up"] };
const headlines = (moments: Moment[]) => [...new Set(moments.map((one) => [one.tone, one.told.message.key, one.told.detail?.key].join(" ")))];

test("a permission missing for days does not hide a site that fails every other minute", () => {
  const before = play(withoutPermission(), 0, 20).moments;
  assert.deepEqual(headlines(before.slice(5)), ["unknown headline.no_permission headline.some_unread"]);
  const failing = withoutPermission({ isUp: (minute) => minute < 0 || minute % 2 === 0 });
  assert.deepEqual(headlines(play(failing, 0, 60).moments.slice(20)), ["warning rule.in-1.site-flapping.title "]);
  const { moments } = play(failing, 0, 60, NO_ALARMS);
  assert.deepEqual(headlines(moments.slice(20)), ["unknown headline.site_failing headline.partly_unread_more"], "and so it is with the rule off");
  assert.equal(moments.at(-1)!.told.detail!.params!["node"]!.value, DATA_API);
});

test("failed requests come before places nobody can read, refused ones after them", () => {
  const failing = play(withoutPermission({ functions: traffic(720, { ratio: 0.1, from: 0 }) }), 0, 60, NO_ALARMS).moments;
  assert.deepEqual(headlines(failing.slice(30)), ["unknown headline.some_failing headline.partly_unread_more"]);
  assert.equal(failing.at(-1)!.told.message.params!["node"]!.value, FUNCTIONS);
  const refusing = play(withoutPermission({ functions: rejected(720) }), 0, 60, NO_ALARMS).moments;
  assert.deepEqual(headlines(refusing.slice(30)), ["unknown headline.unknown headline.unknown_where"]);
});

test("where few requests come, the line below holds how many failed", () => {
  const few: Traffic = (minute) => ({ requests: minute % 30 === 0 ? 1 : 0, errors: minute === 30 ? 1 : 0 });
  const { moments } = play(withoutPermission({ functions: few }), 0, 60);
  assert.deepEqual(headlines(moments.slice(32)), ["unknown headline.undecided headline.failing_few_where"]);
  assert.deepEqual(moments.at(-1)!.told.detail!.params, { node: { type: "node", value: FUNCTIONS }, failed: { type: "count", value: 1 } });
});

test("what a place showed before it went silent is not now", () => {
  const world = blocked(steadyWorld({ functions: traffic(720, { ratio: 0.1, from: -60 }) }), ["AP-4"], "provider_error");
  const { moments } = play(world, 0, 20, NO_ALARMS);
  assert.deepEqual([...new Set(moments.map((one) => one.tone))], ["unknown"]);
  assert.ok(headlines(moments).every((one) => !one.includes("failing")), headlines(moments).join());
});

test("behind a login wall the health address can still be seen failing", () => {
  const health = count("probe.health_ok", SITE, -30, Array.from({ length: 90 }, () => 0));
  const { moments } = play(blocked(withoutPermission({ more: [health] }), ["IN-1"], "site_blocks_probe"), 0, 30, { rulesOff: design.rules.filter((one) => one.id.startsWith("in-1.")).map((one) => one.id) });
  assert.deepEqual(headlines(moments), ["unknown headline.health_failing headline.partly_unread_more"]);
});

test("a failure the user answered does not come before the places nobody can read", () => {
  const { moments } = play(withoutPermission({ functions: traffic(720, { ratio: 1, from: 0 }) }), 0, 60, { acknowledgeAt: 20 });
  assert.ok(headlines(moments.slice(21)).every((one) => !one.includes("failing")), headlines(moments.slice(21)).join());
});

test("an old problem nobody can confirm stays in the line below a failure that shows now", () => {
  const world = steadyWorld({ functions: traffic(720, { ratio: 0.03, from: 30 }), api: traffic(1080, { ratio: 1, from: 0 }) });
  const begun = play(world, 0, 29);
  const { moments } = play(blocked(world, ["SB-4"], "provider_error", 30), 30, 120, { before: begun.state, log: begun.log });
  const late = headlines(moments.slice(80));
  assert.deepEqual(late, ["unknown headline.some_failing headline.unconfirmed"]);
});

// ── A site that opens only now and then ─────────────────────────────

const FLAPPING = "in-1.site-flapping";
const flappingAt = (moments: Moment[]) => moments.filter((one) => one.open.includes(FLAPPING)).map((one) => one.minute);
const titleAt = (moments: Moment[], minute: number) => {
  const { title } = moments.find((one) => one.minute === minute)!.findings.find((one) => one.ruleId === FLAPPING)!;
  return [title.params!["failed"]!.value, title.params!["count"]!.value];
};

test("a site that fails every other minute is a problem, and its title holds the numbers", () => {
  const { moments } = play(steadyWorld({ isUp: (minute) => minute < 0 || minute % 2 === 1 }), 0, 60);
  const open = flappingAt(moments);
  assert.ok(open[0]! <= 6, `opened at ${open[0]}`);
  assert.equal(open.length, 60 - open[0]! + 1);
  assert.deepEqual(titleAt(moments, 30), [5, 10]);
  assert.deepEqual([moments[30]!.tone, moments[30]!.told.message.key], ["warning", "rule.in-1.site-flapping.title"]);
  assert.ok(moments.every((one) => !one.open.includes("in-1.site-down")));
  assert.equal(moments.flatMap((one) => one.notices).filter((notice) => notice.findingId.startsWith(FLAPPING)).length, 1);
});

test("two failed checks of the last ten are no problem, the third is one", () => {
  const failing = (minutes: number[]) => play(steadyWorld({ isUp: (minute) => !minutes.includes(minute) }), 0, 30).moments;
  assert.deepEqual(flappingAt(failing([5, 9])), []);
  assert.deepEqual(flappingAt(failing([5, 9, 16])), [], "never three within ten checks");
  assert.ok(flappingAt(failing([5, 9, 13])).length > 0);
});

test("it is over after ten good checks in a row, not after nine", () => {
  const { moments } = play(steadyWorld({ isUp: (minute) => ![5, 9, 13].includes(minute) }), 0, 40);
  const open = flappingAt(moments);
  assert.equal(open.at(-1), 23, "the failed check of minute 13 is one of the last ten until then");
  assert.equal(moments.find((one) => one.minute === 24)!.findings.find((one) => one.ruleId === FLAPPING)!.recovery?.key, "rule.in-1.site-flapping.resolved");
});

test("with a check missing among the ten the problem closes, but nobody says that all is well", () => {
  const { moments } = play(steadyWorld({ isUp: (minute) => ![5, 9, 13].includes(minute), isOn: (minute) => minute !== 17 }), 0, 40);
  assert.equal(flappingAt(moments).at(-1), 23);
  const closed = moments.find((one) => one.minute === 24)!.findings.find((one) => one.ruleId === FLAPPING)!;
  assert.deepEqual([closed.status, closed.recovery], ["resolved", null]);
});

test("checks made while this PC was offline are not counted", () => {
  const isOn = (minute: number) => minute < 0 || minute % 5 !== 0;
  const { moments } = play(steadyWorld({ isOn, isUp: (minute) => minute < 0 || minute % 5 !== 0 }), 0, 60);
  assert.deepEqual(flappingAt(moments), []);
  const some = play(steadyWorld({ isOn, isUp: (minute) => minute < 0 || minute % 5 > 1 }), 0, 60).moments;
  assert.deepEqual(flappingAt(some), [], "one failure in five minutes is two of the last ten");
});

test("an outage that is over leaves no second problem behind, one that goes on now and then does", () => {
  const once = play(steadyWorld({ isUp: (minute) => minute < 0 || minute >= 20 }), 0, 90).moments;
  assert.deepEqual(flappingAt(once), []);
  assert.ok(once.flatMap((one) => one.notices).every((notice) => !notice.findingId.startsWith(FLAPPING)));
  const again = play(steadyWorld({ isUp: (minute) => minute < 0 || (minute >= 20 && minute % 3 !== 0) }), 0, 90).moments;
  assert.ok(flappingAt(again)[0]! <= 30, `shown at ${flappingAt(again)[0]}`);
  assert.ok(flappingAt(again).includes(90));
});

test("a health address that answers only now and then is a problem of its own", () => {
  const health = (isUp: (minute: number) => boolean) => [fact("probe.has_health_url", SITE, true, timeOf(-240)), count("probe.health_ok", SITE, -239, Array.from({ length: 300 }, (_, i) => Number(isUp(i - 240))))];
  const more = health((minute) => minute < 0 || minute % 2 === 1);
  const { moments } = play(steadyWorld({ more }), 0, 60);
  assert.ok(moments.slice(8).every((one) => one.open.includes("in-1.health-flapping") && !one.open.includes(FLAPPING)));
  const both = play(steadyWorld({ more, isUp: (minute) => minute < 0 || minute % 2 === 1 }), 0, 60).moments;
  assert.ok(both.slice(8).every((one) => !one.open.includes("in-1.health-flapping") && one.open.includes(FLAPPING)), "one cause is told once");
});

/** A permission that was there is gone: the warning of our own keys. */
const lostPermission = (setup: Partial<Setup> = {}): World => blocked(steadyWorld(setup), ["SB-4", "SB-5"], "missing_permission", 0);

test("of two problems equally serious the one of the service comes before the one of our keys", () => {
  const { moments } = play(lostPermission({ isUp: (minute) => minute % 2 === 0 }), 0, 60);
  const last = moments.at(-1)!;
  const shown = last.findings.filter((one) => one.status === "open").map((one) => one.ruleId);
  assert.deepEqual(shown.slice(0, 2), [FLAPPING, "a-6.permission-lost"], "though both began in the same minute and ours comes first by name");
  assert.equal(last.told.message.key, "rule.in-1.site-flapping.title");
});

test("a failure no rule names stands before the warning of our keys, which goes into the line below", () => {
  const { moments } = play(lostPermission({ functions: traffic(720, { ratio: 0.1, from: 0 }) }), 0, 60, NO_ALARMS);
  assert.deepEqual(headlines(moments.slice(30)), ["warning headline.some_failing rule.a-6.permission-lost.title"]);
  const calm = play(lostPermission(), 0, 60, NO_ALARMS).moments;
  assert.ok(headlines(calm.slice(30)).every((one) => one.startsWith("warning rule.a-6.permission-lost.title")), headlines(calm.slice(30)).join());
});

test("where few requests come the warning of our keys stays above, with the failures below", () => {
  const few: Traffic = (minute) => ({ requests: minute % 30 === 0 ? 1 : 0, errors: minute === 30 ? 1 : 0 });
  const { moments } = play(lostPermission({ functions: few }), 0, 60);
  assert.deepEqual(headlines(moments.slice(35)), ["warning rule.a-6.permission-lost.title headline.failing_few_where"]);
});

test("8-3 프로젝트 상태가 나빠진 순간부터 괜찮다고 하지 않고, 알림은 2분 뒤에 보낸다", () => {
  const more = [fact("supabase.project_status", SUPABASE, "INACTIVE", timeOf(0)), fact("supabase.project_status", SUPABASE, "RESTORE_FAILED", timeOf(30))];
  const world = steadyWorld({ more });
  const { moments } = play(world, 0, 60);
  assert.deepEqual(moments.filter((one) => one.minute >= 1 && one.tone === "calm").map((one) => one.minute), []);
  assert.equal(firstAt(moments, (one) => one.notices.some((notice) => notice.findingId.startsWith("sb-1.project-unhealthy"))), 32);
  // 정상으로 돌아온 것을 보지 못하고 닫힌 문제는 무엇을 닫았는지만 적는다.
  const saved = [moments[40]!, moments[20]!].flatMap((one) => one.findings).filter((one, i, all) => all.findIndex((other) => other.id === one.id) === i);
  const closed = timelineOf(world, saved, timeOf(60)).filter((one) => one.kind === "finding.resolved" && one.findingId!.startsWith("sb-1.project-stopped"));
  assert.deepEqual(closed.map((one) => say(one.message)), ["알림을 닫았어요: “Supabase 프로젝트가 멈춰 있어요”"]);
});

// ── 요청이 적은 곳 ─────────────────────────────────────────────

test("1-3 요청이 적은 곳에서 성공이 잠깐 이어져도 실패가 끝났다고 하지 않고, 오래 이어지면 괜찮다고 한다", () => {
  // 시간당 6건. 한 시간에 한 건씩 세 번 실패한 뒤로는 모두 성공한다.
  const load: Traffic = (minute) => ({ requests: minute % 10 === 0 ? 1 : 0, errors: [-180, -120, -60].includes(minute) ? 1 : 0 });
  const { moments } = play(worldOf({ from: -12 * HOUR, to: 6 * HOUR, functions: traffic(720), api: load }), 1, 6 * HOUR - 1);
  assert.equal(moments[10]!.headlineKey, "headline.undecided");
  const back = firstAt(moments, (one) => one.tone === "calm");
  assert.ok(back >= 30 && back <= 180, `${back}분에 돌아왔다`);
});

test("3-1 요청이 몇 건뿐이라도 모두 4xx면 괜찮다고 하지 않고 노드에 거절한 건수를 적는다", () => {
  const { moments } = play(steadyWorld({ functions: rejected(4) }), 60, 240);
  assert.deepEqual(moments.filter((one) => one.tone === "calm").map((one) => one.minute), []);
  assert.equal(lineOf(moments.at(-1)!, FUNCTIONS).key, "summary.refused");
});

test("1-3 5분마다 몰아서 받아도 붉은 선 옆에 문제 없다고 적지 않는다", () => {
  const api = randomTraffic(7, 300, -240, 400, (minute) => (minute >= 0 ? 0.1 : 0));
  const seenLate = Array.from({ length: 60 }, (_, i) => 20 + i).map((minute) => {
    const readTo = Math.floor(minute / 5) * 5 - 3;
    const late: Traffic = (at) => (at < readTo ? api(at) : null);
    return play(steadyWorld({ api: late }), minute, minute, { rulesOff: ["a-10.failing-now", "a-10.errors-up"] }).moments[0]!;
  });
  assert.deepEqual(seenLate.filter((one) => lineOf(one, DATA_API).key !== "summary.failed").map((one) => one.minute), []);
  // 실패율이 낮으면 첫 문장은 우연히 끝난 것으로 볼 때가 있다. 한 번 읽는 사이(5분)를 넘지 않는다.
  assert.ok(seenLate.filter((one) => one.tone === "calm").length <= 5);
});

test("1-3 늦게 받는 동안 막 시작한 실패도 읽은 끝에서 거슬러 세어 노드에 적는다", () => {
  // 0분부터 10%가 실패하고 5분까지만 읽었다. 13분에 "지금"에서 거슬러 세면 2분어치밖에 보이지 않는다.
  const load = traffic(720, { ratio: 0.1, from: 0 });
  const moment = play(steadyWorld({ functions: (minute) => (minute < 5 ? load(minute) : null) }), 13, 13, { rulesOff: ["a-10.failing-now", "a-10.errors-up"] }).moments[0]!;
  assert.equal(lineOf(moment, FUNCTIONS).key, "summary.failed");
});

/** 낮 9시간만 요청이 오는 곳. 0분이 낮의 시작이고, 지난 열흘도 같았다. */
function dayOnly(perHour: number, today: Traffic, to: number): World {
  const isDay = (minute: number) => ((minute % DAY) + DAY) % DAY < 9 * HOUR;
  const from = -4 * HOUR;
  const halves = Array.from({ length: 10 * 48 }, (_, i) => from - 10 * DAY + i * 30);
  const past: IngestItem = { type: "metric", metric: "http.requests", target: DATA_API, start: stamp(halves[0]!), stepSec: 1800, values: halves.map((start) => (isDay(start) ? perHour / 2 : 0)), quality: "measured" };
  return worldOf({ from, to, functions: traffic(720), api: (minute) => (isDay(minute) ? today(minute) : { requests: 0, errors: 0 }), more: [past] });
}

test("3-6 낮에만 쓰는 곳이 낮에 끊기면 말하고, 밤에 조용한 것은 끊겼다고 하지 않는다", () => {
  const cut = play(dayOnly(60, (minute) => (minute < 4 * HOUR ? traffic(60) : quiet)(minute), 400), 200, 399).moments;
  assert.ok(cut.filter((one) => one.minute >= 275).every((one) => one.tone !== "calm"), "낮에 끊긴 것을 놓쳤다");
  const night = play(dayOnly(600, traffic(600), 700), 500, 699).moments;
  assert.ok(night.filter((one) => one.minute >= 9 * HOUR + 40).every((one) => one.tone === "calm"), "밤마다 끊겼다고 한다");
});

test("3-6 평소가 0건인 밤에는 요청이 줄었다는 문제를 닫는다", () => {
  const { moments } = play(dayOnly(1200, (minute) => (minute < 5 * HOUR ? traffic(1200) : traffic(120))(minute), 700), 280, 699);
  assert.ok(moments.some((one) => one.open.includes("sb-4.traffic-down")), "줄었다는 문제가 열리지 않았다");
  const last = moments.at(-1)!;
  assert.ok(!last.open.includes("sb-4.traffic-down") && last.tone === "calm", last.headline);
});

// ── 꺼짐과 절전 ───────────────────────────────────────────────

test("1-8 절전에서 깨어 첫 수집이 1분 늦어도 값을 못 가져온다고 알리지 않는다", () => {
  for (const wake of [45, 480]) {
    const world = steadyWorld({ to: 700 });
    const before = play(world, -5, 0);
    // 깨어난 분에는 아직 아무것도 새로 읽지 못했다.
    const waking = play(world, wake, wake, { before: before.state, log: before.log, stopsAt: 0, runningSince: wake });
    const after = play(world, wake + 1, wake + 20, { before: waking.state, log: waking.log, runningSince: wake });
    assert.deepEqual(told([...waking.moments, ...after.moments]).map((one) => one.findingId), [], `${wake}분 절전`);
  }
});

test("1-8 깨어난 뒤에도 30분 넘게 읽지 못하면 알리고, 자기 전에 열린 문제는 읽을 때까지 닫지 않는다", () => {
  const world = steadyWorld({ to: 700 });
  const stuck = blocked(world, ["DB-5", "SB-4"], "provider_error");
  const asleep = play(stuck, 0, 40);
  assert.ok(asleep.moments.at(-1)!.open.includes("a-6.no-data"));
  const awake = play(stuck, 100, 110, { before: asleep.state, log: asleep.log, runningSince: 100 });
  assert.ok(awake.moments.every((one) => one.open.includes("a-6.no-data")), "읽지 못했는데 닫았다");
  const fresh = play(stuck, 100, 140, { runningSince: 100 }).moments;
  const at = firstAt(fresh, (one) => one.open.includes("a-6.no-data"));
  assert.ok(at >= 130 && at <= 131, `${at}분`);
});

test("1-6 꺼져 있던 동안 만료된 토큰은 켠 때 시작된 문제로 적는다", () => {
  const [off, on] = [0, 480];
  const world = blocked(steadyWorld({ to: 500 }), ["DB-5", "SB-4"], "token_expired", on);
  const before = play(steadyWorld({ to: 500 }), -5, off).state;
  const engine = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules };
  const { gap, state } = lookBack({ ...engine, world }, before, timeOf(off), timeOf(on));
  assert.deepEqual(gap.findings.filter((one) => one.ruleId.startsWith("a-6.")), []);
  const { moments } = play(world, on, on + 5, { before: state, runningSince: on });
  assert.deepEqual(moments.at(-1)!.findings.filter((one) => one.ruleId === "a-6.reconnect").map((one) => one.startedAt), [stamp(on)]);
});

test("8-3 확인하지 못하는 옛 문제가 새로 생긴 장애를 숨기지 않는다", () => {
  // 배포 뒤 30%가 실패하다 끝났는데, 20분에 배포 목록을 못 읽게 되어 옛 문제는 끝났는지 확인하지 못한다. 200분부터 모두 실패한다.
  const load: Traffic = (minute) => (minute < 100 ? traffic(720, { ratio: 0.3, from: 0, until: 30 }) : traffic(720, { ratio: 1, from: 200 }))(minute);
  const world = steadyWorld({ to: 400, functions: load, more: [deploy(0)] });
  for (const acknowledgeAt of [undefined, 40]) {
    const before = play(world, 0, 19);
    const { moments } = play(blocked(world, ["OP-1"], "token_expired", 20), 20, 260, { before: before.state, log: before.log, acknowledgeAt });
    const late = moments.filter((one) => one.minute >= 215);
    assert.ok(late.every((one) => one.open.some((rule) => rule.startsWith("a-10."))), "새 장애가 보이지 않는다");
    assert.ok(told(moments.filter((one) => one.minute >= 200 && one.minute <= 215)).some((one) => one.findingId.startsWith("a-10.") && one.kind === "opened"), "새 장애를 알리지 않는다");
    // 30분까지는 정말 실패하는 중이라 다른 이름으로 보일 수 있다. 그래도 두 번 알리지는 않는다.
    assert.deepEqual(told(moments.filter((one) => one.minute < 200)).filter((one) => one.findingId.startsWith("a-10.")), []);
    assert.ok(moments.filter((one) => one.minute >= 60 && one.minute < 200).every((one) => !one.open.some((rule) => rule.startsWith("a-10."))), "끝난 실패가 다른 이름으로 다시 나온다");
  }
});

test("8-3 확인하지 못하게 된 짧은 실패의 알림을 한참 뒤의 새 장애가 이어받지 않는다", () => {
  // 배포 뒤 6분만 실패하고 8분에 배포 목록을 못 읽게 된다. 200분부터 모두 실패한다. 이어받으면 이미 알린 일이 되어 조용하다.
  const load: Traffic = (minute) => (minute < 100 ? traffic(720, { ratio: 0.3, from: 0, until: 6 }) : traffic(720, { ratio: 1, from: 200 }))(minute);
  const world = steadyWorld({ to: 400, functions: load, more: [deploy(0)] });
  const before = play(world, 0, 7);
  const { moments } = play(blocked(world, ["OP-1"], "token_expired", 8), 8, 260, { before: before.state, log: before.log });
  const at = firstAt(moments, (one) => one.notices.some((notice) => notice.findingId.startsWith("a-10.") && notice.kind === "opened"));
  assert.ok(at >= 200 && at <= 210, `${at}분`);
});

test("9-3 느리다는 문제에 답해도 그곳에 새로 생긴 실패를 두고 새로운 문제가 없다고 하지 않는다", () => {
  const slow = count("http.latency_ms", DATA_API, -240, Array.from({ length: 640 }, () => 5000));
  const world = steadyWorld({ api: traffic(1080, { ratio: 0.3, from: 60 }), more: [slow] });
  const { moments } = play(world, 0, 120, { acknowledgeAt: 20, rulesOff: ["a-10.failing-now", "a-10.errors-up"] });
  assert.equal(moments[50]!.headlineKey, "headline.acknowledged");
  assert.equal(moments[100]!.headlineKey, "headline.some_failing");
});

test("9-3 헬스 주소의 장애에 답해도 첫 화면에 새로 생긴 실패를 두고 새로운 문제가 없다고 하지 않는다", () => {
  const health = [fact("probe.has_health_url", NODE.site, true, timeOf(-240)), count("probe.health_ok", NODE.site, -239, Array.from({ length: 639 }, (_, i) => (i - 239 >= 0 ? 0 : 1)))];
  const { moments } = play(steadyWorld({ more: health, isUp: (minute) => minute < 60 || minute % 3 !== 0 }), 0, 120, { acknowledgeAt: 20 });
  assert.equal(moments[50]!.headlineKey, NO_NEWS);
  assert.ok(moments.filter((one) => one.minute >= 75).every((one) => one.headlineKey === "rule.in-1.site-flapping.title"));
});

// ── 답(확인했어요) ────────────────────────────────────────────────

test("9-3 다른 문제에 가려진 동안 답한 실패도 크게 번지면 드러나자마자 알린다", () => {
  // 20% 실패가 이어지는데 60분에 프로젝트가 멈춰 가려진다. 70분에 답하고, 80분부터 모두 실패하고, 140분에 프로젝트가 돌아온다.
  const load: Traffic = (minute) => (minute < 80 ? traffic(720, { ratio: 0.2, from: 0 }) : traffic(720, { ratio: 1, from: 80 }))(minute);
  const status = [fact("supabase.project_status", SUPABASE, "INACTIVE", timeOf(60)), fact("supabase.project_status", SUPABASE, "ACTIVE_HEALTHY", timeOf(140))];
  const { moments } = play(steadyWorld({ to: 300, api: load, more: status }), 0, 200, { acknowledgeAt: 70 });
  const isMine = (one: { findingId: string }) => one.findingId.startsWith("a-10.") && one.findingId.endsWith(DATA_API);
  assert.ok(!moments[100]!.open.some((rule) => rule.startsWith("a-10.")), "가려지지 않았다");
  const at = firstAt(moments.filter((one) => one.minute >= 80), (one) => one.notices.some((notice) => isMine(notice) && notice.kind === "worse"));
  assert.ok(at >= 140 && at <= 145, `${at}분`);
});

test("9-3 사이트 장애에 한 답이 헬스 주소의 새 장애를 막지 않는다", () => {
  const health = [fact("probe.has_health_url", NODE.site, true, timeOf(-240)), count("probe.health_ok", NODE.site, -239, Array.from({ length: 639 }, (_, i) => (i - 239 >= 60 ? 0 : 1)))];
  const { moments } = play(steadyWorld({ isUp: (minute) => minute < 0 || minute >= 20, more: health }), 0, 120, { acknowledgeAt: 10 });
  const at = firstAt(moments, (one) => one.notices.some((notice) => notice.findingId.startsWith("in-1.health-failing")));
  assert.ok(at >= 60 && at <= 65, `${at}분`);
});

test("9-3 절반 넘게 실패하던 것에 답한 뒤 전부 실패하면 다시 알린다", () => {
  for (const [perHour, within] of [[120, 45], [720, 45], [60, 100]] as const) {
    const world = worldOf({ from: -240, to: 500, functions: phases(perHour, [[-240, 0], [0, 0.6], [240, 1]]) });
    const { moments } = play(world, 0, 400, { acknowledgeAt: 200 });
    assert.equal(told(moments.filter((one) => one.minute > 200 && one.minute < 240)).length, 0);
    const at = firstAt(moments, (one) => one.minute >= 240 && one.notices.length > 0) - 240;
    assert.ok(at <= within, `시간당 ${perHour}건: ${at}분 뒤`);
  }
});

// ── 거짓 알림과 원인 ──────────────────────────────────────────────

test("8-1 배포 뒤 짧게 몰린 에러 한 번으로 배포 탓을 하지 않고, 배포 탓은 의심이라고 한다", () => {
  const burst: Traffic = (minute) => ({ requests: 10, errors: minute === 5 || minute === 6 ? 3 : 0 });
  const { moments } = play(worldOf({ from: -240, to: 40, functions: burst, more: [deploy(0)] }), 0, 39);
  assert.ok(moments.every((one) => !one.open.includes("pc-7.deploy-regression")));
  const real = play(steadyWorld({ functions: traffic(720, { ratio: 0.3, from: 0 }), more: [deploy(0)] }), 0, 20).moments.at(-1)!;
  assert.equal(real.findings.find((one) => one.ruleId === "pc-7.deploy-regression")?.confidence, "suspected");
});

test("8-1 무작위로 오는 요청에서 10분 먼저 시작한 실패를 배포 탓으로 하는 일은 드물다", () => {
  const blamed = [0.2, 0.5].flatMap((ratio) => Array.from({ length: 20 }, (_, seed) => {
    const world = worldOf({ from: -240, to: 32, functions: randomTraffic(seed + ratio * 100, 720, -240, 32, (minute) => (minute >= -10 ? ratio : 0)), more: [deploy(0)] });
    return play(world, -10, 31).moments.some((one) => one.open.includes("pc-7.deploy-regression"));
  })).filter(Boolean).length;
  assert.ok(blamed <= 2, `40번 가운데 ${blamed}번`);
});

test("3-2 읽기 전용 거래에서 난 25006 한 건으로 저장이 안 된다고 하지 않는다", () => {
  const one = Array.from({ length: 640 }, (_, i) => (i === 250 ? 1 : 0));
  const rows = (sqlstate: string) => [count("db.errors", NODE.database, -240, one), count("db.errors", NODE.database, -240, one, { sqlstate })];
  assert.equal(told(play(steadyWorld({ more: rows("25006") }), 0, 60).moments).length, 0);
  assert.ok(told(play(steadyWorld({ more: rows("53100") }), 0, 60).moments).length > 0);
  const collector = design.collectors.find((item) => item.id === "supabase.readonly")!;
  assert.deepEqual(collector.schedule.soonerWhen, { metric: "db.errors", dims: { sqlstate: "25006" } });
});

test("1-3 사이트가 열에 셋꼴로 안 열리는 동안 괜찮다고 하지 않고, 짧게 죽었다 살아나면 15분 안에 돌아온다", () => {
  const third = play(steadyWorld({ isUp: (minute) => minute < 0 || minute % 10 >= 3 }), 0, 120).moments;
  assert.deepEqual(third.filter((one) => one.minute >= 13 && one.tone === "calm").map((one) => one.minute), []);
  const short = play(steadyWorld({ isUp: (minute) => minute < 0 || minute >= 4 }), 5, 60, { rulesOff: ["in-1.site-down", "in-1.site-flapping"] }).moments;
  assert.ok(firstAt(short, (one) => one.tone === "calm") <= 15);
});

// ── 1.5단계의 마지막 고침 ─────────────────────────────────────────

test("9-3 도메인 주소 경고에 답해도 사이트가 되다 안 되다 하면 새로운 문제가 없다고 하지 않는다", () => {
  const isUp = (minute: number) => minute < 200 || minute % 2 === 0;
  const playWith = (status: string) => play(steadyWorld({ more: [fact("dns.status", SITE, status, timeOf(0))], isUp }), 0, 330, { acknowledgeAt: 60 }).moments;
  const wrong = playWith("wrong_target");
  assert.equal(wrong[150]!.headlineKey, NO_NEWS);
  assert.deepEqual(wrong.filter((one) => one.minute >= 210 && one.headlineKey !== "headline.site_failing").map((one) => one.minute), []);
  // 도메인이 아예 풀리지 않는다는 위험에 답했으면 사이트가 안 열리는 것도 아는 일이다.
  assert.ok(playWith("failed").filter((one) => one.minute >= 210).every((one) => one.headlineKey === NO_NEWS));
});

test("3-2 규칙이 없는 DB 에러를 늦게 받아도 괜찮다고 하지 않는다", () => {
  for (const perMinute of [6, 8, 12]) {
    const moments = Array.from({ length: 81 }, (_, i) => 10 + i).map((minute) => {
      const readTo = Math.floor(minute / 5) * 5 - 3;
      const rows = Array.from({ length: 240 + readTo }, (_, i) => (i >= 240 ? perMinute : 0));
      const more = [count("db.errors", DATABASE, -240, rows), count("db.errors", DATABASE, -240, rows, { sqlstate: "42703" })];
      return { readTo, moment: play(steadyWorld({ more }), minute, minute).moments[0]! };
    });
    // 읽은 자료에 10분에 50건이 들어온 뒤부터 본다.
    const plain = moments.filter(({ readTo }) => Math.min(readTo, 10) * perMinute >= 50);
    assert.ok(plain.length > 60);
    assert.deepEqual(plain.filter(({ moment }) => moment.tone === "calm").map(({ moment }) => moment.minute), [], `1분에 ${perMinute}건`);
  }
});

test("8-2 한 번 앞에 선 문제는 등급이 같아져도 배포 탓으로 이름을 되돌리지 않는다", () => {
  // 배포 뒤 30%가 20분 실패해 배포 문제도 위험까지 오른다. 그 뒤로는 4.5%가 이어진다.
  const world = steadyWorld({ functions: phases(720, [[-240, 0], [0, 0.3], [20, 0.045]]), more: [deploy(0)] });
  const { moments } = play(world, 0, 200);
  const names = moments.flatMap((one) => one.open.filter((id) => id.startsWith("pc-7.") || id.startsWith("a-10.")).slice(0, 1));
  assert.deepEqual(names.filter((name, i) => name !== names[i - 1]), ["pc-7.deploy-regression", "a-10.errors-up"]);
});

test("A-11 접속이 두 번 실패한 사이에 인터넷이 돌아왔으면 사이트 탓을 하지 않고, 진짜 장애는 그대로 알린다", () => {
  const health = (isUp: (minute: number) => boolean) => [fact("probe.has_health_url", SITE, true, timeOf(-240)), count("probe.health_ok", SITE, -239, Array.from({ length: 639 }, (_, i) => (isUp(i - 240) ? 1 : 0)))];
  const cut = (minute: number) => minute < 10 || minute >= 12;
  const control = count("probe.control_ok", CLIENT, -239, Array.from({ length: 639 }, (_, i) => (i - 240 === 10 ? 0 : 1)));
  const mine = play(steadyWorld({ isUp: cut, more: [...health(cut), control] }), 0, 40).moments;
  assert.deepEqual(told(mine).map((one) => one.findingId), []);
  assert.ok(mine.every((one) => one.headlineKey !== "headline.site_failing"));
  const isUp = (minute: number) => minute < 10;
  const real = play(steadyWorld({ isUp }), 0, 40).moments;
  assert.equal(firstAt(real, (one) => one.notices.length > 0), 12);
  const onlyHealth = play(steadyWorld({ more: health(isUp) }), 0, 40).moments;
  assert.equal(firstAt(onlyHealth, (one) => one.notices.length > 0), 12);
});

test("1-3 되다 안 되다 하는 사이트를 정상이라고 하지 않는다", () => {
  const { moments } = play(steadyWorld({ isUp: (minute) => minute < 0 || minute % 2 === 0 }), 0, 60, { rulesOff: ["in-1.site-flapping"] });
  const site = (moment: Moment) => moment.states.find((one) => one.target === SITE)!;
  assert.deepEqual(moments.filter((one) => one.minute >= 15 && (site(one).summary.key !== "summary.site_failing" || site(one).health !== "info")).map((one) => one.minute), []);
});

test("1-4 대표 항목 하나만 못 읽어도 곧바로 괜찮다고 하지 않는다", () => {
  for (const reason of ["provider_error", "token_expired", "rate_limited"] as const) {
    const { moments } = play(blocked(steadyWorld(), ["SB-4"], reason, 10), 10, 60);
    assert.deepEqual(moments.filter((one) => one.tone === "calm" || one.headlineKey === NO_NEWS).map((one) => one.minute), [], reason);
  }
});

test("9-3 중복 저장에 답한 뒤 함수가 실패하면 새로운 문제가 없다고 하지 않는다", () => {
  const each = (value: number) => Array.from({ length: 640 }, (_, i) => (i >= 240 ? value : 0));
  const more = [
    count("db.errors", DATABASE, -240, each(2)), count("db.errors", DATABASE, -240, each(2), { sqlstate: "23505" }),
    count("repeat.same_posts", DATA_API, -240, each(1)), count("repeat.after_timeout", FUNCTIONS, -240, each(0)),
  ];
  const { moments } = play(steadyWorld({ functions: traffic(720, { ratio: 0.025, from: 60 }), more }), 0, 180, { acknowledgeAt: 20 });
  assert.ok(moments[50]!.open.includes("pc-5.duplicate-requests"));
  assert.equal(moments[50]!.headlineKey, NO_NEWS);
  assert.deepEqual(moments.filter((one) => one.minute >= 75 && one.headlineKey === NO_NEWS).map((one) => one.minute), []);
});

test("9-3 45%가 실패하던 것에 답한 뒤 85%로 번지면 다시 알린다", () => {
  const { moments } = play(steadyWorld({ to: 500, functions: phases(720, [[-240, 0], [0, 0.45], [240, 0.85]]) }), 0, 400, { acknowledgeAt: 200 });
  const at = firstAt(moments, (one) => one.minute > 200 && one.notices.length > 0) - 240;
  assert.ok(at >= 0 && at <= 45, `${at}분 뒤`);
});

test("9-1 정상화를 기다리다 잠깐 못 읽어도 다시 읽으면 정상화를 알린다", () => {
  // 두 번째 열린 문제는 닫히고 30분을 더 기다린다(9-2).
  const load = phases(720, [[-240, 0], [0, 1], [20, 0], [100, 1], [120, 0]]);
  const world = steadyWorld({ to: 700, functions: load });
  const isBack = (one: Moment) => one.notices.some((notice) => notice.kind === "recovered");
  const closedAt = firstAt(play(world, 0, 400).moments, (one) => one.findings.some((finding) => finding.status === "resolved" && finding.reopened > 0));
  const before = play(world, 0, closedAt + 4);
  assert.ok(!before.moments.some((one) => one.minute > 120 && isBack(one)), "기다리지 않았다");
  const unread = play(blocked(world, ["AP-4"], "provider_error", closedAt + 5), closedAt + 5, closedAt + 19, { before: before.state, log: before.log });
  assert.ok(!unread.moments.some(isBack), "못 읽는 동안 정상화됐다고 했다");
  const after = play(world, closedAt + 20, 400, { before: unread.state, log: unread.log });
  assert.equal(after.moments.filter(isBack).length, 1);
});

test("8-2 배포 문제보다 앞섰던 에러가 나중에 멈춘 프로젝트나 만료된 인증서까지 가리지 않는다", () => {
  const load = (minute: number) => phases(1080, [[-240, 0], [0, 0.3], [20, 0.045], [60, 1]])(minute);
  const stopped = play(steadyWorld({ api: load, more: [deploy(0), fact("supabase.project_status", SUPABASE, "INACTIVE", timeOf(60))] }), 0, 100).moments;
  assert.ok(stopped.filter((one) => one.minute >= 62).every((one) => one.open.includes("sb-1.project-stopped")));
  assert.ok(told(stopped, "opened").concat(told(stopped, "worse")).some((one) => one.findingId.startsWith("sb-1.project-stopped")), "멈춘 것을 알리지 않았다");
  const more = [fact("dns.status", SITE, "wrong_target", timeOf(-10)), fact("tls.problem", SITE, "expired", timeOf(30))];
  const expired = play(steadyWorld({ more, isUp: (minute) => minute < 30 }), 0, 60).moments;
  assert.ok(expired.filter((one) => one.minute >= 32).every((one) => one.open.includes("in-2.cert-problem") && !one.open.includes("in-1.site-down")));
  assert.equal(told(expired.filter((one) => one.minute >= 30)).length, 1);
});

// ── 확인하지 못한 곳 ──────────────────────────────────────────

const stateOf = (moment: Moment, target: string) => {
  const { health, verdict, reason, summary } = moment.states.find((one) => one.target === target)!;
  return [summary.key, health, verdict, reason];
};

test("1-5 인터넷이 끊기면 사이트를 정상이라고 하지 않고, 돌아오면 다시 정상이라고 한다", () => {
  const more = [count("probe.control_ok", CLIENT, 11, Array.from({ length: 20 }, () => 0))];
  const { moments } = play(steadyWorld({ more }), 0, 60);
  const at = (minute: number) => moments[minute]!;
  assert.deepEqual(stateOf(at(5), SITE).slice(1), ["ok", "clear", null]);
  assert.deepEqual(stateOf(at(20), SITE), ["summary.unavailable", "unknown", "unavailable", "network_down"]);
  assert.deepEqual([at(20).headlineKey, at(20).tone], ["headline.offline", "unknown"]);
  assert.deepEqual([stateOf(at(60), SITE).slice(1), at(60).headlineKey], [["ok", "clear", null], "headline.calm"]);
});

test("1-5 DB의 값을 읽지 못하면 DB를 정상이라고 하지 않는다", () => {
  const connections: IngestItem = { type: "metric", metric: "db.connection_ratio", target: DATABASE, start: stamp(-240), stepSec: 60, quality: "measured", values: Array.from({ length: 260 }, () => 0.2) };
  const { moments } = play(steadyWorld({ more: [connections] }), 0, 60);
  assert.deepEqual(stateOf(moments[10]!, DATABASE), ["summary.database", "ok", "clear", null]);
  // 19분까지 읽고 끊겼다. 10분이 지나면 옛 값으로 본다.
  assert.deepEqual(stateOf(moments[40]!, DATABASE), ["summary.unavailable", "unknown", "unavailable", "no_new_data"]);
  assert.deepEqual([moments[10]!.headlineKey, moments[40]!.headlineKey], ["headline.calm", "headline.unknown"], "읽지 못한 곳이 있으면 다 괜찮다고 하지 않는다");
});

test("1-5 확인하지 못했다면서 괜찮다고 하는 상태를 잡아낸다", () => {
  const [state] = play(steadyWorld(), 0, 0).moments[0]!.states;
  const unread = { ...state!, summary: { key: "summary.unavailable" } };
  assert.deepEqual(falselyFine([{ ...unread, health: "unknown", verdict: "unavailable" }, { ...unread, health: "unknown", verdict: "not_applicable" }]), []);
  assert.equal(falselyFine([{ ...unread, health: "unknown", verdict: "clear" }, { ...unread, health: "ok", verdict: "unavailable" }, { ...unread, health: "info", verdict: "unavailable" }]).length, 3);
});

// ── Time nobody was watching, and what was true at the time ─────────────

/** What every place, stream and card shows at one minute, after the engine has run from `from`. */
function screenAt(world: World, from: number, minute: number) {
  const { moments, state } = play(world, from, minute);
  const input = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules, registry: design.registry, world: collectedAt(world, minute), now: timeOf(minute) };
  const last = moments.at(-1)!;
  const flows = world.topology.edges.map((edge) => flowOf(input, edge, last.states));
  return { ...last, input, state, flows, card: (target: string) => cardOf(input, state, target) };
}
const cut = (load: Traffic, from: number, until: number): Traffic => (minute) => (minute >= from && minute < until ? null : load(minute));
const SUPABASE_ITEMS = ["SB-1", "SB-3", "SB-4", "SB-5", "SB-6", "SB-7", "DB-1", "DB-2", "DB-3", "DB-4", "DB-5", "DB-6", "DB-7"];

test("a stream and a card show no value read before the cut", () => {
  // The cut is 2 minutes old, so the last values are still fresh enough to be picked up.
  const world = blocked(steadyWorld({ api: cut(traffic(1080), 58, 400) }), SUPABASE_ITEMS, "timeout", 58);
  const { states, flows, card } = screenAt(world, 0, 60);
  const flow = flows.find((one) => one.edge === `${FUNCTIONS}>${DATA_API}`)!;
  assert.deepEqual([flow.perMinute, flow.errorRatio, flow.latencyMs, flow.basis], [null, null, null, "unknown"]);
  assert.deepEqual(oldFlows(flows, states), []);
  const { trends } = card(DATA_API);
  assert.ok(trends.length > 0 && trends.every((one) => one.current === null));
  assert.deepEqual(oldCardValues(card(DATA_API), design.registry), []);
  // The site was read all the time, so its own stream keeps its value.
  assert.ok(flows.find((one) => one.edge === `${SITE}>${FUNCTIONS}`)!.perMinute! > 0);
});

test("a card shows no value of now after a permission is lost", () => {
  const { input, state } = screenAt(steadyWorld(), 0, 5);
  const lost = input.world.coverage.map((row) => (row.itemId === "SB-4" ? { ...row, capability: "needs_setup" as const, reading: "unavailable" as const, reason: "missing_permission" as const } : row));
  const card = cardOf({ ...input, world: { ...input.world, coverage: lost } }, state, DATA_API);
  assert.equal(card.trends.find((one) => one.metric === "http.requests")!.current, null);
  assert.deepEqual(oldCardValues(card, design.registry), []);
  const old = { ...card, trends: card.trends.map((one) => ({ ...one, current: { type: "count" as const, value: 1 } })) };
  assert.ok(oldCardValues(old, design.registry).length > 0, "the check itself notices an old value");
});

test("no requests is not a failure rate of zero", () => {
  const { flows } = screenAt(steadyWorld({ functions: quiet, api: quiet }), 0, 30);
  const flow = flows.find((one) => one.edge === `${SITE}>${FUNCTIONS}`)!;
  assert.deepEqual([flow.perMinute, flow.errorRatio, flow.latencyMs], [0, null, null]);
});

/** Requests every minute, and a failure at each of the given minutes. */
const failingAt = (perHour: number, minutes: number[]): Traffic => (minute) => ({ ...traffic(perHour)(minute)!, errors: minutes.includes(minute) ? 1 : 0 });
const streamTo = ({ flows }: { flows: EdgeFlow[] }) => flows.find((one) => one.edge === `${SITE}>${FUNCTIONS}`)!;

test("a stream is painted for three failures or a firing place, not for one or two", () => {
  const paint = (minutes: number[]) => streamTo(screenAt(steadyWorld({ functions: failingAt(60, minutes) }), 0, 30));
  for (const minutes of [[28], [27, 28]]) {
    const flow = paint(minutes);
    assert.ok(flow.errorRatio! >= 0.2, "the failures stay in the ratio");
    assert.equal(flow.failing, false);
  }
  assert.equal(paint([26, 27, 28]).failing, true);
  const { input, states } = screenAt(steadyWorld({ functions: failingAt(60, [28]) }), 0, 30);
  const edge = input.world.topology.edges.find((one) => one.id === `${SITE}>${FUNCTIONS}`)!;
  const firing = (target: string) => states.map((one) => (one.target === target ? { ...one, verdict: "firing" as const } : one));
  assert.equal(flowOf(input, edge, firing(FUNCTIONS)).failing, true);
  assert.equal(flowOf(input, edge, firing(DATA_API)).failing, false, "another place's problem does not paint this stream");
});

test("one or two failures are given as a number, not called no problem", () => {
  const lineWith = (minutes: number[]) => lineOf(play(steadyWorld({ functions: failingAt(720, minutes) }), 0, 30).moments.at(-1)!, FUNCTIONS);
  assert.deepEqual(lineWith([10]), { key: "summary.requests_failed", params: { count: { type: "count", value: 720 }, failed: { type: "count", value: 1 } } });
  assert.equal(lineWith([]).key, "summary.requests");
});

test("the headline says how many of the few requests failed", () => {
  for (const minutes of [[25], [5, 25]]) {
    const { input, findings, states } = screenAt(worldOf({ from: -240, to: 60, functions: (minute) => ({ requests: minute % 30 === 25 || minute === 5 ? 1 : 0, errors: minutes.includes(minute) ? 1 : 0 }), api: traffic(2) }), 0, 30);
    const { detail } = headlineOf(input, findings, states);
    assert.deepEqual([detail?.key, detail?.params?.failed], ["headline.failing_few_where", { type: "count", value: minutes.length }]);
  }
});

test("ten requests are needed to call a place fine, and three failures to call it failing", () => {
  const verdictOf = (requests: number, errors: number) => {
    const load: Traffic = (minute) => ({ requests: minute > 30 - requests && minute <= 30 ? 1 : 0, errors: minute > 30 - errors && minute <= 30 ? 1 : 0 });
    return play(worldOf({ from: -240, to: 60, functions: load }), 0, 31).moments.at(-1)!.states.find((one) => one.target === FUNCTIONS)!.verdict;
  };
  assert.equal(verdictOf(9, 0), "insufficient");
  assert.equal(verdictOf(10, 0), "clear");
  assert.equal(verdictOf(4, 4), "firing", "fewer than ten requests still raise an alarm");
});

test("three failures in an hour are enough, too, when only one is in the last ten minutes", () => {
  const minutes = [-20, -8, 5, 18, 29];
  const load = (failed: number[]): Traffic => (minute) => ({ requests: minutes.includes(minute) ? 1 : 0, errors: failed.includes(minute) ? 1 : 0 });
  const verdictOf = (failed: number[]) => stateOf(play(worldOf({ from: -240, to: 60, functions: load(failed) }), 0, 30).moments.at(-1)!, FUNCTIONS)[2];
  assert.equal(verdictOf([-8, 5, 29]), "firing");
  assert.equal(verdictOf([5, 29]), "insufficient", "two are not enough to judge");
});

test("a place is called fine with too few requests only in the minute its problem closes", () => {
  const failures = [-40, -20, 0];
  const answers = [20, 40, 60, 80, 100];
  const load: Traffic = (minute) => ({ requests: [...failures, ...answers].includes(minute) ? 1 : 0, errors: failures.includes(minute) ? 1 : 0 });
  const { moments } = play(worldOf({ from: -240, to: 200, functions: load }), 0, 150);
  const fine = moments.filter((one) => one.states.some(({ target, verdict }) => target === FUNCTIONS && verdict === "clear"));
  assert.equal(fine.length, 1);
  assert.ok(moments[fine[0]!.minute - 1]!.open.includes("a-10.failing-now"));
  assert.ok(!fine[0]!.open.includes("a-10.failing-now"));
  // The check that guards every scene can fail.
  const { input, state, states } = screenAt(worldOf({ from: -240, to: 60, functions: traffic(2) }), 0, 30);
  assert.deepEqual(fineWithFew(input, states, state), []);
  assert.deepEqual(fineWithFew(input, states.map((one) => ({ ...one, verdict: "clear" as const })), state).filter((one) => one.target === FUNCTIONS), [{ target: FUNCTIONS, isClosing: false }]);
});

test("a headline counts refused requests of a quiet place when no failure of the server is there", () => {
  const refused: Traffic = (minute) => ({ requests: minute === 5 || minute === 25 ? 1 : 0, errors: 0, clientErrors: minute === 5 || minute === 25 ? 1 : 0 });
  const { input, states } = screenAt(worldOf({ from: -240, to: 60, functions: refused }), 0, 30);
  const few = states.map((one) => (one.target === FUNCTIONS ? { ...one, verdict: "insufficient" as const, reason: "low_traffic" as const } : { ...one, verdict: one.verdict === "unavailable" ? "clear" as const : one.verdict }));
  const { detail } = headlineOf(input, [], few);
  assert.deepEqual([detail?.key, detail?.params?.["node"], detail?.params?.["refused"]], ["headline.refused_few_where", { type: "node", value: FUNCTIONS }, { type: "count", value: 2 }]);
});

test("failures of a quiet place are counted as far back as they are looked for", () => {
  const requests = [-200, -170, -140, -110, -80, -20, 10];
  const load: Traffic = (minute) => ({ requests: requests.includes(minute) ? 1 : 0, errors: minute === -140 || minute === -110 ? 1 : 0 });
  const { input, states } = screenAt(worldOf({ from: -240, to: 60, functions: load }), 0, 30);
  const { detail } = headlineOf(input, [], states);
  assert.deepEqual([detail?.key, detail?.params?.["failed"]], ["headline.failing_few_where", { type: "count", value: 2 }], "none of them is in the last hour");
});

test("a group looks like the worst problem inside it", () => {
  const { states } = screenAt(steadyWorld({ functions: phases(720, [[-240, 0], [0, 0.5]]) }), 0, 60);
  const of = (target: string) => { const { verdict, health, summary } = states.find((one) => one.target === target)!; return { verdict, health, summary }; };
  assert.equal(of(VERCEL).verdict, "firing");
  assert.notEqual(of(VERCEL).health, "ok");
  assert.deepEqual(of(VERCEL), of(FUNCTIONS));
});

test("something to take care of does not hide a problem inside the group", () => {
  const { input, state, findings } = screenAt(steadyWorld({ api: phases(1080, [[-240, 0], [0, 0.5]]) }), 0, 60);
  const inside = findings.find((one) => one.targets.includes(DATA_API))!;
  const onGroup = (patch: Partial<Finding>) => {
    const states = statesOf(input, [...findings, { ...inside, id: `own|${SUPABASE}`, targets: [SUPABASE], title: { key: "own" }, ...patch }], state);
    return [SUPABASE, DATA_API].map((target) => { const { verdict, health, summary } = states.find((one) => one.target === target)!; return { verdict, health, summary }; });
  };
  const [group, part] = onGroup({ nature: "preventive", severity: "warning" });
  assert.equal(part!.verdict, "firing");
  assert.deepEqual(group, part);
  const [own] = onGroup({ severity: "critical" });
  assert.deepEqual([own!.health, own!.summary.key], ["critical", "own"], "an incident of its own that is as bad stays in front");
});

test("a group never says it is only watching while something is open in it", () => {
  const { input, state, findings } = screenAt(steadyWorld({ more: [count("http.requests", NODE.auth, -240, Array(640).fill(3))] }), 0, 30);
  const base = { id: "r|x", ruleId: "r", status: "open", severity: "warning", nature: "preventive", confidence: "confirmed", foldedAt: null, acknowledgedAt: null, unconfirmedSince: null } as unknown as Finding;
  const made = (target: string, title: string, patch: Partial<Finding> = {}): Finding => ({ ...base, id: `r-${title}|${target}`, targets: [target], title: { key: title }, ...patch });
  const groupOf = (more: Finding[], target = SUPABASE, on = state) => { const { health, summary } = statesOf(input, [...findings, ...more], on).find((one) => one.target === target)!; return [health, summary.key]; };
  assert.deepEqual(groupOf([]), ["ok", "summary.group"]);
  assert.deepEqual(groupOf([made(DATABASE, "inside")]), ["info", "inside"], "something to take care of in time");
  assert.deepEqual(groupOf([made(DATABASE, "inside"), made(SUPABASE, "own")]), ["info", "own"], "its own comes first");
  assert.deepEqual(groupOf([made(SUPABASE, "own"), made(DATABASE, "leak", { severity: "critical" })]), ["critical", "leak"], "unless the one inside is more serious");
  assert.deepEqual(groupOf([made(DATABASE, "inside", { foldedAt: stamp(1) })]), ["ok", "summary.group"], "the user put it away");
  assert.deepEqual(groupOf([made(DATABASE, "inside", { unconfirmedSince: stamp(1) })]), ["unknown", "summary.unconfirmed"]);
  // One problem touches both groups. Each group and place says the one that concerns itself.
  const both = made(DATABASE, "both", { nature: "incident", targets: [FUNCTIONS, DATABASE] });
  const timeouts = made(FUNCTIONS, "timeouts", { nature: "incident" });
  assert.deepEqual([VERCEL, SUPABASE, FUNCTIONS].map((target) => groupOf([both, timeouts], target)[1]), ["timeouts", "both", "timeouts"]);
  const unread = blocked(steadyWorld(), input.world.coverage.map((row) => row.itemId), "timeout");
  const cutOff = { ...input, world: unread, now: timeOf(30) };
  const health = (more: Finding[]) => statesOf(cutOff, more, {}).find((one) => one.target === SUPABASE)!;
  assert.deepEqual([health([made(DATABASE, "inside")]).health, health([made(DATABASE, "inside")]).summary.key], ["unknown", "summary.unavailable"], "it does not hide that the group can't be read");
  assert.deepEqual([health([made(DATABASE, "leak", { severity: "critical" })]).summary.key], ["leak"]);
  // The check that guards every scene can fail.
  const calm = statesOf(input, findings, state);
  assert.equal(quietGroups(calm, [made(DATABASE, "inside")], input.world.topology).length, 1);
  assert.equal(quietGroups(calm, [made(DATABASE, "inside", { foldedAt: stamp(1) })], input.world.topology).length, 0);
});

/** All requests of these scenes come from browsers. */
const SLOW_ROAD = `${NODE.client}>${DATA_API}`;
/** Data API answers in 130 ms, and in the given time from minute 0. */
const slowing = (msAt: (minute: number) => number): World => {
  const values = (at: (minute: number) => number) => Array.from({ length: 640 }, (_, i) => (i < 240 ? 130 : at(i - 240)));
  const days = 9;
  const usual: IngestItem =
    ({ type: "metric", metric: "http.latency_ms", target: DATA_API, start: stamp(-240 - days * 24 * HOUR), stepSec: USUAL_STEP_SEC, values: Array(days * 48).fill(130), quality: "measured" });
  return steadyWorld({ more: [usual, count("http.latency_ms", DATA_API, -240, values(msAt))] });
};


test("a road is slow only while an open problem says so and its own answers still are", () => {
  const slowAt = (world: World, minute: number) => {
    const { flows, findings } = screenAt(world, 0, minute);
    assert.deepEqual(unsaidSlow(flows, findings), []);
    return [flows.find((one) => one.edge === SLOW_ROAD)!.slow, findings.some((one) => one.ruleId === "sb-4.slow" && one.status === "open")];
  };
  assert.deepEqual(slowAt(slowing(() => 700), 60), [false, false], "five times the usual, but below the limit of the rule");
  assert.deepEqual(slowAt(slowing(() => 1500), 5), [false, false], "one slow moment is no problem yet");
  assert.deepEqual(slowAt(slowing(() => 1500), 60), [true, true]);
  assert.deepEqual(slowAt(slowing((minute) => (minute < 40 ? 1500 : 130)), 44), [false, true], "fast again for the five minutes the road shows, though the problem is still being watched");
  assert.deepEqual(slowAt(slowing((minute) => (minute < 40 ? 1500 : 900)), 60), [true, true], "the limits that keep it open, not those that open it");
  const { input, states, flows } = screenAt(slowing(() => 1500), 0, 60);
  const edge = input.world.topology.edges.find((one) => one.id === SLOW_ROAD)!;
  assert.equal(flowOf(input, edge, states.map((one) => ({ ...one, findingIds: [] }))).slow, false);
  assert.equal(unsaidSlow(flows, []).length, 1, "the check can fail");
});

/** The road's end as the app sees it at minute 60, with the given problems on the given places. */
const slowBeside = (world: World, problems: Record<string, string[]>): boolean => {
  const { input, states } = screenAt(world, 0, 60);
  const edge = input.world.topology.edges.find((one) => one.id === SLOW_ROAD)!;
  return flowOf(input, edge, states.map((one) => ({ ...one, findingIds: problems[one.target] ?? [] }))).slow;
};

test("another place's slow problem never makes a road slow", () => {
  const world = slowing(() => 1500);
  assert.equal(slowBeside(world, { [DATA_API]: [`sb-4.slow|${DATA_API}`] }), true);
  assert.equal(slowBeside(world, { [FUNCTIONS]: [`sb-4.slow|${DATA_API}`] }), false, "it stands on another place");
  assert.equal(slowBeside(world, { [DATA_API]: [`sb-4.slow|${NODE.edgeFunctions}`] }), false, "it is about another place and only touches this one");
});

test("a road without a response time is never slow, also while its place has a slow problem", () => {
  // The place still answers other roads slowly. Nothing went over this one, or its time was not measured.
  const problems = { [DATA_API]: [`sb-4.slow|${DATA_API}`] };
  const world = slowing(() => 1500);
  const since = (from: number, metric: string, target: string, value: number | null): World => ({
    ...world, series: world.series.map((one) => (one.metric === metric && one.target === target && one.stepSec === 60 ? { ...one, values: one.values.map((old, i) => (seconds(one.start) + i * 60 >= timeOf(from) ? value : old)) } : one)),
  });
  const quietRoad = since(54, "http.requests", DATA_API, 0);
  const { flows, findings } = screenAt(quietRoad, 0, 60);
  assert.ok(findings.some((one) => one.ruleId === "sb-4.slow" && one.status === "open"));
  const road = flows.find((one) => one.edge === SLOW_ROAD)!;
  assert.deepEqual([road.perMinute, road.latencyMs, road.slow], [0, null, false]);
  assert.equal(slowBeside(quietRoad, problems), false);
  assert.equal(slowBeside(since(45, "http.latency_ms", DATA_API, null), problems), false, "a time that is only a little late still counts, a missing one does not");
});

test("while the usual is being learned, the fixed limits decide about a slow road", () => {
  const learning = (msAt: (minute: number) => number) => {
    const world = slowing(msAt);
    return { ...world, series: world.series.filter((one) => one.stepSec === 60 || one.metric !== "http.latency_ms") };
  };
  const at = (msAt: (minute: number) => number, minute = 60) => {
    const { flows, findings } = screenAt(learning(msAt), 0, minute);
    return [flows.find((one) => one.edge === SLOW_ROAD)!.slow, findings.some((one) => one.ruleId === "sb-4.slow" && one.status === "open")];
  };
  assert.deepEqual(at(() => 2900), [false, false], "far over the usual limits, but the usual is not known yet");
  assert.deepEqual(at(() => 3100), [true, true]);
  assert.deepEqual(at((minute) => (minute < 40 ? 6000 : 2900), 46), [false, true], "under the fixed limit for the five minutes the road shows");
});

test("a road without requests is never painted, also while its place has an open incident", () => {
  const { input, states } = screenAt(steadyWorld({ functions: (minute) => (minute < 20 ? traffic(720)(minute) : { requests: 0, errors: 0 }) }), 0, 30);
  const edge = input.world.topology.edges.find((one) => one.id === `${SITE}>${FUNCTIONS}`)!;
  const firing = states.map((one) => ({ ...one, verdict: "firing" as const }));
  const flow = flowOf(input, edge, firing);
  assert.deepEqual([flow.perMinute, flow.errorRatio, flow.failing], [0, null, false]);
});

test("evidence that has no usual yet does not change what a rule says", () => {
  // Sign-in has no response time at all. Its rush is judged by the requests alone.
  const auth = NODE.auth;
  const world = steadyWorld({ more: [count("http.requests", auth, -240, Array.from({ length: 640 }, (_, i) => (i < 240 ? 3 : 60)))] });
  const { input, state } = screenAt(world, 0, 60);
  const id = Object.keys(state).find((one) => one.startsWith("sb-4.traffic-up|") && one.includes(auth))!;
  assert.notEqual(state[id]!.reason, "learning");
  assert.ok(input.rules.some((rule) => rule.id === "sb-4.traffic-up" && "latency" in rule.values));
});

test("a place whose card counts refused requests is not called free of problems", () => {
  const some: Traffic = (minute) => ({ ...traffic(1080)(minute)!, clientErrors: minute % 10 === 0 ? 1 : 0 });
  const said = lineOf(play(steadyWorld({ api: some }), 0, 30).moments.at(-1)!, DATA_API);
  assert.deepEqual([said.key, said.params?.["refused"]], ["summary.refused", { type: "count", value: 6 }]);
});

test("sign-ins that failed are told, not called no problem", () => {
  const signIns = (failed: number) => [count("http.requests", NODE.auth, -240, Array(640).fill(3)), count("auth.login_failures", NODE.auth, -240, Array.from({ length: 640 }, (_, i) => (i >= 240 && i < 240 + failed ? 1 : 0)))];
  const said = (failed: number) => lineOf(play(steadyWorld({ more: signIns(failed) }), 0, 30).moments.at(-1)!, NODE.auth);
  assert.deepEqual([said(4).key, said(4).params?.["failed"]], ["summary.sign_ins_failed", { type: "count", value: 4 }]);
  assert.notEqual(said(0).key, "summary.sign_ins_failed");
});

test("a group is not fine while a place in it has too few requests to tell", () => {
  const { states } = screenAt(steadyWorld({ functions: traffic(2) }), 0, 30);
  const of = (target: string) => states.find((one) => one.target === target)!;
  assert.deepEqual([of(SITE).verdict, of(FUNCTIONS).verdict], ["clear", "insufficient"]);
  assert.deepEqual([of(VERCEL).verdict, of(VERCEL).health], ["insufficient", "unknown"]);
});

test("a group that cannot be judged stays unknown beside something to take care of", () => {
  // The requests stopped, so the group is not read as fine, but its own line is still the calm one.
  const { input, state, findings } = screenAt(steadyWorld({ api: (minute) => (minute < 0 ? traffic(1080)(minute) : { requests: 0, errors: 0 }) }), 0, 40);
  const todo = { id: `todo|${DATABASE}`, ruleId: "todo", status: "open", severity: "warning", nature: "preventive", confidence: "confirmed", foldedAt: null, acknowledgedAt: null, unconfirmedSince: null, targets: [DATABASE], title: { key: "todo" } } as unknown as Finding;
  const group = statesOf(input, [...findings, todo], state).find((one) => one.target === SUPABASE)!;
  assert.deepEqual([group.verdict, group.reason, group.health, group.summary.key], ["unavailable", "requests_stopped", "unknown", "todo"]);
});

test("refused requests and failed sign-ins of a partly read hour are told for the time that was read", () => {
  const refusing: Traffic = (minute) => ({ ...traffic(1080)(minute)!, clientErrors: minute % 10 === 0 ? 1 : 0 });
  const signIns = [count("http.requests", NODE.auth, -240, Array.from({ length: 640 }, (_, i) => (i >= 250 && i < 266 ? null : 3))), count("auth.login_failures", NODE.auth, -240, Array.from({ length: 640 }, (_, i) => (i === 235 || i === 268 ? 1 : 0)))];
  const base = worldOf({ from: -240, to: 400, functions: traffic(720), api: cut(refusing, 10, 26) });
  const world = addItems({ ...base, series: base.series.filter((one) => one.target !== NODE.auth || one.metric !== "http.requests") }, signIns);
  const last = play(world, 0, 40).moments.at(-1)!;
  const duration = { type: "duration", value: 44 * 60 };
  const [refused, failed] = [lineOf(last, DATA_API), lineOf(last, NODE.auth)];
  assert.deepEqual([refused.key, refused.params?.["duration"], refused.params?.["refused"]], ["summary.refused_part", duration, { type: "count", value: 4 }]);
  assert.deepEqual([failed.key, failed.params?.["duration"], failed.params?.["failed"]], ["summary.sign_ins_failed_part", duration, { type: "count", value: 2 }]);
  for (const line of [refused, failed]) assert.match(say(line), /44분/);
});

test("a card gives no response time for five minutes without a request, like the road", () => {
  const latency = count("http.latency_ms", DATA_API, -240, Array(640).fill(150));
  const timeOn = (api: Traffic) => screenAt(steadyWorld({ api, more: [latency] }), 0, 30).card(DATA_API).trends.find((one) => one.metric === "http.latency_ms")!.current;
  assert.equal(timeOn((minute) => ({ requests: minute < 20 ? 5 : 0, errors: 0 })), null);
  assert.deepEqual(timeOn(traffic(1080)), { type: "ms", value: 150 });
});

test("three failures spread over three hours open a problem in a quiet place, too", () => {
  // Nine requests in three hours, two of the failures in the last hour and one in the last ten minutes.
  const requests = [-130, -110, -95, -80, -70, -30, -10, 25];
  const errors = [-70, -20, 25];
  const load: Traffic = (minute) => ({ requests: requests.includes(minute) || errors.includes(minute) ? 1 : 0, errors: errors.includes(minute) ? 1 : 0 });
  const quietApi: Traffic = (minute) => ({ requests: minute % 30 === 0 ? 1 : 0, errors: 0 });
  const { moments } = play(worldOf({ from: -240, to: 60, functions: load, api: quietApi }), 0, 28);
  assert.ok(moments.at(-1)!.open.includes("a-10.failing-now"));
});

test("a headline that cannot judge still counts the things to take care of", () => {
  const { input, states } = screenAt(steadyWorld(), 0, 30);
  const todo = { id: "todo", ruleId: "pc-14.no-backup", status: "open", severity: "warning", nature: "preventive", foldedAt: null, acknowledgedAt: null, unconfirmedSince: null } as unknown as Finding;
  const detailOf = (patch: Partial<TargetState>, findings: Finding[]) =>
    headlineOf(input, findings, states.map((one) => (one.target === DATA_API ? { ...one, ...patch } : one))).detail;
  for (const [reason, name] of [["requests_stopped", "stopped_where"], ["warming_up", "warming_up_where"], ["no_rule", "failing_where"]] as const) {
    const patch = { verdict: "unavailable" as const, health: "unknown" as const, reason };
    assert.equal(detailOf(patch, [])?.key, `headline.${name}`);
    const told = detailOf(patch, [todo])!;
    assert.deepEqual([told.key, told.params?.count, told.params?.node?.type], [`headline.${name}_todo`, { type: "count", value: 1 }, "node"]);
    assert.equal(detailOf(patch, [{ ...todo, foldedAt: stamp(1) }])?.key, `headline.${name}`, "a folded one is not counted");
  }
  const few = states.map((one) => (one.verdict === "clear" && one.target !== SITE ? { ...one, verdict: "insufficient" as const, reason: "low_traffic" as const } : one));
  const told = headlineOf(input, [todo, { ...todo, id: "todo-2" }], few);
  assert.deepEqual([told.message.key, told.detail], ["headline.site_only", { key: "headline.few_requests_rest_todo", params: { count: { type: "count", value: 2 } } }]);
  assert.equal(headlineOf(input, [], few).detail?.key, "headline.few_requests_rest");
  const unseen = { ...input, world: { ...input.world, series: input.world.series.filter((one) => one.target !== SITE) } };
  assert.deepEqual(headlineOf(unseen, [todo], few).detail, { key: "headline.few_requests_todo", params: { count: { type: "count", value: 1 } } });
  const failing = screenAt(worldOf({ from: -240, to: 60, functions: (minute) => ({ requests: minute === 5 || minute === 25 ? 1 : 0, errors: minute === 25 ? 1 : 0 }), api: traffic(2) }), 0, 30);
  const { key, params } = headlineOf(failing.input, [todo], failing.states).detail!;
  assert.deepEqual([key, params!["count"], params!["failed"]], ["headline.failing_few_where_todo", { type: "count", value: 1 }, { type: "count", value: 1 }]);
});

test("time the app was closed is said before time a place was not read", () => {
  const { input, findings, states } = screenAt(steadyWorld({ functions: cut(traffic(720), 10, 26) }), 0, 40);
  assert.equal(headlineOf(input, findings, states).detail?.key, "headline.part_unread");
  const closed = { ...input, offGap: { sec: 3600, found: 0, unseen: 0 } };
  assert.equal(headlineOf(closed, findings, states).detail?.key, "headline.off_gap_clear");
});

test("a place without one reading in the hour is not called quiet", () => {
  // The collector says it can read, but no value came: not the same as no requests.
  const { input, states, findings, state } = screenAt(steadyWorld(), 0, 30);
  const empty = { ...input, world: { ...input.world, series: input.world.series.filter((one) => one.target !== FUNCTIONS) } };
  assert.equal(states.find((one) => one.target === FUNCTIONS)!.summary.key, "summary.requests");
  assert.equal(statesOf(empty, findings, state).find((one) => one.target === FUNCTIONS)!.summary.key, "summary.unavailable");
});

test("a partly read hour is not called the last hour, and is again once it was all read", () => {
  const world = steadyWorld({ functions: cut(traffic(720), 10, 26) });
  const { moments } = play(world, 0, 100);
  assert.equal(lineOf(moments[5]!, FUNCTIONS).key, "summary.requests");
  assert.deepEqual(lineOf(moments[40]!, FUNCTIONS), { key: "summary.requests_part", params: { duration: { type: "duration", value: 44 * 60 }, count: { type: "count", value: 528 } } });
  assert.deepEqual(lineOf(moments[90]!, FUNCTIONS), { key: "summary.requests", params: { count: { type: "count", value: 720 } } });
  assert.equal(lineOf(moments[40]!, DATA_API).key, "summary.requests", "a place read all the time keeps its whole hour");
  const later = screenAt(world, 0, 40);
  assert.deepEqual(headlineOf(later.input, later.findings, later.states).detail, { key: "headline.part_unread", params: { duration: { type: "duration", value: 16 * 60 } } });
  const current = later.card(FUNCTIONS).trends.find((one) => one.metric === "http.requests")!;
  assert.deepEqual([current.current, current.windowSec], [{ type: "count", value: 528 }, 44 * 60]);
});

test("the timeline shows when a place could not be read, once per outage", () => {
  const hole = steadyWorld({ functions: cut(traffic(720), 10, 26), api: cut(traffic(1080), 11, 26) });
  const { input } = screenAt(hole, 0, 40);
  const [line, ...others] = unreadEntries(input);
  assert.deepEqual([line!.message.key, seconds(line!.at), seconds(line!.endAt!), others.length], ["event.unread_many", timeOf(10), timeOf(26), 0]);
  assert.deepEqual(line!.message.params!["count"], { type: "count", value: 2 });
  // A missed reading or two is not an outage.
  assert.deepEqual(unreadTimes(screenAt(steadyWorld({ functions: cut(traffic(720), 10, 12) }), 0, 40).input), []);
  // A log that is only late is not an outage either.
  assert.deepEqual(unreadEntries(screenAt(steadyWorld({ api: cut(traffic(1080), 35, 400) }), 0, 40).input), []);
  // While it lasts, the line has no end.
  const now = screenAt(blocked(steadyWorld({ api: cut(traffic(1080), 30, 400) }), ["SB-4"], "timeout", 30), 0, 40);
  assert.deepEqual(unreadEntries(now.input).map((one) => [one.message.key, one.endAt]), [["event.unread_now", null]]);
});

test("an hour that is not over yet does not hide that a place can't be read", () => {
  // Its value will come at minute 60. The demo data has it already, the app can't.
  const hour: IngestItem = { type: "metric", metric: "http.requests", target: DATA_API, start: stamp(0), stepSec: 3600, values: [1080], quality: "measured" };
  const { input } = screenAt(blocked(steadyWorld({ api: cut(traffic(1080), 30, 400), more: [hour] }), ["SB-4"], "timeout", 30), 0, 40);
  assert.deepEqual(unreadEntries(input).map((one) => [one.message.key, seconds(one.at), one.endAt]), [["event.unread_now", timeOf(30), null]]);
});

test("the timeline tells what was filled in later from what never was", () => {
  // Both places stop at minute 20. At minute 36 they can be read again, and the logs of some of them are read back.
  const during = steadyWorld({ functions: cut(traffic(720), 20, 400), api: cut(traffic(1080), 20, 400) });
  const outages = rememberUnread([], screenAt(blocked(during, ["SB-4", "AP-4"], "timeout", 20), 0, 35).input);
  assert.deepEqual(outages.map((one) => [one.target, one.to]).toSorted(), [[DATA_API, null], [FUNCTIONS, null]].toSorted());
  const linesAfter = (setup: Partial<Setup>, known: Unread[] = outages) => {
    const [back, later] = [37, 40].map((minute) => screenAt(steadyWorld(setup), 0, minute).input);
    return unreadEntries(later!, rememberUnread(rememberUnread(known, back!), later!)).map((one) => one.message);
  };
  const [some, ...others] = linesAfter({ api: cut(traffic(1080), 20, 36) });
  assert.deepEqual([some!.key, some!.params!["filled"], some!.params!["node"], others.length], ["event.unread_rest_filled", { type: "count", value: 1 }, { type: "node", value: DATA_API }, 0]);
  // While the other place still cannot be read, the filled one gets a line of its own.
  const open = screenAt(blocked(steadyWorld({ api: cut(traffic(1080), 20, 400) }), ["SB-4"], "timeout", 20), 0, 40).input;
  assert.deepEqual(unreadEntries(open, rememberUnread(outages, open)).map((one) => one.message.key).toSorted(), ["event.unread_filled", "event.unread_now"]);
  assert.deepEqual(linesAfter({}).map((one) => one.key), ["event.unread_filled_many"], "the line that was shown does not vanish");
  assert.deepEqual(linesAfter({}, outages.slice(0, 1)).map((one) => one.key), ["event.unread_filled"]);
  assert.deepEqual(linesAfter({}, []), []);
});

test("an outage first seen when it was over keeps its line once it is filled in", () => {
  const hole = screenAt(steadyWorld({ api: cut(traffic(1080), 10, 26) }), 0, 40).input;
  const seen = rememberUnread([], hole);
  assert.deepEqual(unreadEntries(hole, seen).map((one) => [one.message.key, seconds(one.at)]), [["event.unread", timeOf(10)]]);
  const still = rememberUnread(seen, hole);
  assert.deepEqual(still, [{ target: DATA_API, from: timeOf(10), to: timeOf(26) }], "it is one outage, however often it is seen");
  const full = screenAt(steadyWorld(), 0, 45).input;
  assert.deepEqual(unreadEntries(full, rememberUnread(still, full)).map((one) => [one.message.key, seconds(one.at)]), [["event.unread_filled", timeOf(10)]]);
});

test("nothing is called filled in before it was read, and one place is counted once", () => {
  const api = cut(traffic(1080), 20, 400);
  const at = (minute: number, isBlocked: boolean) => {
    const world = steadyWorld({ api });
    return screenAt(isBlocked ? blocked(world, ["SB-4"], "timeout", 20) : world, 0, minute).input;
  };
  const known = rememberUnread([], at(30, true));
  // It answers again, but no value has come yet.
  const answered = { ...at(32, false), world: { ...at(32, true).world, coverage: at(10, false).world.coverage.map((row) => ({ ...row, lastSuccessAt: stamp(32) })) } };
  const waiting = rememberUnread(known, answered);
  assert.deepEqual(unreadEntries(answered, waiting).map((one) => [one.message.key, seconds(one.at)]), [["event.unread", timeOf(20)]]);
  const again = rememberUnread(rememberUnread(waiting, at(34, true)), at(35, true));
  assert.deepEqual(again.map((one) => [one.target, one.from, one.to]), [[DATA_API, timeOf(20), null]], "a second try is the same outage");
  const full = screenAt(steadyWorld(), 0, 60).input;
  const after = rememberUnread(again, full);
  assert.deepEqual(unreadEntries(full, after).map((one) => one.message.key), ["event.unread_filled"]);
  const gone = { ...full, world: { ...full.world, topology: { ...full.world.topology, nodes: full.world.topology.nodes.map((one) => (one.id === DATA_API ? { ...one, presence: "absent" as const } : one)) } } };
  assert.deepEqual(unreadEntries(gone, after), [], "a place that left the map is not mentioned");
});

test("time the app was closed is told once, not again as unread", () => {
  const off: IngestItem = { type: "event", id: "gap-1", kind: "monitor.gap", itemId: null, confidence: "confirmed", target: CLIENT, at: stamp(10), endAt: stamp(26), severity: "info", message: { key: "headline.off_gap" }, sourceId: "gap-1" };
  const world = steadyWorld({ functions: cut(traffic(720), 10, 26), more: [off] });
  assert.deepEqual(unreadEntries(screenAt(world, 0, 40).input), []);
});

test("time the app was closed is not told as filled in either", () => {
  const known: Unread[] = [{ target: DATA_API, from: timeOf(10), to: timeOf(26) }];
  const off: IngestItem = { type: "event", id: "gap-1", kind: "monitor.gap", itemId: null, confidence: "confirmed", target: CLIENT, at: stamp(10), endAt: stamp(26), severity: "info", message: { key: "headline.off_gap" }, sourceId: "gap-1" };
  assert.deepEqual(unreadEntries(screenAt(steadyWorld(), 0, 40).input, known).map((one) => one.message.key), ["event.unread_filled"]);
  assert.deepEqual(unreadEntries(screenAt(steadyWorld({ more: [off] }), 0, 40).input, known), []);
});

test("an outage is remembered for a day, not for ever", () => {
  const { input } = screenAt(steadyWorld(), 0, 5);
  const ended = (hoursAgo: number): Unread => ({ target: DATA_API, from: input.now - (hoursAgo + 1) * 3600, to: input.now - hoursAgo * 3600 });
  assert.deepEqual(rememberUnread([ended(25), ended(23)], input), [ended(23)]);
});

test("a timeline entry says what was true at its time, and a rise gets its own entry", () => {
  const world = steadyWorld({ functions: phases(720, [[-240, 0], [0, 0.04], [40, 0.5]]) });
  const engine = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules };
  let steps: Steps = {};
  const { moments } = play(world, 0, 60);
  for (const { findings } of moments) steps = remember(steps, Object.fromEntries(findings.map((finding) => [finding.id, { finding }])) as never);
  const last = moments.at(-1)!;
  const finding = last.findings.find((one) => one.status === "open" && steps[`${one.id}@${one.startedAt}`]!.length > 1)!;
  const lines = timelineOf(world, [finding], timeOf(60), { steps }).filter((one) => one.findingId === finding.id).toReversed();
  assert.deepEqual(lines.map((one) => one.severity), ["warning", "critical"]);
  assert.equal(lines[0]!.at, finding.startedAt);
  assert.ok(seconds(lines[1]!.at) >= timeOf(40), "the rise is told when it happened");
  assert.equal(lines[1]!.message.key, "event.finding.worse", "a rise is always told in the same words");
  assert.ok(visibleFindings({ ...engine, world }, {}).length === 0);
});

test("a rise with a new title shows the new title", () => {
  const finding = { id: "a", ruleId: "r", status: "open", severity: "critical", peakSeverity: "critical", startedAt: stamp(0), updatedAt: stamp(5), targets: [DATA_API], title: { key: "two" } } as unknown as Finding;
  const steps: Steps = { [`a@${stamp(0)}`]: [{ at: stamp(0), severity: "warning", title: { key: "one" }, worst: { title: { key: "one" }, evidence: [] } }, { at: stamp(5), severity: "critical", title: { key: "two" }, worst: { title: { key: "two" }, evidence: [] } }] };
  assert.ok(timelineOf(steadyWorld(), [finding], timeOf(10), { steps }).some((one) => one.message.key === "event.finding.worse"));
});

test("a finished problem is remembered by its highest number", () => {
  const at = (minute: number, times: number, status = "open") => ({ id: "a", startedAt: stamp(0), updatedAt: stamp(minute), severity: "warning", title: { key: "up", params: { times: { type: "times", value: times } } }, evidence: [], status }) as unknown as Finding;
  const steps = [at(0, 5), at(5, 7.5), at(9, 3)].reduce<Steps>((all, finding) => remember(all, { one: { finding } } as never), {});
  const timesOf = (finding: Finding) => atItsWorst(finding, steps).title.params!["times"];
  assert.deepEqual(timesOf(at(12, 1.6, "resolved")), { type: "times", value: 7.5 });
  const opened = [at(0, 7.5), at(5, 3)].reduce<Steps>((all, finding) => remember(all, { one: { finding } } as never), {});
  assert.deepEqual(atItsWorst(at(12, 1.6, "resolved"), opened).title.params!["times"], { type: "times", value: 7.5 }, "also when it opened at its peak");
  assert.deepEqual(timesOf(at(9, 3)), { type: "times", value: 3 }, "an open one says what is true now");
});

test("a finished problem is remembered by the highest share in its title", () => {
  const evidence = (value: number) => [{ label: { key: "evidence.requests" }, value: { type: "count", value } }];
  const at = (minute: number, share: number, requests: number, status = "open") => ({ id: "a", startedAt: stamp(0), updatedAt: stamp(minute), severity: "warning", peakSeverity: "warning", title: { key: "full", params: { used: { type: "percent", value: share } } }, evidence: evidence(requests), status }) as unknown as Finding;
  const steps = [at(0, 0.5, 40), at(5, 0.9, 20), at(9, 0.6, 60)].reduce<Steps>((all, finding) => remember(all, { one: { finding } } as never), {});
  const { title, evidence: told } = atItsWorst(at(12, 0.1, 80, "resolved"), steps);
  assert.deepEqual([title.params!["used"], told], [{ type: "percent", value: 0.9 }, evidence(20)], "the share decides, not the first evidence");
});

test("a finished problem keeps title, evidence and severity from one moment, its worst", () => {
  const evidence = (value: number, key = "evidence.requests", before?: number) =>
    [{ label: { key }, value: { type: "count", value }, ...(before === undefined ? {} : { compare: { label: { key: "evidence.usual" }, value: { type: "count", value: before } } }) }];
  const at = (minute: number, title: string, numbers: unknown[], status = "open") => ({ id: "a", startedAt: stamp(0), updatedAt: stamp(minute), severity: "warning", peakSeverity: "warning", title: { key: title }, evidence: numbers, status }) as unknown as Finding;
  const endOf = (moments: Finding[], last: unknown[]) => atItsWorst(at(30, "up", last, "resolved"), moments.reduce<Steps>((all, finding) => remember(all, { one: { finding } } as never), {}));
  assert.deepEqual(endOf([at(0, "up", evidence(4)), at(5, "up", evidence(16)), at(9, "up", evidence(3))], evidence(1)).evidence, evidence(16));
  assert.deepEqual(endOf([at(0, "up", evidence(16)), at(5, "up", evidence(4))], evidence(1)).evidence, evidence(16), "also when it opened at its worst");
  const memory = [at(0, "up", evidence(40, "evidence.memory_free")), at(5, "up", evidence(5, "evidence.memory_free")), at(9, "up", evidence(20, "evidence.memory_free"))];
  assert.deepEqual(endOf(memory, evidence(60, "evidence.memory_free")).evidence, evidence(5, "evidence.memory_free"), "the less is free, the worse");
  const falling = [at(0, "up", evidence(80, undefined, 300)), at(5, "up", evidence(10, undefined, 300)), at(9, "up", evidence(90, undefined, 300))];
  assert.deepEqual(endOf(falling, evidence(280, undefined, 300)).evidence, evidence(10, undefined, 300), "below the usual, the smallest is the worst");
  const renamed = endOf([at(0, "one", evidence(16)), at(5, "two", evidence(4))], evidence(1));
  assert.deepEqual([renamed.title.key, renamed.evidence], ["two", evidence(4)], "never the title of one moment with the numbers of another");
  const rose = remember({}, { one: { finding: { ...at(0, "up", evidence(4)), severity: "warning" } } } as never);
  assert.equal(atItsWorst({ ...at(9, "up", evidence(1), "resolved"), severity: "info" }, rose).severity, "warning");
});

test("steps are kept only for a new highest severity", () => {
  const at = (severity: "warning" | "critical", minute: number) => ({ one: { finding: { id: "a", startedAt: stamp(0), updatedAt: stamp(minute), severity, title: { key: severity }, evidence: [], status: "open" } } }) as never;
  const steps = [at("warning", 0), at("critical", 5), at("warning", 9), at("critical", 12)].reduce<Steps>(remember, {});
  assert.deepEqual(steps[`a@${stamp(0)}`]!.map((one) => [one.severity, one.at]), [["warning", stamp(0)], ["critical", stamp(5)]]);
});

// ── Check rows of a card ──────────────────────────────────────────

const rowOf = (screen: Pick<ReturnType<typeof screenAt>, "card">, target: string, itemId: string) => screen.card(target).coverage.find((one) => one.itemId === itemId)!;

test("a check row is not fine while one of its rules could not read", () => {
  const { input, state } = screenAt(steadyWorld(), 0, 30);
  const rowWith = (entries: typeof state) => cardOf(input, entries, FUNCTIONS).coverage.find((one) => one.itemId === "AP-4")!.verdict;
  const id = Object.keys(state).find((one) => one.startsWith("a-10.errors-up|") && one.includes(FUNCTIONS))!;
  assert.equal(rowWith(state), "clear");
  assert.equal(rowWith({ ...state, [id]: { ...state[id]!, verdict: "unavailable", reason: "timeout" } }), "unavailable");
});

test("a check row says the least certain of its rules' answers", () => {
  // No rule of this item judges the stone, so the order of the answers decides.
  const { input, state } = screenAt(steadyWorld(), 0, 30);
  const [first, ...rest] = Object.keys(state).filter((id) => id.startsWith("db-7."));
  assert.ok(first && rest.length > 1);
  const rowWith = (one: string, others: string) =>
    cardOf(input, { ...state, ...Object.fromEntries([[first, one] as const, ...rest.map((id) => [id, others] as const)].map(([id, verdict]) => [id, { ...state[id]!, verdict, reason: null }])) } as typeof state, DATABASE).coverage.find((row) => row.itemId === "DB-7")!.verdict;
  const order = ["learning", "insufficient", "clear", "not_applicable"];
  for (const [i, doubtful] of order.entries()) {
    for (const surer of order.slice(i + 1)) assert.deepEqual([rowWith(doubtful, surer), rowWith(surer, doubtful)], [doubtful, doubtful], `${doubtful} before ${surer}`);
  }
});

test("why a rule does not know is told by the values it judges, not by its evidence", () => {
  // Sign-in is read since ten minutes ago, and has no response time at all. The rule only shows that one as evidence.
  const days = 9;
  const usual: IngestItem = { type: "metric", metric: "http.requests", target: NODE.auth, start: stamp(-240 - days * 24 * HOUR), stepSec: USUAL_STEP_SEC, values: Array(days * 48).fill(90), quality: "measured" };
  const started = [usual, count("http.requests", NODE.auth, 20, Array(60).fill(3))];
  const base = steadyWorld();
  const world = addItems({ ...base, series: base.series.filter((one) => one.target !== NODE.auth) }, started);
  const entry = play(world, 0, 30).state[`sb-4.traffic-up|${NODE.auth}`]!;
  assert.deepEqual([entry.verdict, entry.reason], ["unavailable", "warming_up"]);
});

test("a list that was never read is not called fine", () => {
  const empty = steadyWorld();
  const never: World = { ...empty, objects: empty.objects.filter((one) => one.set !== "advisor.findings") };
  assert.deepEqual([rowOf(screenAt(never, 0, 5), DATA_API, "SB-3").verdict, rowOf(screenAt(never, 0, 5), DATA_API, "SB-3").verdictReason], ["unavailable", "not_checked_yet"]);
  const read = addItems(never, [advisor([], timeOf(0))]);
  assert.equal(rowOf(screenAt(read, 0, 5), DATA_API, "SB-3").verdict, "clear");
});

test("an item that could not be read gets no rule's answer", () => {
  // The rules last answered while the item was still read. That answer is not one for now.
  const { input, state } = screenAt(steadyWorld(), 0, 5);
  const world = blocked(input.world, ["SB-4"], "timeout", 5);
  const { reading, verdict, verdictReason } = rowOf({ card: (target: string) => cardOf({ ...input, world }, state, target) }, DATA_API, "SB-4");
  assert.deepEqual([reading, verdict, verdictReason], ["unavailable", "unavailable", "timeout"]);
});

test("a card says the same about an item on every stone, and never contradicts its stone", () => {
  const world = steadyWorld({ functions: phases(720, [[-240, 0], [0, 0.4]]), more: [deploy(0)] });
  const screen = screenAt(world, -5, 20);
  assert.ok(screen.open.includes("pc-7.deploy-regression"));
  assert.deepEqual([VERCEL, SITE].map((target) => rowOf(screen, target, "OP-1").verdict), ["clear", "clear"]);
  assert.equal(screen.states.find((one) => one.target === VERCEL)!.verdict, "firing");
  assert.ok(screen.card(VERCEL).coverage.some((one) => one.verdict === "firing"));
  assert.deepEqual(silentCards(screen.states, screen.states.map(({ target }) => screen.card(target))), []);
});

test("learning days follow the slowest metric", () => {
  const usual = (metric: string, target: string, days: number): IngestItem =>
    ({ type: "metric", metric, target, start: new Date((timeOf(0) - days * 86400) * 1000).toISOString().replace(".000Z", "Z"), stepSec: USUAL_STEP_SEC, quality: "measured", values: Array.from({ length: days * 48 }, () => 9) });
  const { input } = screenAt(steadyWorld(), 0, 0);
  const asked = input.rules.flatMap((rule) => Object.values(rule.values).flatMap((value) => {
    const base = "usual" in value ? rule.values[value.usual] : undefined;
    return base && "metric" in base ? rule.scope.kinds.flatMap((kind) => input.world.topology.nodes.filter((node) => node.kind === kind).map((node) => [base.metric, node.id] as const)) : [];
  }));
  const learnt = (daysOf: (i: number) => number) => ({ ...input, world: addItems({ ...input.world, series: [] }, [...new Map(asked.map((one) => [one.join("|"), one])).values()].map(([metric, target], i) => usual(metric, target, daysOf(i)))) });
  assert.equal(learningDaysLeft(learnt(() => 8)), null);
  assert.equal(learningDaysLeft(learnt((i) => (i === 0 ? 2 : 8))), 5);
  // Quiet places have no response time for most of the day. Their days are counted by the requests, zero included.
  const known = learnt(() => 8);
  const quietPlace = { ...known, world: { ...known.world, series: known.world.series.filter((one) => one.metric !== "http.latency_ms") } };
  assert.equal(learningDaysLeft(quietPlace), null);
});

test("needs setup, unsupported and not applicable are counted apart", () => {
  const world = steadyWorld();
  const [a, b, c, d] = world.coverage;
  const coverage = [{ ...a!, capability: "needs_setup" }, { ...b!, capability: "unsupported" }, { ...c!, capability: "unsupported" }, ...[1, 2, 3].map((n) => ({ ...d!, target: `${n}`, capability: "not_applicable" }))] as World["coverage"];
  assert.deepEqual(countsOf({ ...world, coverage }, timeOf(0)), { on: 0, unavailable: 0, needsSetup: 1, unsupported: 2, notApplicable: 3 });
});
