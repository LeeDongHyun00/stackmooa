// 규칙(rules/*.json)을 돌려 문제(Finding)를 만드는 기준 구현.
// 앱의 엔진은 Rust로 쓴다. 이 파일은 규칙 형식의 뜻을 못 박고, 데모의 정답이 규칙과 맞는지 확인하는 데 쓴다.

import type { Message, MessageParam, Severity, StatusReason, Verdict } from "../../../docs/stage1/contracts/common.ts";
import type { Vocabulary } from "../../../docs/stage1/contracts/registry.ts";
import type { MessageDef, ParamDef, Rule } from "../../../docs/stage1/contracts/rules.ts";
import type { Counts, Evidence, Finding } from "../../../docs/stage1/contracts/screen.ts";
import {
  aboutOf, answerFor, appliesByFacts, evaluate, isJustSplit, listedObjects, objectsDef, objectsOf, readValues, seenUntil, targetFor, whyUnknown, type About, type Answers, type RuleContext, type Values,
} from "./conditions.ts";
import type { Texts } from "./format.ts";
import { isFailingNow } from "./seen.ts";
import { byText, expireCoverage, readKnown, readMetric, related, rowsNear, seconds, targetsOf, type Value, type World } from "./world.ts";

const RELATED_DEPLOY_SEC = 1800;
const COVER_AFTER_SEC = 1800;
/** 이보다 긴 구간을 보는 규칙은 문제가 끝난 뒤에도 한동안 참이다. */
const LAGGING_SEC = 600;
/** 더는 평가하지 않는 대상의 닫힌 문제를 상태에 남겨 두는 시간. 기록은 finding 테이블에 따로 있다. */
const KEEP_CLOSED_SEC = 86400;
/** 조건이 풀린 뒤 이만큼 성공한 요청을 봐야 나아졌다고 본다(recoveredBySuccess). */
const SUCCESSES_TO_RECOVER = 3;
/** 닫힌 지 이만큼 안에 다시 열리면 같은 사건으로 잇는다(9-2). */
export const REOPEN_SEC = 3600;
/** 이만큼 넘게 돌리지 않았으면 앱이 꺼져 있었거나 PC가 잠들어 있었다. */
const PAUSED_SEC = 180;
/** 답할 때의 이만큼이 되면 더 나빠졌다고 본다(9-3). */
const WORSE_TIMES = 2;
/** 답할 때 이미 절반쯤 실패하고 있었으면 두 배가 될 수 없다. 이만큼 더 오르고 성공이 반으로 줄어도 더 나빠졌다고 본다. */
const WORSE_POINTS = 0.2;
const ROUNDING = 1e-9;
export const SEVERITY_RANK: Record<Severity, number> = { info: 1, warning: 2, critical: 3 };

export interface Entry {
  verdict: Verdict;
  /** clear와 firing이 아니면 까닭 */
  reason: StatusReason | null;
  /** 마지막으로 돌린 때. 열린 문제의 상태를 확인했는지와 상관없다. */
  at: number;
  /** worseBy 값. "확인했어요"를 누를 때 함께 기억한다. */
  measure: number | null;
  /** 단계마다 조건이 참이 된 시각 */
  pending: Partial<Record<Severity, number>>;
  clearSince: number | null;
  finding: Finding | null;
  /** 더 심해서 앞에 선 적이 있는, 이 문제를 덮던 문제들의 id. 닫힐 때까지 남는다. */
  ledOver?: string[];
  /** The items an open problem about lost reads is about. */
  about?: About;
}
export type EngineState = Record<string, Entry>;
/** "확인했어요"(9-3). 열쇠는 Finding.id다. 문제가 닫혔다 다시 열려도 남는다. schema.sql의 finding_ack와 같다. */
export type Acks = Record<string, { at: string; severity: Severity; measure: number | null }>;
export interface EngineInput {
  world: World;
  vocabulary: Vocabulary;
  texts: Texts;
  rules: Rule[];
  answers?: Answers;
  acks?: Acks;
  /** 사용자가 끈 규칙(9-3). 감시가 끊긴 것을 알리는 규칙(A-6)은 끌 수 없다. */
  rulesOff?: string[];
  /** 앱이 다시 돌기 시작한 때(켬, 절전에서 깸). 읽지 못한 시간은 이보다 앞을 세지 않는다. */
  runningSince?: number | undefined;
}

export const canTurnOff = (rule: Rule): boolean => rule.source !== "A-6";
export const isOff = (input: EngineInput, rule: Rule): boolean => canTurnOff(rule) && (input.rulesOff ?? []).includes(rule.id);

// ── 판단 ─────────────────────────────────────────────────

function sourceOf(context: RuleContext): Finding["source"] {
  const { source } = context.rule;
  return typeof source === "string" ? source : source[context.kind]!;
}

interface Blocked { verdict: "not_applicable" | "unavailable"; reason: StatusReason }

