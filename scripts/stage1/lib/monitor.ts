// 감시 상태(H-4, C-7): 마지막 확인, 감시 범위의 개수, 평소를 배우는 날. 노드 카드의 감시 항목 줄도 여기서 만든다.

import type { StatusReason, Verdict } from "../../../docs/stage1/contracts/common.ts";
import type { CoverageCounts, CoverageRow, MonitorStatus } from "../../../docs/stage1/contracts/screen.ts";
import type { ItemRegistry } from "../../../docs/stage1/contracts/registry.ts";
import type { Rule } from "../../../docs/stage1/contracts/rules.ts";
import { objectsDef } from "./conditions.ts";
import type { EngineInput, EngineState } from "./engine.ts";
import { expireCoverage, lastCheckedAt, nearest, readObjects, related, seconds, targetsOf, USUAL_STEP_SEC, type CoverageState, type World } from "./world.ts";

const DAY = 86400;
/** 같은 시간대의 값이 이만큼 쌓이면 평소를 안다(A-10). world.ts의 readUsual과 같다. selftest.ts가 둘을 견준다. */
const LEARNING_DAYS = 7;

export interface MonitorInput extends EngineInput { registry: ItemRegistry; now: number }

export function countsOf(world: World, now: number): CoverageCounts {
  const rows = expireCoverage(world, now).coverage;
  const count = (test: (row: CoverageState) => boolean) => rows.filter(test).length;
  return {
    on: count((row) => row.capability === "on" && row.reading === "ok"), unavailable: count((row) => row.capability === "on" && row.reading !== "ok"),
    needsSetup: count((row) => row.capability === "needs_setup"), unsupported: count((row) => row.capability === "unsupported"),
    notApplicable: count((row) => row.capability === "not_applicable"),
  };
}

/** 규칙이 평소와 견주는 지표와 대상 */
function comparedWithUsual({ rules, world }: MonitorInput): { metric: string; target: string }[] {
  return rules.flatMap((rule) => Object.values(rule.values).flatMap((value) => {
    const base = "usual" in value ? rule.values[value.usual] : undefined;
    return base && "metric" in base ? rule.scope.kinds.flatMap((kind) => targetsOf(world, kind)).map((target) => ({ metric: base.metric, target })) : [];
  }));
}

/** 지금과 같은 시간대의 30분 값이 앞서 며칠치 있는가 */
function daysSeen({ world, now }: MonitorInput, asked: { metric: string; target: string }): number {
  const slotOf = (time: number) => Math.floor((time % DAY) / USUAL_STEP_SEC);
  const mine = world.series.filter((one) => one.metric === asked.metric && one.target === asked.target && one.stepSec === USUAL_STEP_SEC);
  const times = mine.flatMap((one) => one.values.flatMap((value, i) => (value === null ? [] : [seconds(one.start) + i * one.stepSec])));
  return new Set(times.filter((time) => slotOf(time) === slotOf(now) && Math.floor(time / DAY) < Math.floor(now / DAY)).map((time) => Math.floor(time / DAY))).size;
}

/** 가장 늦게 배우는 지표를 따른다. 다 배웠으면 null */
export function learningDaysLeft(input: MonitorInput): number | null {
  const days = comparedWithUsual(input).map((asked) => daysSeen(input, asked));
  const left = LEARNING_DAYS - Math.min(LEARNING_DAYS, ...days);
  return left > 0 ? left : null;
}

export function monitorOf(input: MonitorInput): MonitorStatus {
  const main = input.registry.items.filter((item) => item.mainFor.length > 0).map((item) => item.id);
  return {
    lastCheckedAt: lastCheckedAt(input.world, main), offGap: null, clockSkewSec: null, brokenChannels: [],
    learningDaysLeft: learningDaysLeft(input), counts: countsOf(input.world, input.now),
  };
}

// ── 감시 항목 한 줄 ──────────────────────────────────────────

