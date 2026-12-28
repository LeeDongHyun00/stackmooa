// 감시 상태(H-4, C-7): 마지막 확인, 감시 범위의 개수, 평소를 배우는 날. 노드 카드의 감시 항목 줄도 여기서 만든다.

import type { StatusReason, Verdict } from "../../../docs/stage1/contracts/common.ts";
import type { CoverageCounts, CoverageRow, MonitorStatus, ProviderCheck } from "../../../docs/stage1/contracts/screen.ts";
import type { ItemRegistry } from "../../../docs/stage1/contracts/registry.ts";
import type { Rule } from "../../../docs/stage1/contracts/rules.ts";
import { objectsDef } from "./conditions.ts";
import { visibleFindings, type EngineInput, type EngineState } from "./engine.ts";
import { expireCoverage, lastCheckedAt, nearest, readObjects, related, rowsNear, seconds, targetsOf, USUAL_STEP_SEC, type CoverageState, type World } from "./world.ts";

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

/** 규칙이 평소와 견주는 지표와 대상. 응답 시간은 요청이 온 때만 있어서, 지켜본 날은 요청 수로 센다. 그러지 않으면 요청이 드문 곳은 영영 배우는 중이다. */
function comparedWithUsual({ rules, world }: MonitorInput): { metric: string; target: string }[] {
  return rules.flatMap((rule) => Object.values(rule.values).flatMap((value) => {
    const base = "usual" in value ? rule.values[value.usual] : undefined;
    return base && "metric" in base ? rule.scope.kinds.flatMap((kind) => targetsOf(world, kind)).map((target) => ({ metric: base.metric === "http.latency_ms" ? "http.requests" : base.metric, target })) : [];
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

/** The place the app looks at by itself. Its answer is none of a provider. */
const OWN_LOOK = "vercel.site";

/** When each provider last answered, by the item it answered the longest ago */
function providersOf({ registry, world }: MonitorInput): ProviderCheck[] {
  const { groups, nodes } = world.topology;
  const items = registry.items.filter((item) => item.mainFor.some((kind) => kind !== OWN_LOOK)).map((item) => item.id as string);
  return [...new Set(groups.map((group) => group.provider))].map((provider) => {
    const isIts = (target: string) => groups.some((group) => group.provider === provider && (group.id === target || nodes.some((node) => node.id === target && node.groupId === group.id)));
    return { provider, lastCheckedAt: lastCheckedAt({ ...world, coverage: world.coverage.filter((row) => isIts(row.target)) }, items) };
  });
}

export function monitorOf(input: MonitorInput): MonitorStatus {
  const main = input.registry.items.filter((item) => item.mainFor.length > 0).map((item) => item.id);
  return {
    lastCheckedAt: lastCheckedAt(input.world, main), offGap: null, clockSkewSec: null, brokenChannels: [],
    learningDaysLeft: learningDaysLeft(input), counts: countsOf(input.world, input.now), providers: providersOf(input),
  };
}

// ── 감시 항목 한 줄 ──────────────────────────────────────────

interface Verdicts { verdict: Verdict; reason: StatusReason | null }
/** 앞의 것이 하나라도 있으면 그것을 말한다. "이상 없음"은 덜 미더운 판단이 하나도 없을 때만 나온다. 그 돌을 판단하는 규칙이 있으면 이 순서보다 그 답이 먼저다(verdictOf). */
const DOUBTFUL_FIRST: Verdict[] = ["unavailable", "learning", "insufficient", "clear", "not_applicable"];

/** 요금제는 규칙을 돌릴지 정할 때만 본다. 백업이 없다는 문제를 "무료 플랜 정지 예고"의 답으로 적지 않는다. */
const PLAN = "supabase.plan";

/** 규칙이 이 항목이 보는 곳의 값으로 판단하는가. 배포 시각이나 요금제처럼 알아 두기만 하는 것은 아니다. */
function usesValueOf({ vocabulary }: MonitorInput, rule: Rule, on: string): boolean {
  const has = (entries: { name: string; on: string[] }[], name: string) => name !== PLAN && entries.some((one) => one.name === name && one.on.includes(on));
  return Object.values(rule.values).some((value) => ("metric" in value && has(vocabulary.metrics, value.metric))
    || ("fact" in value && has(vocabulary.facts, value.fact)) || ("objects" in value && has(vocabulary.objectSets, value.objects)));
}

/** 이 규칙의 답이 이 항목의 답이기도 한가 */
function judges(input: MonitorInput, rule: Rule, item: ItemRegistry["items"][number]): boolean {
  if (typeof rule.source === "string" ? rule.source === item.id : Object.values(rule.source).includes(item.id as never)) return true;
  return rule.requires.includes(item.id) && usesValueOf(input, rule, item.coverageOn);
}

/** 묶음마다 보는 규칙은 목록이 비면 돌린 흔적이 없다. 목록을 읽었으면 이상 없음이고, 읽은 적이 없으면 모름이다. */
function emptyListVerdict({ world, now }: MonitorInput, rule: Rule, place: string): Verdicts[] {
  const set = rule.groupBy && objectsDef(rule)?.objects;
  if (!set) return [];
  const isRead = world.objects.some((one) => one.set === set && related(world, one.target, place) && readObjects(world, set, one.target, now));
  return [isRead ? { verdict: "clear", reason: null } : { verdict: "unavailable", reason: "not_checked_yet" }];
}

type Item = ItemRegistry["items"][number];

/** 이 곳에서 돌린 규칙의 답이 이 돌의 답이기도 한가. 같은 곳이거나, 한쪽이 다른 쪽의 묶음이거나, 규칙이 그 돌도 함께 짚는다(highlight). */
function speaksOf({ world }: MonitorInput, rule: Rule, place: string, target: string): boolean {
  if (related(world, place, target)) return true;
  return rule.highlight.some((ref) => ref !== "self" && targetsOf(world, ref.kind).includes(target) && nearest(world, place, targetsOf(world, ref.kind)).includes(target));
}

/** 이 항목의 자료로 돌린 규칙들의 판단을 하나로 모은다. 돌의 글과 어긋나지 않게, 그 돌을 판단하는 규칙(decides)이 있으면 그 답을 따른다. */
function verdictOf(input: MonitorInput, state: EngineState, item: Item, row: CoverageState, target: string): Verdicts {
  if (row.capability === "not_applicable") return { verdict: "not_applicable", reason: row.reason ?? "not_checked_yet" };
  if (row.capability !== "on" || row.reading !== "ok") return { verdict: "unavailable", reason: row.reason ?? "not_checked_yet" };
  const mine = input.rules.filter((rule) => judges(input, rule, item));
  if (!mine.length) return { verdict: "not_applicable", reason: "no_rule" };
  const judgedOn = (place: string) => mine.flatMap((rule) => {
    const run: Verdicts[] = Object.entries(state).filter(([id]) => id.split("|")[0] === rule.id && speaksOf(input, rule, id.split("|")[1]!, place)).map(([, entry]) => entry);
    return (run.length ? run : emptyListVerdict(input, rule, place)).map(({ verdict, reason }) => ({ rule, verdict, reason }));
  });
  const near = judgedOn(target);
  const judged = near.length ? near : judgedOn(row.target);
  const worst = judged.find((one) => one.verdict === "firing") ?? judged.find((one) => one.verdict === "unavailable") ?? judged.find((one) => one.rule.decides)
    ?? DOUBTFUL_FIRST.flatMap((verdict) => judged.filter((one) => one.verdict === verdict))[0];
  return worst ? { verdict: worst.verdict, reason: worst.reason } : { verdict: "unavailable", reason: "not_checked_yet" };
}

function rowFor(input: MonitorInput, state: EngineState, item: Item, target: string): CoverageRow[] {
  const [row] = rowsNear(expireCoverage(input.world, input.now), item.id, target);
  if (!row) return [];
  const { verdict, reason } = verdictOf(input, state, item, row, target);
  const { capability, reading, missingPermissions = [], lastSuccessAt } = row;
  return [{ itemId: item.id, target: row.target, capability, reading, reason: row.reason, missingPermissions, lastSuccessAt, verdict, verdictReason: reason }];
}

/** 돌을 물들인 문제를 본 항목. 요청이 몰린 사용자 돌처럼 제 항목으로는 볼 수 없는 문제면 그것을 본 항목의 줄을 더한다. */
function rowsBehind(input: MonitorInput, state: EngineState, target: string): CoverageRow[] {
  const groupOf = (id: string) => input.world.topology.nodes.find((node) => node.id === id)?.groupId;
  const loud = visibleFindings(input, state).filter((one) => one.status === "open" && one.nature === "incident" && one.unconfirmedSince === null
    && one.targets.some((place) => place === target || groupOf(place) === target));
  return loud.flatMap(({ id, ruleId }) => {
    const rule = input.rules.find((one) => one.id === ruleId);
    const place = id.split("|")[1]!;
    const rows = rule ? input.registry.items.filter((item) => judges(input, rule, item)).flatMap((item) => rowFor(input, state, item, place)) : [];
    // PC-7처럼 항목을 직접 가리키지 않는 점검은 그 돌의 대표 항목으로 말한다.
    const kind = input.world.topology.nodes.find((node) => node.id === place)?.kind;
    const main = input.registry.items.filter((item) => kind && (item.mainFor as string[]).includes(kind)).flatMap((item) => rowFor(input, state, item, place));
    return [...rows, ...main].filter((row) => row.verdict === "firing");
  }).toSorted((a, b) => Number(related(input.world, b.target, target)) - Number(related(input.world, a.target, target))).slice(0, 1);
}

/** 이 돌에 결과가 보이는 감시 항목(registry/items.json의 showOn). 돌에 문제가 있으면 적어도 한 줄은 그 문제를 말한다. */
export function coverageRows(input: MonitorInput, state: EngineState, target: string, kind: string): CoverageRow[] {
  const own = input.registry.items.filter((item) => (item.showOn as string[]).includes(kind)).flatMap((item) => rowFor(input, state, item, target));
  return own.some((row) => row.verdict === "firing") ? own : [...own, ...rowsBehind(input, state, target)];
}