function blockedBy(context: RuleContext): Blocked | null {
  const needed = new Set<string>([sourceOf(context), ...context.rule.requires]);
  // PC and A are the app's own checks: nobody reads them, so no row says whether they were read.
  const near = [...needed].filter((itemId) => !/^(PC|A)-/.test(itemId)).map((itemId) => rowsNear(context.world, itemId, context.target).toSorted((a, b) => byText(a.target, b.target)));
  const rows = near.flat();
  const missing = rows.find((row) => row.capability === "not_applicable");
  if (missing) return { verdict: "not_applicable", reason: missing.reason ?? "not_checked_yet" };
  const unread = rows.find((row) => row.capability !== "on" || row.reading === "unavailable");
  if (unread) return { verdict: "unavailable", reason: unread.reason ?? "not_checked_yet" };
  // Nobody said anything about an item: it was not read. That is no reason to call it fine.
  return near.some((one) => !one.length) ? { verdict: "unavailable", reason: "not_checked_yet" } : null;
}

type Level = Rule["levels"][number];
/** hits: 조건이 참인 단계. 열린 뒤 holdWhen만 참이면 비어 있다. */
interface Judgement { verdict: Verdict; reason: StatusReason | null; hits: Level[]; values: Values; learning: boolean }

const isAboutEvents = ({ values = {} }: Rule): boolean => Object.values(values).length > 0 && Object.values(values).every((def) => "event" in def);

/**
 * What can't be read is not judged. One thing is told all the same: an event that was seen before the reading broke off, like a failed deployment.
 * It did happen. Once told, it is "could not be confirmed" like any other problem.
 */
function judge(context: RuleContext, open: boolean): Judgement {
  const blocked = blockedBy(context);
  if (!blocked) return weigh(context, open);
  const seen = blocked.verdict === "unavailable" && !open && isAboutEvents(context.rule) ? weigh(context, open) : null;
  return seen?.verdict === "firing" ? seen : { ...blocked, hits: [], values: {}, learning: false };
}

function weigh(context: RuleContext, open: boolean): Judgement {
  const { rule } = context;
  const { values, learning } = readValues(context);
  const reasonFor = (verdict: Verdict): StatusReason | null => {
    if (verdict === "insufficient") return "low_traffic";
    if (verdict === "learning") return "learning_baseline";
    if (verdict === "not_applicable") return rule.notApplicableReason ?? "not_checked_yet";
    return verdict === "unavailable" ? whyUnknown(context) : null;
  };
  const result = (known: Verdict, hits: Level[] = []): Judgement => {
    // Right after a deploy too little has been seen, which is not the same as being unable to read. An open problem stays confirmed, so its end is told.
    const verdict = known === "unavailable" && whyUnknown(context) === "warming_up" && isJustSplit(context, values) ? "insufficient" : known;
    return { verdict, reason: reasonFor(verdict), hits, values, learning };
  };

  // 한 번 열린 문제는 배포 30분이 지났다는 이유로 닫히지 않는다.
  // Not so if a setting was taken back or the plan changed: nothing is watched there any more. A fact nobody knows ends nothing.
  const applies = rule.appliesWhen ? evaluate(rule.appliesWhen, values) : true;
  const isOver = applies === false && appliesByFacts(rule);
  if (applies !== true && (!open || isOver)) return result(applies === false ? "not_applicable" : "unavailable");
  const enough = rule.minimum ? evaluate(rule.minimum, values) : true;
  // 평소를 배우는 7일 동안은 고정 기준(learningLevels)으로 본다(A-10).
  const fixed = learning ? rule.learningLevels : undefined;
  const levels = fixed ?? rule.levels;
  const truths = levels.map((level) => (enough ? evaluate(level.when, values) : false));
  const hits = levels.filter((_, i) => truths[i] === true);
  if (hits.length) return result("firing", hits);

  const held = open && rule.holdWhen && !fixed ? evaluate(rule.holdWhen, values) : false;
  if (held !== false) return result(held ? "firing" : "unavailable");
  // 이어질 조건이 풀렸다. 표본이 모자라도 "못 본다"로 두지 않고, 성공한 요청을 봤는지로 닫을지 정한다(settle).
  if (open && rule.holdWhen && rule.recoveredBySuccess) return result("clear");
  if (enough !== true) return result(enough === false ? "insufficient" : "unavailable");
  if (truths.includes(undefined)) return result(learning ? "learning" : "unavailable");
  return result("clear");
}

// ── 문장과 근거 ─────────────────────────────────────────────

function param(def: ParamDef, context: RuleContext, values: Values): MessageParam | null {
  const name = typeof def.value === "string" && def.value.startsWith("$") ? def.value.slice(1) : null;
  const value = name === null ? def.value : name === "self" ? context.target : values[name];
  // A rule knows how long ago something was. A sentence says when.
  if (def.type === "time" && typeof value === "number") return { type: "time", value: iso(context.now - value) };
  return value === undefined || value === null ? null : ({ type: def.type, value } as MessageParam);
}

function message(def: MessageDef, context: RuleContext, values: Values): Message {
  const wanted = def.key.replace("{group}", context.group ?? "");
  const key = Object.hasOwn(context.texts, wanted) || !def.fallbackKey ? wanted : def.fallbackKey;
  const params = Object.entries(def.params ?? {}).flatMap(([name, item]) => {
    const found = param(item, context, values);
    return found ? [[name, found] as const] : [];
  });
  return params.length ? { key, params: Object.fromEntries(params) } : { key };
}