interface Verdicts { verdict: Verdict; reason: StatusReason | null }
/** 앞의 것이 하나라도 있으면 그것을 말한다. "이상 없음"은 덜 미더운 판단이 하나도 없을 때만 나온다. 그 돌을 판단하는 규칙이 있으면 이 순서보다 그 답이 먼저다(verdictOf). */
const DOUBTFUL_FIRST: Verdict[] = ["unavailable", "learning", "insufficient", "clear", "not_applicable"];

const readsItem = (rule: Rule, itemId: string): boolean =>
  rule.requires.includes(itemId as Rule["requires"][number]) || (typeof rule.source === "string" ? rule.source === itemId : Object.values(rule.source).includes(itemId as never));

/** 묶음마다 보는 규칙은 목록이 비면 돌린 흔적이 없다. 목록을 읽었으면 이상 없음이고, 읽은 적이 없으면 모름이다. */
function emptyListVerdict({ world, now }: MonitorInput, rule: Rule, place: string): Verdicts[] {
  const set = rule.groupBy && objectsDef(rule)?.objects;
  if (!set) return [];
  const isRead = world.objects.some((one) => one.set === set && related(world, one.target, place) && readObjects(world, set, one.target, now));
  return [isRead ? { verdict: "clear", reason: null } : { verdict: "unavailable", reason: "not_checked_yet" }];
}

/** 이 항목의 자료로 돌린 규칙들의 판단을 하나로 모은다. 돌의 글과 어긋나지 않게, 그 돌을 판단하는 규칙(decides)이 있으면 그 답을 따른다. */
function verdictOf(input: MonitorInput, state: EngineState, row: CoverageState, target: string): Verdicts {
  const { rules, world } = input;
  if (row.capability === "not_applicable") return { verdict: "not_applicable", reason: row.reason ?? "not_checked_yet" };
  if (row.capability !== "on" || row.reading !== "ok") return { verdict: "unavailable", reason: row.reason ?? "not_checked_yet" };
  const mine = rules.filter((rule) => readsItem(rule, row.itemId));
  if (!mine.length) return { verdict: "not_applicable", reason: "no_rule" };
  const judgedOn = (place: string) => mine.flatMap((rule) => {
    const run: Verdicts[] = Object.entries(state).filter(([id]) => id.split("|")[0] === rule.id && related(world, id.split("|")[1]!, place)).map(([, entry]) => entry);
    return (run.length ? run : emptyListVerdict(input, rule, place)).map(({ verdict, reason }) => ({ rule, verdict, reason }));
  });
  const near = judgedOn(target);
  const judged = near.length ? near : judgedOn(row.target);
  const worst = judged.find((one) => one.verdict === "firing") ?? judged.find((one) => one.verdict === "unavailable") ?? judged.find((one) => one.rule.decides)
    ?? DOUBTFUL_FIRST.flatMap((verdict) => judged.filter((one) => one.verdict === verdict))[0];
  return worst ? { verdict: worst.verdict, reason: worst.reason } : { verdict: "unavailable", reason: "not_checked_yet" };
}

/** 이 돌에 결과가 보이는 감시 항목(registry/items.json의 showOn) */
export function coverageRows(input: MonitorInput, state: EngineState, target: string, kind: string): CoverageRow[] {
  const { coverage } = expireCoverage(input.world, input.now);
  return input.registry.items.filter((item) => (item.showOn as string[]).includes(kind)).flatMap((item): CoverageRow[] => {
    const rows = coverage.filter((row) => row.itemId === item.id);
    const near = nearest(input.world, target, rows.map((row) => row.target))[0];
    const row = rows.find((one) => one.target === near);
    if (!row) return [];
    const { verdict, reason } = verdictOf(input, state, row, target);
    const { capability, reading, missingPermissions = [], lastSuccessAt } = row;
    return [{ itemId: item.id, target: row.target, capability, reading, reason: row.reason, missingPermissions, lastSuccessAt, verdict, verdictReason: reason }];
  });
}
