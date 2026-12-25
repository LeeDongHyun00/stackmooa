// 규칙의 조건과 값을 읽는다. 결과는 참 / 거짓 / 모름 세 가지다.

import type { Severity, StatusReason } from "../../../docs/stage1/contracts/common.ts";
import type { InventoryObject } from "../../../docs/stage1/contracts/ingest.ts";
import type { Vocabulary } from "../../../docs/stage1/contracts/registry.ts";
import type { Answer } from "../../../docs/stage1/contracts/screen.ts";
import type { Compare, Condition, Rule, TargetKind, TargetRef, ValueDef } from "../../../docs/stage1/contracts/rules.ts";
import type { Texts } from "./format.ts";
import { isTooSoonAfter, nearest, readEvents, readFact, readMetric, readObjects, readShareBefore, readUsual, related, seconds, targetsOf, whyNoMetric, type Value, type World } from "./world.ts";

export type Truth = boolean | undefined;
export type Values = Record<string, Value>;

const LEVEL_RANK: Record<InventoryObject["level"], number> = { INFO: 1, WARN: 2, ERROR: 3 };

/** A-14의 답. 열쇠는 "목록 이름|대상 키"다. schema.sql의 intent_answer와 같다. */
export type Answers = Record<string, { answer: Answer; level: InventoryObject["level"]; at: string }>;

export interface RuleContext {
  answers?: Answers;
  acks?: Record<string, { at: string; severity: Severity; measure: number | null }>;
  world: World;
  vocabulary: Vocabulary;
  texts: Texts;
  rule: Rule;
  kind: TargetKind;
  target: string;
  /** 목록의 묶음(점검 이름)마다 따로 볼 때만 채운다. */
  group: string | null;
  now: number;
  /** 앱이 다시 돌기 시작한 때. 꺼져 있거나 잠든 시간은 읽지 못한 시간으로 세지 않는다. */
  runningSince?: number | undefined;
}

export function evaluate(condition: Condition, values: Values): Truth {
  if ("all" in condition) {
    const parts = condition.all.map((part) => evaluate(part, values));
    return parts.includes(false) ? false : parts.includes(undefined) ? undefined : true;
  }
  if ("any" in condition) {
    const parts = condition.any.map((part) => evaluate(part, values));
    return parts.includes(true) ? true : parts.includes(undefined) ? undefined : false;
  }
  if ("not" in condition) {
    const inner = evaluate(condition.not, values);
    return inner === undefined ? undefined : !inner;
  }
  return compare(condition, values[condition.value]);
}

function compare(test: Compare, value: Value): Truth {
  if (value === undefined) return undefined;
  const number = typeof value === "number" ? value : NaN; // NaN과의 크기 비교는 늘 거짓이다.
  return [
    test.gte === undefined || number >= test.gte,
    test.gt === undefined || number > test.gt,
    test.lte === undefined || number <= test.lte,
    test.lt === undefined || number < test.lt,
    test.eq === undefined || value === test.eq,
    test.ne === undefined || value !== test.ne,
    test.in === undefined || test.in.includes(String(value)),
  ].every(Boolean);
}

export function targetFor(context: RuleContext, on: TargetRef | undefined): string | undefined {
  return !on || on === "self" ? context.target : nearest(context.world, context.target, targetsOf(context.world, on.kind))[0];
}

function arithmetic(a: Value, b: Value, work: (a: number, b: number) => number | null): Value {
  if (a === undefined || b === undefined) return undefined;
  return typeof a === "number" && typeof b === "number" ? work(a, b) : null;
}

function readCoverage(context: RuleContext, reasons: StatusReason[], read: "count" | "ageSec"): Value {
  const stuck = context.world.coverage.filter((row) =>
    related(context.world, row.target, context.target) && row.capability === "on" && row.reading === "unavailable" && reasons.includes(row.reason!));
  if (read === "count") return stuck.length;
  const ages = stuck.filter((row) => row.since).map((row) => context.now - Math.max(seconds(row.since!), context.runningSince ?? 0));
  return ages.length ? Math.max(...ages) : null;
}