/** 근거의 숫자가 몇 초 동안의 값인지. 계산한 값(나누기, 평소)은 재료의 구간을 따른다. 구간이 없는 값이면 null이다. */
export function windowOf(rule: Rule, { value }: ParamDef): number | null {
  const def = typeof value === "string" && value.startsWith("$") ? rule.values[value.slice(1)] : undefined;
  if (!def) return null;
  const from = (name: string) => windowOf(rule, { type: "count", value: `$${name}` });
  if ("metric" in def) return def.agg === "last" ? null : def.windowSec;
  if ("divide" in def) return from(def.divide[0]);
  if ("multiply" in def) return from(def.multiply[0]);
  if ("least" in def) return from(def.least[0]);
  if ("usual" in def) return from(def.usual);
  return "event" in def && def.read === "count" ? def.withinSec : null;
}

/** "30 of 124" for a share of requests. A share alone looks the same for 1 of 2 and 100 of 200. */
function countsOf(rule: Rule, { type, value }: ParamDef, values: Values): Counts | null {
  const def = type === "percent" && typeof value === "string" ? rule.values[value.slice(1)] : undefined;
  if (!def || !("divide" in def)) return null;
  const [part, of] = def.divide.map((name) => values[name]);
  return typeof part === "number" && typeof of === "number" ? { part, of } : null;
}

function withCounts<T extends object>(told: T, counts: Counts | null): T & { counts?: Counts } {
  return counts ? { ...told, counts } : told;
}

function evidenceOf(context: RuleContext, values: Values, opened: Evidence[] | null): Evidence[] {
  return context.rule.evidence.flatMap((def) => {
    const value = param(def.value, context, values);
    if (!value) return [];
    const label = message(def.label, context, values);
    // 비교값은 문제가 열린 순간의 것을 그대로 둔다. 비교 구간이 문제 구간으로 밀려 들어오기 때문이다.
    const before = opened?.find((item) => item.label.key === label.key)?.compare;
    const fresh = def.compare && param(def.compare.value, context, values);
    const compare = before ?? (fresh ? withCounts({ label: message(def.compare!.label, context, values), value: fresh, windowSec: windowOf(context.rule, def.compare!.value) }, countsOf(context.rule, def.compare!.value, values)) : undefined);
    const source = context.rule.values[String(def.value.value).slice(1)];
    const from = source && "metric" in source ? { metric: source.metric, target: targetFor(context, source.on)! } : {};
    return [{ ...withCounts({ label, value, windowSec: windowOf(context.rule, def.value) }, countsOf(context.rule, def.value, values)), ...(compare ? { compare } : {}), ...from }];
  });
}

function questionOf(context: RuleContext): Finding["question"] {
  const { rule } = context;
  const def = objectsDef(rule);
  if (!rule.question || !def) return null;
  const subjects = (listedObjects(context, def) ?? []).toSorted((a, b) => byText(a.key, b.key)).map((item) => {
    const found = answerFor(context, def.objects, item);
    return { key: item.key, label: item.label, answer: found?.answer ?? null, answeredAt: found?.at ?? null };
  });
  return { mode: rule.question.mode, prompt: { key: rule.question.prompt.key }, subjects };
}

const iso = (time: number): string => new Date(time * 1000).toISOString().replace(".000Z", "Z");

function relatedDeploys(context: RuleContext, start: number): string[] {
  if (context.rule.nature === "preventive") return [];
  return context.world.events.filter((event) => {
    const before = start - seconds(event.at);
    return ["deployment.live", "function.deployed"].includes(event.kind) && before >= 0 && before <= RELATED_DEPLOY_SEC;
  }).toSorted((a, b) => seconds(a.at) - seconds(b.at) || byText(a.id, b.id)).map((event) => event.id);
}

const measureOf = (rule: Rule, values: Values): number | null => numberOr(rule.worseBy ? values[rule.worseBy] : null);

function stateKey(context: RuleContext): string {
  return [context.rule.id, context.target, ...(context.group ? [context.group] : [])].join("|");
}

/** 닫힌 지 얼마 안 된 같은 문제면 새 사건이 아니라 이어진 사건이다. 대상이 사라졌거나 의도했다고 답해 닫은 것은 잇지 않는다. */
function recentlyClosed(entry: Entry | undefined, now: number): Finding | null {
  const last = entry?.finding;
  return last?.status === "resolved" && last.recovery && now - seconds(last.resolvedAt!) <= REOPEN_SEC ? last : null;
}

const numberOr = (value: Value): number | null => (typeof value === "number" ? value : null);

const SHARES_ACK = ["a-10.errors-up", "a-10.failing-now"];

/**
 * 이 문제에 이어지는 답. 같은 에러를 보는 두 규칙(a-10)은 한쪽에 한 답이 다른 쪽에도 이어진다. 다른 묶음에서는 이어지지 않는다.
 * 그러지 않으면 "지금 실패하고 있어요"에 답한 뒤 같은 에러가 "에러가 늘었어요"로 다시 온다.
 */
function ackKeyFor(acks: Acks | undefined, id: string): string | undefined {
  if (!acks || acks[id]) return acks && id;
  const [ruleId, target] = id.split("|") as [string, string];
  if (!SHARES_ACK.includes(ruleId)) return undefined;
  return SHARES_ACK.map((other) => `${other}|${target}`).find((key) => acks[key]);
}

/** 형제의 답을 쓸 때 "두 배로 나빠졌는가"는 답한 규칙의 값으로 본다. 규칙마다 보는 구간이 달라 값끼리 견줄 수 없다. */
function ackFor(input: EngineInput, state: EngineState, id: string): Acks[string] | undefined {
  const { rules, acks } = input;
  const key = ackKeyFor(acks, id);
  const ack = key && acks![key];
  if (!ack || key === id) return ack || undefined;
  // 끈 규칙은 더 나빠졌는지 볼 수 없다. 그 답으로 다른 규칙을 조용하게 하면 새 장애를 숨긴다.
  if (rules.some((rule) => rule.id === key.split("|")[0] && isOff(input, rule))) return undefined;
  return acknowledgedAt({ [id]: ack }, id, ack.severity, state[key]?.measure ?? null) ? { ...ack, measure: null } : undefined;
}

/** 값이 두 배가 됐거나, 크게 오르면서 성공한 몫이 절반 아래로 줄었는가. 뒤의 것은 실패율(0~1)에만 뜻이 있다. */
function hasWorsened(measure: number, before: number): boolean {
  if (before <= 0) return false;
  // The last digit of a share depends on who worked it out.
  if (measure * (1 + ROUNDING) >= WORSE_TIMES * before) return true;
  return measure <= 1 && measure > before + WORSE_POINTS && 1 - measure < (1 - before) / WORSE_TIMES;
}

/** 답한 뒤 등급이 오르거나 값이 크게 나빠지면 "확인했어요"를 없던 것으로 본다. */
function acknowledgedAt(acks: Acks | undefined, id: string, severity: Severity, measure: number | null): string | null {
  const ack = acks?.[id];
  if (!ack) return null;
  const isWorse = SEVERITY_RANK[severity] > SEVERITY_RANK[ack.severity]
    || (measure !== null && ack.measure !== null && hasWorsened(measure, ack.measure));
  return isWorse ? null : ack.at;
}

/** 답할 때의 실패율이 이보다 낮으면 "늘 조금씩 실패하는 곳"으로 보고, 닫힌 뒤에도 답을 남긴다. */
const CHRONIC_BELOW = 0.1;

/**
 * 더 나빠져 풀린 답과, 끝난 지 한 시간이 지난 장애의 답을 지운다. 부르는 쪽은 tick 뒤에 이것으로 저장한 답을 바꾼다.
 * 늘 조금씩 실패하는 곳의 답은 남긴다. 그런 문제는 며칠 만에도 다시 열리기 때문이다(9-3).
 * 큰 장애의 답을 남기면 다음 장애는 "두 배"가 될 수 없어 알림이 오지 않는다.
 */
export function keepAcks(acks: Acks, state: EngineState, now: number, world: Pick<World, "topology">): Acks {
  // An answer about something that was not judged yet still counts: after starting over with a new file nothing was read at first.
  const isOpenQuestion = (id: string): boolean => {
    const entry = state[id];
    if (entry) return entry.finding === null && entry.verdict !== "clear" && entry.verdict !== "not_applicable";
    const project = id.split("|")[1]!.split("@")[1];
    return !world.topology.groups.some((group) => project === undefined || group.id.endsWith(`@${project}`));
  };
  const isRecent = ({ finding }: EngineState[string]) => finding && (finding.status === "open" || now - seconds(finding.resolvedAt!) <= REOPEN_SEC);
  const going = new Set(Object.entries(state).filter(([, entry]) => isRecent(entry)).map(([id]) => ackKeyFor(acks, id)));
  const isChronic = ({ measure }: Acks[string]) => measure !== null && measure < CHRONIC_BELOW;
  const worse = Object.entries(state).filter(([, { finding }]) => finding?.status === "open" && finding.acknowledgedAt === null);
  const dropped = new Set(worse.map(([id]) => ackKeyFor(acks, id)));
  return Object.fromEntries(Object.entries(acks).filter(([id, ack]) => !dropped.has(id) && (going.has(id) || isChronic(ack) || isOpenQuestion(id))));
}

/** The times in a title are those of the start. A deploy that comes later did not cause what was there before it. */
function titleOf(context: RuleContext, { values, learning }: Judgement, previous: Finding | null): Message {
  const { rule } = context;
  const fresh = message(learning && rule.learningTitle ? rule.learningTitle : rule.title, context, values);
  // A problem that comes back has a deploy of its own.
  if (!previous || previous.status !== "open" || previous.title.key !== fresh.key) return fresh;
  const times = Object.fromEntries(Object.entries(previous.title.params ?? {}).filter(([, param]) => param.type === "time"));
  return Object.keys(times).length ? { ...fresh, params: { ...fresh.params, ...times } } : fresh;
}