export type ObjectsDef = Extract<ValueDef, { objects: string }>;

export function objectsDef(rule: Rule): ObjectsDef | undefined {
  return Object.values(rule.values).find((value): value is ObjectsDef => "objects" in value);
}

/** 답한 뒤에 등급이 오르면(WARN → ERROR) 답을 없던 것으로 보고 다시 묻는다. */
export function answerFor(context: RuleContext, set: string, item: InventoryObject): Answers[string] | null {
  const found = context.answers?.[`${set}|${item.key}`];
  return found && LEVEL_RANK[item.level] <= LEVEL_RANK[found.level] ? found : null;
}

/** 규칙이 세는 대상. "의도했어요"라고 답한 것은 뺀다. */
export function objectsOf(context: RuleContext, def: ObjectsDef): InventoryObject[] | undefined {
  return listedObjects(context, def)?.filter((item) => answerFor(context, def.objects, item)?.answer !== "intended");
}

export function listedObjects(context: RuleContext, def: ObjectsDef): InventoryObject[] | undefined {
  const target = targetFor(context, def.on);
  const found = target && readObjects(context.world, def.objects, target, context.now);
  if (!found) return undefined;
  const items = found.objects.filter((item) => def.levels.includes(item.level) && (context.group === null || item.groupKey === context.group));
  return items.length || found.complete ? items : undefined; // 일부만 읽었는데 없으면 "없다"가 아니라 모름이다.
}

function readUsualValue(context: RuleContext, { usual: name, pick }: Extract<ValueDef, { usual: string }>): Value | "learning" {
  const base = context.rule.values[name];
  if (!base || !("metric" in base)) throw new Error(`${context.rule.id}: usual은 지표 값만 가리킨다`);
  const query = { metric: base.metric, target: targetFor(context, base.on)!, dims: base.dims };
  const usual = readUsual(context.world, context.vocabulary, query, { windowSec: base.windowSec, now: context.now, pick });
  return usual === "learning" ? usual : usual.value;
}

type MetricDef = Extract<ValueDef, { metric: string }>;

function readMetricValue(context: RuleContext, def: MetricDef, target: string, values: Values): Value {
  const { world, vocabulary, now } = context;
  const age = def.split && values[def.split.at];
  if (def.split && age === undefined) return undefined;
  // 나눌 사건이 없으면(null) 앞쪽은 없고 뒤쪽은 구간 전체다.
  if (def.split?.side === "before" && typeof age !== "number") return null;
  const split = def.split && typeof age === "number" ? { at: now - age, side: def.split.side } : undefined;
  const span = { agg: def.agg, windowSec: def.windowSec, offsetSec: def.offsetSec ?? 0, now, minKnown: def.minKnown, split };
  return readMetric(world, vocabulary, { metric: def.metric, target, dims: def.dims }, span);
}

function readBefore(context: RuleContext, def: Extract<ValueDef, { shareBefore: [string, string] }>): Value {
  const target = targetFor(context, def.on);
  const { shareBefore: [part, whole], dims, beforeSec, atLeast, withinSec } = def;
  return target ? readShareBefore(context.world, context.vocabulary, { part, whole, target, dims, beforeSec, atLeast, withinSec, now: context.now }) : undefined;
}

/** 값 하나를 읽는 데 쓰는 앞의 값 */
export function usedBy(def: ValueDef): string[] {
  if ("divide" in def) return def.divide;
  if ("multiply" in def) return [def.multiply[0]];
  if ("usual" in def) return [def.usual];
  if ("least" in def) return def.least;
  return "metric" in def && def.split ? [def.split.at] : [];
}

function namesIn(condition: Condition): string[] {
  if ("all" in condition) return condition.all.flatMap(namesIn);
  if ("any" in condition) return condition.any.flatMap(namesIn);
  return "not" in condition ? namesIn(condition.not) : [condition.value];
}