function beganAt({ rule, now }: RuleContext, values: Values): string | null {
  const age = rule.began ? values[rule.began] : null;
  return typeof age === "number" ? iso(now - age) : null;
}

interface Opening { severity: Severity; previous: Finding | null; startedAt: number; reopened: number }

function build(context: RuleContext, judged: Judgement, { severity, previous, startedAt, reopened }: Opening): Finding {
  const { rule, world, target, now } = context;
  const { values } = judged;
  const start = previous ? seconds(previous.startedAt) : startedAt;
  return {
    id: stateKey(context),
    ruleId: rule.id,
    source: sourceOf(context),
    nature: rule.nature,
    severity,
    peakSeverity: previous && SEVERITY_RANK[previous.peakSeverity] > SEVERITY_RANK[severity] ? previous.peakSeverity : severity,
    confidence: rule.confidence,
    status: "open",
    targets: rule.highlight.flatMap((ref) => (ref === "self" ? [target] : targetsOf(world, ref.kind))),
    title: titleOf(context, judged, previous),
    recovery: null,
    impact: message(rule.impact, context, values),
    doubt: rule.confidence === "suspected" ? { key: `rule.${rule.id}.doubt` } : null,
    evidence: evidenceOf(context, values, previous?.evidence ?? null),
    docs: rule.docs,
    question: questionOf(context),
    relatedEventIds: relatedDeploys(context, start),
    startedAt: iso(start),
    beganAt: previous?.beganAt ?? beganAt(context, values),
    updatedAt: iso(now),
    resolvedAt: null,
    // 접어 둔 뒤 등급이 오르면 저절로 다시 나온다.
    foldedAt: previous && SEVERITY_RANK[severity] <= SEVERITY_RANK[previous.severity] ? previous.foldedAt : null,
    acknowledgedAt: acknowledgedAt(context.acks, stateKey(context), severity, measureOf(rule, values)),
    unconfirmedSince: null,
    reopened,
  };
}

// ── 시간에 따른 상태 ──────────────────────────────────────────

function closed(finding: Finding, status: "resolved" | "accepted", now: number, recovery: Message | null = null): Finding {
  return { ...finding, unconfirmedSince: null, status, recovery, updatedAt: iso(now), resolvedAt: iso(now) };
}

/** 제목의 짝이 되는 "끝났다"는 문장. 이름은 .title을 .resolved로 바꾼 것이고, 제목의 값을 그대로 쓴다. */
function recoveryOf({ title }: Finding): Message {
  return { ...title, key: title.key.replace(/\.title(_learning)?$/, ".resolved") };
}

/** 대상은 남아 있는데 모두 "의도했어요"라고 답해서 셀 것이 없어졌는가 */
function isAccepted(context: RuleContext): boolean {
  const def = context.rule.question && objectsDef(context.rule);
  return def ? (listedObjects(context, def)?.length ?? 0) > 0 : false;
}

/** 조건이 풀린 뒤에 성공한 요청을 봤는가. 못 본 분은 빼고 센다. 4xx는 성공이 아니다. 원래 4xx가 많은 서비스도 있어 4xx의 비율로 막지는 않고, 5xx보다는 많이 성공해야 한다. */
function sawSuccess(context: RuleContext, since: number): boolean {
  const sum = (metric: string) => readKnown(context.world, context.vocabulary, { metric, target: context.target }, since, context.now).sum;
  const serverErrors = sum("http.server_errors");
  const successes = sum("http.requests") - serverErrors - sum("http.client_errors");
  return successes >= SUCCESSES_TO_RECOVER && successes >= serverErrors;
}

/** 이번 판단에서 상태에 남길 것 */
const noted = (context: RuleContext, { verdict, reason, values }: Judgement) =>
  ({ verdict, reason, at: context.now, measure: measureOf(context.rule, values) });

function settle(context: RuleContext, entry: Entry | undefined, open: Finding | null, judged: Judgement): Entry {
  const { rule, now } = context;
  const { verdict, values } = judged;
  const clearSince = entry?.clearSince ?? now;
  // There is nothing to watch any more, so no value will come that could show an end. It closes without the claim that all is well.
  if (open && verdict === "not_applicable") return { ...noted(context, judged), pending: {}, clearSince, finding: closed(open, "resolved", now) };
  // Quiet is only what was read. After one good answer and then none at all, nobody knows whether it lasted.
  const hasLasted = rule.recoverSec === 0 || Math.min(now, seenUntil(context)) - clearSince >= rule.recoverSec;
  if (open && rule.recoveredBySuccess && !sawSuccess(context, clearSince)) {
    // 나아졌는지 확인할 요청이 오지 않는다. 오래 이어지면 "지금" 벌어진 일이라고도 말하지 않는다.
    const finding = now - clearSince >= rule.recoverSec ? unconfirmed(open, clearSince) : open;
    return { ...noted(context, judged), verdict: "insufficient", reason: "low_traffic", pending: {}, clearSince, finding };
  }
  const isDone = open !== null && hasLasted;
  const isAnswered = isDone && isAccepted(context);
  const isBetter = !rule.recoveredWhen || evaluate(rule.recoveredWhen, values) === true;
  const recovery = isDone && !isAnswered && isBetter ? recoveryOf(open) : null;
  const finding = isDone ? closed(open, isAnswered ? "accepted" : "resolved", now, recovery) : (entry?.finding ?? null);
  return { ...noted(context, judged), pending: {}, clearSince, finding };
}

/** 열린 문제를 확인하지 못한 때부터 적어 둔다. 확인하지 못한 채 이어지면 처음 적은 때를 지킨다. */
function unconfirmed(finding: Finding, since: number): Finding {
  return finding.status === "open" && finding.unconfirmedSince === null ? { ...finding, unconfirmedSince: iso(since) } : finding;
}

/** 오래 돌리지 않았으면(꺼짐, 절전) 열린 문제는 "앱이 꺼지기 전의 문제"가 되고, 이어진 시간은 처음부터 다시 센다(8-3). */
function resumed(entry: Entry | undefined, now: number): Entry | undefined {
  // A clock that was set back is a break too: what lies ahead of now has not lasted for any time.
  if (!entry || Math.abs(now - entry.at) <= PAUSED_SEC) return entry;
  return { ...entry, pending: {}, clearSince: null, finding: entry.finding && unconfirmed(entry.finding, entry.at) };
}

/** 접어 둔 문제가 해결됐다가 다시 생기면 편 채로 보인다(A-15). */
const unfolded = (finding: Finding | null): Finding | null => finding && { ...finding, foldedAt: null };

function advance(given: RuleContext, last: Entry | undefined): Entry {
  const before = last?.finding?.status === "open" ? (last.about ?? {}) : {};
  const context = { ...given, about: aboutOf(given, before) };
  const after = advanced(context, last);
  return after.finding?.status === "open" && Object.keys(context.about).length ? { ...after, about: context.about } : after;
}

function advanced(context: RuleContext, last: Entry | undefined): Entry {
  const { now } = context;
  const entry = resumed(last, now);
  const open = entry?.finding?.status === "open" ? entry.finding : null;
  const judged = judge(context, open !== null);
  const { verdict, hits } = judged;
  // 자료를 못 읽거나 요청이 끊겨 판단할 수 없으면 열린 문제를 닫지 않는다. 멈춘 것을 정상으로 돌아온 것처럼 보이지 않게 한다.
  // 못 본 시간은 이어진 시간으로도, 조용했던 시간으로도 세지 않는다.
  const isBlind = verdict === "unavailable" || verdict === "learning" || (verdict === "insufficient" && open !== null);
  if (isBlind) {
    // 요청이 적어서 모르는 것은 보고 있는 것이다. 읽지 못하는 것만 "확인하지 못함"으로 적는다.
    const finding = entry?.finding && verdict !== "insufficient" ? unconfirmed(entry.finding, entry.at) : (entry?.finding ?? null);
    return { ...noted(context, judged), pending: {}, clearSince: null, finding };
  }
  if (verdict !== "firing") return settle(context, entry, open, judged);

  const pending: Entry["pending"] = Object.fromEntries(hits.map(({ severity }) => [severity, entry?.pending[severity] ?? now]));
  const ready = hits.find((level) => now - pending[level.severity]! >= level.forSec);
  const severity = ready?.severity ?? open?.severity;
  const again = open ? null : recentlyClosed(entry, now);
  const reopened = (open ?? again)?.reopened ?? 0;
  const finding = severity
    ? build(context, judged, { severity, previous: open ?? unfolded(again), startedAt: pending[severity] ?? now, reopened: again ? reopened + 1 : reopened })
    : (entry?.finding ?? null);
  return { ...noted(context, judged), pending, clearSince: null, finding };
}

function contextsFor(input: EngineInput, rule: Rule, now: number, state: EngineState): RuleContext[] {
  return rule.scope.kinds.flatMap((kind) => targetsOf(input.world, kind).flatMap((target) => {
    const base: RuleContext = { ...input, rule, kind, target, group: null, now };
    const def = objectsDef(rule);
    if (!rule.groupBy || !def) return [base];
    const current = (objectsOf(base, def) ?? []).map((item) => item.groupKey);
    const prefix = `${rule.id}|${target}|`;
    const earlier = Object.keys(state).filter((key) => key.startsWith(prefix) && state[key]!.finding?.status === "open")
      .map((key) => key.slice(prefix.length));
    return [...new Set([...current, ...earlier])].map((group) => ({ ...base, group }));
  }));
}

/** 이번에 평가하지 않은 상태. 대상이 흐름도에서 사라졌으면 열린 문제를 닫고, 닫힌 문제는 하루 뒤 잊는다. */
function leftOver(state: EngineState, evaluated: Set<string>, now: number): EngineState {
  const kept = Object.entries(state).flatMap(([key, entry]): [string, Entry][] => {
    if (evaluated.has(key) || !entry.finding) return [];
    const isOpen = entry.finding.status === "open";
    const finding = isOpen ? closed(entry.finding, "resolved", now) : entry.finding;
    const isRecent = now - seconds(finding.resolvedAt!) <= KEEP_CLOSED_SEC;
    return isRecent ? [[key, { ...entry, verdict: "not_applicable", reason: "not_checked_yet", at: now, pending: {}, finding, about: {} }]] : [];
  });
  return Object.fromEntries(kept);
}