/** Values the rule judges by. The rest is only evidence: not knowing it, or its usual, must not change the verdict. */
function judgedBy({ values, appliesWhen, minimum, holdWhen, recoveredWhen, levels, learningLevels = [] }: Rule): Set<string> {
  const conditions = [appliesWhen, minimum, holdWhen, recoveredWhen, ...[...levels, ...learningLevels].map((level) => level.when)].filter((one) => one !== undefined);
  const withSources = (name: string): string[] => [name, ...(values[name] ? usedBy(values[name]).flatMap(withSources) : [])];
  return new Set(conditions.flatMap(namesIn).flatMap(withSources));
}

/** 값을 모르는 까닭 하나. 자료는 오고 있는데 구간을 다 채우지 못했으면 "모으는 중"이다. */
export function whyUnknown(context: RuleContext): StatusReason {
  const judged = judgedBy(context.rule);
  const defs = Object.entries(context.rule.values).flatMap(([name, def]) => ("metric" in def && judged.has(name) ? [def] : []));
  const reasons = defs.map((def) => {
    const target = targetFor(context, def.on);
    return target ? whyNoMetric(context.world, context.vocabulary, { metric: def.metric, target, dims: def.dims }, context.now) : "not_checked_yet";
  });
  return reasons.find((reason) => reason === "no_new_data") ?? reasons.find((reason) => reason !== null) ?? (defs.length ? "warming_up" : "not_checked_yet");
}

/** Did the deploy that splits the time go live only moments ago? Then nothing is known about the time after it, though everything is being read. */
export function isJustSplit(context: RuleContext, values: Values): boolean {
  return Object.values(context.rule.values).some((def) => {
    if (!("metric" in def) || def.split?.side !== "after") return false;
    const age = values[def.split.at];
    const target = targetFor(context, def.on);
    return typeof age === "number" && target !== undefined && target !== null
      && isTooSoonAfter(context.world, context.vocabulary, { metric: def.metric, target, dims: def.dims }, context.now - age, context.now);
  });
}

function readSource(context: RuleContext, def: Extract<ValueDef, { fact: string } | { event: string }> | MetricDef, values: Values): Value {
  const { world, now } = context;
  const target = targetFor(context, def.on);
  if (!target) return undefined;
  if ("fact" in def) return readFact(world, def.fact, target, now);
  if ("metric" in def) return readMetricValue(context, def, target, values);
  const events = readEvents(world, def.event, target, def.withinSec, now);
  if (def.read === "count") return events.length;
  const open = events.filter((event) => event.endAt === null || seconds(event.endAt) > now);
  if (def.read === "open") return open.length;
  if (def.read === "openSec") return open.length ? Math.max(...open.map((event) => now - seconds(event.at))) : null;
  return events.length ? Math.min(...events.map((event) => now - seconds(event.at))) : null;
}

/** 둘 가운데 작은 수. 한쪽이 없으면(null) 다른 쪽이다. */
function least(a: Value, b: Value): Value {
  if (a === undefined || b === undefined) return undefined;
  const numbers = [a, b].filter((one) => typeof one === "number");
  return numbers.length ? Math.min(...numbers) : null;
}

/** values를 적힌 순서대로 읽는다. 뒤의 값은 앞의 값을 쓸 수 있다. */
export function readValues(context: RuleContext): { values: Values; learning: boolean } {
  const values: Values = {};
  const judged = judgedBy(context.rule);
  let learning = false;
  for (const [name, def] of Object.entries(context.rule.values)) {
    if ("divide" in def) values[name] = arithmetic(values[def.divide[0]], values[def.divide[1]], (a, b) => (b === 0 ? null : a / b));
    else if ("shareBefore" in def) values[name] = readBefore(context, def);
    else if ("multiply" in def) values[name] = arithmetic(values[def.multiply[0]], def.multiply[1], (a, b) => a * b);
    else if ("least" in def) values[name] = least(values[def.least[0]], values[def.least[1]]);
    else if ("coverage" in def) values[name] = readCoverage(context, def.coverage, def.read);
    else if ("objects" in def) values[name] = objectsOf(context, def)?.length;
    else if ("usual" in def) {
      const usual = readUsualValue(context, def);
      learning ||= usual === "learning" && judged.has(name);
      values[name] = usual === "learning" ? undefined : usual;
    } else values[name] = readSource(context, def, values);
  }
  return { values, learning };
}