/** 이번에 문장을 새로 만들지 않은 열린 문제에도 답을 적는다. 나빠졌는지는 볼 수 없으므로 답을 지우지 않는다(9-3). */
function withAck(entry: Entry, id: string, acks: Acks | undefined): Entry {
  const { finding, verdict } = entry;
  if (!finding || finding.status !== "open" || verdict === "firing") return entry;
  return { ...entry, finding: { ...finding, acknowledgedAt: acks?.[id]?.at ?? null } };
}

/** judge-answers.ts listens here, so that the Rust engine can be given every step that any test plays. */
export const watching: { onTick?: (given: EngineInput, before: EngineState, now: number, after: EngineState) => void } = {};

/** 1분마다 한 번 부른다. 받은 상태를 고치지 않고 새 상태를 돌려준다. */
export function tick(given: EngineInput, state: EngineState, now: number): EngineState {
  const after = judged(given, state, now);
  watching.onTick?.(given, state, now, after);
  return after;
}

function judged(given: EngineInput, state: EngineState, now: number): EngineState {
  const input = { ...given, world: expireCoverage(given.world, now) };
  const contexts = input.rules.filter((rule) => !isOff(input, rule)).flatMap((rule) => contextsFor(input, rule, now, state));
  const evaluated = new Set(contexts.map(stateKey));
  return withLeads(input, state, {
    ...leftOver(state, evaluated, now),
    ...Object.fromEntries(contexts.map((context) => {
      const id = stateKey(context);
      const ack = ackFor(input, state, id);
      const acks = ack ? { [id]: ack } : {};
      return [id, withAck(advance({ ...context, acks }, state[id]), id, acks)];
    })),
  });
}

export const targetOf = (finding: Finding): string => finding.id.split("|")[1]!;

/** 규칙의 covers로 이어진 두 문제인가. 시간이 겹치는지는 따로 본다. */
function isLinked(input: EngineInput, cover: Finding, finding: Finding): boolean {
  const covers = input.rules.find((rule) => rule.id === cover.ruleId)?.covers ?? [];
  return covers.includes(finding.ruleId) && related(input.world, targetOf(cover), targetOf(finding));
}

/** 이번에 앞에 선 문제를 적어 둔다. 앞서 적은 것은 문제가 닫힐 때까지 지킨다. */
function withLeads(input: EngineInput, before: EngineState, state: EngineState): EngineState {
  const open = Object.values(state).flatMap(({ finding }) => (finding?.status === "open" ? [finding] : []));
  return Object.fromEntries(Object.entries(state).map(([id, entry]) => {
    const { finding } = entry;
    if (finding?.status !== "open") return [id, entry];
    const now = open.filter((other) => SEVERITY_RANK[finding.severity] > SEVERITY_RANK[other.severity] && isLinked(input, other, finding));
    const ledOver = [...new Set([...(before[id]?.ledOver ?? []), ...now.map((other) => other.id)])].sort(byText);
    return [id, ledOver.length ? { ...entry, ledOver } : entry];
  }));
}

/** 접어 둘 수 있는가(A-15): 미리 챙길 일이고, 위험이 아니고, 의도를 묻는 문제(A-14의 답을 쓴다)가 아니다. */
export function canFold({ status, nature, severity, question }: Finding): boolean {
  return status === "open" && nature === "preventive" && severity !== "critical" && question === null;
}

/** 문제를 접어 두거나 다시 꺼낸다. 받은 상태를 고치지 않고 새 상태를 돌려준다. */
export function fold(state: EngineState, findingId: string, isFolded: boolean, now: number): EngineState {
  const entry = state[findingId];
  if (!entry?.finding || !canFold(entry.finding)) throw new Error(`접어 둘 수 없는 문제: ${findingId}`);
  return { ...state, [findingId]: { ...entry, finding: { ...entry.finding, foldedAt: isFolded ? iso(now) : null } } };
}

function urgency(finding: Finding): number[] {
  return [
    finding.status === "open" ? 0 : 1,
    -SEVERITY_RANK[finding.severity],
    finding.nature === "incident" ? 0 : 1,
    finding.source === "A-6" ? 1 : 0, // First what happens to the service, then what our own keys keep us from seeing.
    finding.source.startsWith("PC-") ? 0 : 1, // 여러 신호를 묶은 점검을 낱개 항목보다 먼저 보여 준다.
  ];
}

function byUrgency(a: Finding, b: Finding): number {
  const [left, right] = [urgency(a), urgency(b)];
  const at = left.findIndex((value, i) => value !== right[i]);
  return at >= 0 ? left[at]! - right[at]! : seconds(b.startedAt) - seconds(a.startedAt) || byText(a.id, b.id);
}

const valuesOf = (input: EngineInput, finding: Finding) => Object.values(input.rules.find((rule) => rule.id === finding.ruleId)?.values ?? {});

/** 요청을 긴 구간으로 세는 규칙인가. 에러가 끝난 뒤에도 한동안 참이다. */
const countsLong = (input: EngineInput, finding: Finding): boolean =>
  valuesOf(input, finding).some((value) => "metric" in value && value.metric.startsWith("http.") && value.windowSec > LAGGING_SEC);

const missesIn = (input: EngineInput, finding: Finding) => valuesOf(input, finding).flatMap((value) => ("metric" in value && value.agg === "misses" ? [value] : []));

/** Did one of the checks this problem counts fail after this time? */
function missedSince(input: EngineInput, state: EngineState, finding: Finding, since: number): boolean {
  const { at } = state[finding.id]!;
  const target = finding.id.split("|")[1]!;
  return missesIn(input, finding).some(({ metric, windowSec }) =>
    Number(readMetric(input.world, input.vocabulary, { metric, target }, { agg: "misses", windowSec, offsetSec: 0, now: at, minKnown: 0, split: { at: since, side: "after" } }) ?? 0) > 0);
}

/** 덮던 문제가 닫힌 뒤에도 이 문제가 정말 이어지고 있는가. 요청을 길게 세는 규칙은 첫 문장과 같은 기준으로 지금 실패하는지 따로 보고, 하루에 몇 번 읽는 목록은 지난 일로 본다. */
function isStillHappening(input: EngineInput, state: EngineState, finding: Finding): boolean {
  const { verdict, at } = state[finding.id]!;
  if (finding.status !== "open" || verdict !== "firing" || valuesOf(input, finding).some((value) => "objects" in value)) return false;
  return !countsLong(input, finding) || isFailingNow({ ...input, now: at }, finding.id.split("|")[1]!);
}

/** 덮던 문제가 닫힌 뒤에도 계속 숨길까. 30분까지이고, 덮인 동안 시작해 이미 끝난 에러를 길게 세고 있을 뿐이면 그 뒤에도 숨긴다. */
function staysCovered(input: EngineInput, state: EngineState, finding: Finding, coverEnd: number): boolean {
  // The checks of an outage are counted for ten minutes. Only one that failed after it ended is news.
  if (finding.status === "open" && missesIn(input, finding).length && !missedSince(input, state, finding, coverEnd)) return true;
  if (isStillHappening(input, state, finding)) return false;
  const isLeftover = finding.status === "open" && countsLong(input, finding) && seconds(finding.startedAt) <= coverEnd;
  return isLeftover || seconds(finding.updatedAt) - coverEnd <= COVER_AFTER_SEC;
}

/**
 * 덮이는 문제가 덮는 문제보다 심한가. 둘 다 열려 있을 때만 견준다.
 * 한 번 더 심했으면 같은 등급으로 내려와도 앞자리를 지킨다. 등급이 오르내릴 때마다 같은 고장의 이름이 바뀌지 않게 한다.
 */
function leads(state: EngineState, finding: Finding, cover: Finding): boolean {
  if (finding.status !== "open" || cover.status !== "open") return false;
  const rank = ({ severity }: Finding) => SEVERITY_RANK[severity];
  return rank(finding) > rank(cover) || (rank(finding) === rank(cover) && state[finding.id]?.ledOver?.includes(cover.id) === true);
}

/** 같은 원인을 두 번 보여 주지 않도록 covers에 적힌 규칙을 빼고, 급한 순서로 늘어놓는다. 덮이는 쪽이 더 심하면 거꾸로 덮던 쪽을 뺀다. */
export function visibleFindings(input: EngineInput, state: EngineState): Finding[] {
  const all = Object.values(state).flatMap((entry) => (entry.finding ? [entry.finding] : []));
  // 두 문제가 이어진 시간이 겹칠 때만 덮는다. 덮던 문제가 막 닫혔을 때 같은 에러가 다른 이름으로 다시 튀어나오지 않게 30분을 더 본다.
  const overlaps = (other: Finding, finding: Finding) =>
    seconds(finding.updatedAt) >= seconds(other.startedAt)
    && (other.resolvedAt === null || staysCovered(input, state, finding, seconds(other.resolvedAt)));
  const covers = (other: Finding, finding: Finding) => isLinked(input, other, finding) && overlaps(other, finding);
  // 접어 두었거나 지금 확인하지 못하는 문제는 다른 문제를 숨기지 않는다. 숨기면 새로 생긴 문제가 아무 데도 보이지 않는다.
  // 다만 덮인 쪽도 확인하지 못하거나 이미 끝난 에러를 길게 세고 있을 뿐이면 같은 일이라 그대로 숨긴다.
  const canHide = (other: Finding, finding: Finding) =>
    other.unconfirmedSince === null || finding.unconfirmedSince !== null || !isStillHappening(input, state, finding);
  const isCovered = (finding: Finding) => all.some((other) =>
    other.foldedAt === null && ((covers(other, finding) && canHide(other, finding) && !leads(state, finding, other)) || (other.unconfirmedSince === null && covers(finding, other) && leads(state, other, finding))));
  return all.filter((finding) => !isCovered(finding)).sort(byUrgency);
}
