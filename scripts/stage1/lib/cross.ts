// 파일 사이의 이름과 약속이 맞는지 본다. 한 파일만 보는 형식 검사(json-schema.ts)로는 잡히지 않는 것들이다.

import {
  CAPABILITIES, CHECK_IDS, CONFIDENCES, ITEM_IDS, NATURES, READINGS, SEVERITIES, STATUS_REASONS, VERDICTS, type Message,
} from "../../../docs/stage1/contracts/common.ts";
import { GLOBAL_COMMANDS } from "../../../docs/stage1/contracts/ipc.ts";
import type { Collector } from "../../../docs/stage1/contracts/collectors.ts";
import type { Budgets } from "../../../docs/stage1/contracts/registry.ts";
import { EVENT_KINDS, NODE_KINDS } from "../../../docs/stage1/contracts/ingest.ts";
import type { Condition, MessageDef, ParamDef, Rule, TargetKind, TargetRef, ValueDef } from "../../../docs/stage1/contracts/rules.ts";
import { ANSWERS, HEALTHS } from "../../../docs/stage1/contracts/screen.ts";
import { windowOf } from "./engine.ts";
import { usedBy } from "./conditions.ts";
import { placeholders } from "./format.ts";
import type { Design } from "./load.ts";
import { STALE_FLOOR_SEC, STALE_STEPS } from "./world.ts";

const HOST_AUTH: Record<string, string> = { supabase_api: "supabase_token", vercel_api: "vercel_token", supabase_status: "none", vercel_status: "none", own_site: "none" };
/** 앱이 스스로 만드는 값. 공급자에게 묻지 않으므로 수집 정의가 없다. token.days_left는 connection.expires_ms로 셈한다. */
const MADE_BY_APP = ["monitor.gap", "token.days_left", "place.first_seen", "place.gone"];
/** 자리만 만들어 둔 사건(10-10). v0.2에 수집을 만들면 여기서 뺀다. */
const RESERVED_EVENTS = ["database.schema_changed", "settings.changed"];
const FORBIDDEN_PATHS = /secret|api-keys|\/env\b|service_role|privileged/i;

function repeated(names: string[], what: string): string[] {
  return names.filter((name, i) => names.indexOf(name) !== i).map((name) => `${what} ${name}이(가) 두 번 나온다`);
}

// ── 번역 ─────────────────────────────────────────────────

export function checkTexts({ texts: { ko, en }, registry }: Design): string[] {
  const keys = [...new Set([...Object.keys(ko), ...Object.keys(en)])];
  const required = [
    ...[...NODE_KINDS, "group.vercel", "group.supabase"].map((kind) => `node.${kind}`),
    ...NODE_KINDS.map((kind) => `node_hint.${kind}`), ...[...ITEM_IDS, ...CHECK_IDS, "A-6", "A-11"].map((id) => `item.${id}`),
    ...CAPABILITIES.map((one) => `capability.${one}`), ...READINGS.map((one) => `reading.${one}`), ...VERDICTS.map((one) => `verdict.${one}`),
    ...SEVERITIES.map((one) => `severity.${one}`), ...CONFIDENCES.map((one) => `confidence.${one}`), ...NATURES.map((one) => `nature.${one}`),
    ...HEALTHS.map((one) => `health.${one}`), ...STATUS_REASONS.map((one) => `reason.${one}`), ...ANSWERS.map((one) => `answer.${one}`),
    ...EVENT_KINDS.map((one) => `event.${one}`), "event.place.added", "event.finding.closed", "event.finding.resolved", "event.finding.worse",
    ...registry.blindSpots.map((one) => `blind.${one.id}`),
  ];
  const closings = Object.keys(ko).filter((key) => /^(rule|advisor)\..+\.title$/.test(key)).map((key) => key.replace(/\.title$/, ".resolved"));
  const missing = [...required, ...closings].filter((key) => !(key in ko)).map((key) => `locales: 꼭 있어야 하는 키 ${key}이(가) 없다`);
  return missing.concat(keys.flatMap((key) => {
    if (!(key in ko) || !(key in en)) return [`locales: ${key}이(가) 한 언어에만 있다`];
    const [left, right] = [placeholders(ko[key]!).join(), placeholders(en[key]!).join()];
    return left === right ? [] : [`locales: ${key}의 자리가 다르다 (ko: ${left || "없음"}, en: ${right || "없음"})`];
  }));
}

export function checkMessage(message: Message, design: Design, at: string): string[] {
  return checkKey(message.key, Object.keys(message.params ?? {}), design, at);
}

function checkKey(key: string, given: string[], { texts: { ko } }: Design, at: string): string[] {
  const text = ko[key];
  if (text === undefined) return [`${at}: 번역이 없는 키 ${key}`];
  return placeholders(text).filter((name) => !given.includes(name)).map((name) => `${at}: ${key}에 넣을 {${name}} 값이 없다`);
}

// ── 수집 정의 ──────────────────────────────────────────────

function outputNames(collector: Collector): string[] {
  const { metrics = [], facts = [], events = [], objects = [] } = collector.outputs;
  return [...metrics, ...facts, ...events, ...objects];
}

/** Asked with a token, these can answer 404: the project is gone, or the token may not see it. */
const checkNotFound = ({ id, auth, onStatus }: Collector): string[] =>
  auth === "none" || onStatus?.["404"] ? [] : [`collectors ${id}: 404의 뜻이 onStatus에 없다`];

/** One of the two places a minute belongs to the look whether the internet works. */
const CONTROL = { id: "probe.control", budget: "status_pages", places: 1 };

/** How often this route may be asked in one minute, with what its share may borrow from the look back in time. */
export function placesFor({ id, budget: name, schedule }: Collector, budgets: Budgets): number {
  const budget = budgets.budgets.find((one) => one.name === name);
  if (!budget) return 0;
  if (name === CONTROL.budget) return id === CONTROL.id ? CONTROL.places : budget.capPerMin - CONTROL.places;
  if (!budget.shares) return budget.capPerMin;
  const { pulse = 0, detail = 0, demand = 0, backfill = 0 } = budget.shares;
  return schedule.phase === "demand" ? demand : Math.min(pulse, detail) + backfill;
}

const checkTries = (collector: Collector, budgets: Budgets): string[] =>
  collector.tries <= placesFor(collector, budgets) ? [] : [`collectors ${collector.id}: 한 번 읽는 데 ${collector.tries}번 묻는데 1분에 ${placesFor(collector, budgets)}번만 물을 수 있다`];

function checkRequest(collector: Collector): string[] {
  const { request, auth, id } = collector;
  const errors = HOST_AUTH[request.host] === auth ? [] : [`collectors ${id}: ${request.host}에는 ${auth} 토큰을 보낼 수 없다`];
  if (!("path" in request)) return errors;
  if (!request.path.startsWith("/") || request.path.includes("..") || request.path.includes("//")) errors.push(`collectors ${id}: 경로 모양이 이상하다`);
  if (FORBIDDEN_PATHS.test(request.path)) errors.push(`collectors ${id}: 비밀 값을 돌려줄 수 있는 경로`);
  return errors;
}

/** 다음 값이 오기 전에 앞의 값이 "모름"이 되면 화면이 깜박인다(7-5). 주기로 부르는 수집은 모름의 기준보다 자주 불러야 한다. */
function checkInterval({ id, schedule, stepSec = 60, timeoutSec, outputs }: Collector): string[] {
  const slowest = Math.max(schedule.visibleSec ?? 0, schedule.hiddenSec ?? 0);
  // 하루 몇 번 읽는 게이지는 규칙이 windowSec으로 언제까지 믿을지 정한다(checkLastReads).
  if (!outputs.metrics?.length || slowest >= SLOW_READ_SEC) return [];
  const staleAfter = Math.max(STALE_FLOOR_SEC, STALE_STEPS * stepSec);
  return slowest + timeoutSec < staleAfter ? [] : [`collectors ${id}: ${slowest}초마다 읽는데 ${staleAfter}초면 모름이 된다`];
}
const SLOW_READ_SEC = 6 * 3600;

export function checkCollectors({ collectors, vocabulary, budgets }: Design): string[] {
  const { metrics, facts, objectSets } = vocabulary;
  const names = [...metrics, ...facts, ...objectSets].map((entry) => entry.name);
  const produced = new Set(collectors.flatMap(outputNames));
  const known = new Set<string>([...names, ...EVENT_KINDS]);
  const errors = [...repeated(collectors.map((one) => one.id), "수집 정의"), ...repeated(names, "이름")];
  errors.push(...collectors.flatMap(checkRequest));
  errors.push(...collectors.flatMap((one) => outputNames(one).filter((name) => !known.has(name)).map((name) => `collectors ${one.id}: 등록되지 않은 이름 ${name}`)));
  errors.push(...collectors.flatMap(({ id, schedule }) => (schedule.soonerWhen && !metrics.some((one) => one.name === schedule.soonerWhen!.metric) ? [`collectors ${id}: 등록되지 않은 이름 ${schedule.soonerWhen.metric}`] : [])));
  errors.push(...names.filter((name) => !produced.has(name) && !MADE_BY_APP.includes(name)).map((name) => `vocabulary ${name}: 만들어 내는 수집 정의가 없다`));
  errors.push(...EVENT_KINDS.filter((kind) => !produced.has(kind) && ![...MADE_BY_APP, ...RESERVED_EVENTS].includes(kind)).map((kind) => `event ${kind}: 만들어 내는 수집 정의가 없다`));
  errors.push(...collectors.flatMap((one) => [...checkInterval(one), ...checkNotFound(one), ...checkTries(one, budgets)]));
  return errors.concat(budgets.budgets.flatMap((budget) => {
    const mine = collectors.filter((one) => one.budget === budget.name);
    if (!mine.length) return [`budgets ${budget.name}: 쓰는 수집 정의가 없다`];
    const load = Math.max(...(["visibleSec", "hiddenSec"] as const).map((when) =>
      mine.reduce((sum, one) => sum + (one.schedule[when] ? 60 / one.schedule[when]! : 0), 0)));
    const shares = Object.values(budget.shares ?? {}).reduce((a, b) => a + b, 0);
    return [
      ...(load > budget.capPerMin ? [`budgets ${budget.name}: 평소 분당 ${load.toFixed(1)}회로 상한 ${budget.capPerMin}회를 넘는다`] : []),
      ...(budget.limitPerMin !== null && budget.capPerMin > budget.limitPerMin ? [`budgets ${budget.name}: 상한이 공급자 한도보다 크다`] : []),
      ...(shares > budget.capPerMin ? [`budgets ${budget.name}: 몫의 합이 상한보다 크다`] : []),
    ];
  })).concat(collectors.filter((one) => !budgets.budgets.some((budget) => budget.name === one.budget)).map((one) => `collectors ${one.id}: 없는 예산 ${one.budget}`));
}

// ── 규칙 ─────────────────────────────────────────────────

function namesIn(condition: Condition): string[] {
  if ("all" in condition) return condition.all.flatMap(namesIn);
  if ("any" in condition) return condition.any.flatMap(namesIn);
  if ("not" in condition) return namesIn(condition.not);
  if (Object.keys(condition).length < 2) throw new Error(`비교할 것이 없는 조건: ${condition.value}`);
  return [condition.value];
}

/** 규칙이 읽는 외부 이름(지표, 사실, 이벤트, 목록) */
export function sourceNames(def: ValueDef): string[] {
  if ("metric" in def) return [def.metric];
  if ("shareBefore" in def) return def.shareBefore;
  if ("fact" in def) return [def.fact];
  if ("event" in def) return [def.event];
  return "objects" in def ? [def.objects] : [];
}

function kindsOf(rule: Rule, on: TargetRef | undefined): TargetKind[] {
  return !on || on === "self" ? rule.scope.kinds : [on.kind];
}

const checkSource = (rule: Rule, name: string, def: ValueDef, design: Design): string[] =>
  sourceNames(def).flatMap((source) => checkOneSource(rule, name, { def, source }, design));

function checkOneSource(rule: Rule, name: string, { def, source }: { def: ValueDef; source: string }, { vocabulary, collectors }: Design): string[] {
  const at = `rules ${rule.id}.${name}`;
  const makers = collectors.filter((one) => outputNames(one).includes(source));
  if (MADE_BY_APP.includes(source)) return [];
  if (!makers.length) return [`${at}: ${source}을(를) 만드는 수집 정의가 없다`];
  const needed = new Set<string>([...rule.requires, ...(rule.alsoReads ?? []), ...(typeof rule.source === "string" ? [rule.source] : Object.values(rule.source))]);
  const linked = makers.some((one) => one.items.some((item) => needed.has(item)) || (one.features ?? []).some((feature) => needed.has(feature) || feature === "C-7" || feature === "A-11"));
  const errors = linked ? [] : [`${at}: ${source}을(를) 모으는 항목(${makers.flatMap((one) => one.items).join(", ")})이 source나 requires에 없다`];
  const entry = [...vocabulary.metrics, ...vocabulary.facts, ...vocabulary.objectSets].find((item) => item.name === source);
  if (!entry || "event" in def) return errors;
  if (!entry.uses.includes("rule")) errors.push(`${at}: vocabulary의 uses에 rule이 없다`);
  const wrong = kindsOf(rule, "on" in def ? def.on : undefined).filter((kind) => !(entry.on as string[]).includes(kind));
  errors.push(...wrong.map((kind) => `${at}: ${source}은(는) ${kind}에 없는 값이다`));
  const dims = "metric" in def || "shareBefore" in def ? Object.keys(def.dims ?? {}) : [];
  return errors.concat(dims.filter((dim) => !vocabulary.metrics.some((one) => one.name === source && one.dims.includes(dim))).map((dim) => `${at}: 등록되지 않은 꼬리표 ${dim}`));
}

/** 이 값이 쓰는, 앞에서 정해 둔 값의 이름 */
/** 근거의 비율과 건수는 몇 분 동안의 값인지 함께 나와야 한다(10-7). 마지막 값(last)과 목록의 개수는 한순간의 값이다. */
function checkWindows(rule: Rule): string[] {
  const isMoment = (name: string): boolean => {
    const def = rule.values[name]!;
    if ("metric" in def) return def.agg === "last";
    return "objects" in def || "fact" in def || "coverage" in def || "event" in def || (usedBy(def).length > 0 && usedBy(def).every(isMoment));
  };
  return rule.evidence.flatMap((one) => [one.value, ...(one.compare ? [one.compare.value] : [])])
    .filter((value) => ["count", "percent", "ms"].includes(value.type) && String(value.value).startsWith("$"))
    .filter((value) => windowOf(rule, value) === null && !isMoment(String(value.value).slice(1)))
    .map((value) => `rules ${rule.id}: 근거 ${value.value}이(가) 몇 분 동안의 값인지 알 수 없다`);
}

/** 하루 한 번 읽는 값을 한 시간만 믿으면 거의 늘 모름이 된다. 믿는 시간은 읽는 간격의 두 배보다 길어야 한다. */
function checkLastReads(rule: Rule, { collectors }: Design): string[] {
  return Object.entries(rule.values).flatMap(([name, def]) => {
    if (!("metric" in def) || def.agg !== "last") return [];
    const slowest = Math.max(0, ...collectors.filter((one) => one.outputs.metrics?.includes(def.metric)).map((one) => Math.max(one.schedule.visibleSec ?? 0, one.schedule.hiddenSec ?? 0)));
    return def.windowSec >= 2 * slowest ? [] : [`rules ${rule.id}.${name}: ${slowest}초마다 읽는 값을 ${def.windowSec}초만 믿는다`];
  });
}

function checkReferences(rule: Rule): string[] {
  const names = Object.keys(rule.values);
  const uses: [string, string][] = Object.entries(rule.values).flatMap(([name, def], i): [string, string][] => {
    const earlier = usedBy(def);
    return earlier.filter((one) => !names.slice(0, i).includes(one)).map((one) => [`values.${name}`, one]);
  });
  const conditions = [rule.appliesWhen, rule.minimum, rule.holdWhen, rule.recoveredWhen, ...[...rule.levels, ...(rule.learningLevels ?? [])].map((level) => level.when)].filter((one) => one !== undefined);
  const params: ParamDef[] = [
    ...rule.evidence.flatMap((one) => [one.value, ...(one.compare ? [one.compare.value] : [])]),
    ...Object.values(rule.title.params ?? {}), ...Object.values(rule.learningTitle?.params ?? {}), ...Object.values(rule.impact.params ?? {}),
    ...(rule.began ? [{ type: "duration" as const, value: `$${rule.began}` }] : []),
  ];
  const extra = rule.worseBy && !names.includes(rule.worseBy) ? [`rules ${rule.id}: worseBy에 없는 값 ${rule.worseBy}`] : [];
  const inParams = params.map((one) => String(one.value)).filter((value) => value.startsWith("$") && value !== "$self").map((value) => value.slice(1));
  const missing = [...conditions.flatMap(namesIn), ...inParams].filter((name) => !names.includes(name));
  const errors = [...extra, ...uses.map(([at, name]) => `rules ${rule.id} ${at}: 앞에서 정하지 않은 값 ${name}`), ...missing.map((name) => `rules ${rule.id}: 없는 값 ${name}`)];
  if (Boolean(rule.appliesWhen) !== Boolean(rule.notApplicableReason)) errors.push(`rules ${rule.id}: appliesWhen과 notApplicableReason은 함께 쓴다`);
  if (rule.question && !rule.groupBy) errors.push(`rules ${rule.id}: question은 목록 규칙에만 쓴다`);
  return errors;
}

function checkRuleTexts(rule: Rule, design: Design): string[] {
  const { ko } = design.texts;
  // 끝났을 때는 제목의 짝(.resolved)을 쓴다. 제목에 넘기는 값만 쓸 수 있다.
  const toResolved = (key: string) => key.replace(/\.title$/, ".resolved");
  const recovery: MessageDef = { ...rule.title, key: toResolved(rule.title.key), ...(rule.title.fallbackKey ? { fallbackKey: toResolved(rule.title.fallbackKey) } : {}) };
  const doubt: MessageDef[] = rule.confidence === "suspected" ? [{ key: `rule.${rule.id}.doubt` }] : [];
  const defs: MessageDef[] = [...doubt, rule.title, ...(rule.learningTitle ? [rule.learningTitle] : []), recovery, rule.impact, ...rule.evidence.flatMap((one) => [one.label, ...(one.compare ? [one.compare.label] : [])]), ...(rule.question ? [rule.question.prompt] : [])];
  const at = `rules ${rule.id}`;
  const errors = defs.flatMap((def) => {
    const given = Object.keys(def.params ?? {});
    if (!def.key.includes("{group}")) return checkKey(def.key, given, design, at);
    const [head, tail] = def.key.split("{group}") as [string, string];
    const keys = Object.keys(ko).filter((key) => key.startsWith(head) && key.endsWith(tail));
    return [...(def.fallbackKey ? checkKey(def.fallbackKey, given, design, at) : [`${at}: fallbackKey가 없다`]), ...keys.flatMap((key) => checkKey(key, given, design, at))];
  });
  const terms = rule.evidence.map((one) => one.value).filter((value) => value.type === "term" && !String(value.value).startsWith("$"));
  return [...errors, ...rule.docs.flatMap((doc) => checkKey(doc.labelKey, [], design, at)), ...terms.flatMap((term) => checkKey(`term.${term.value}`, [], design, at))];
}

export function checkRules(design: Design): string[] {
  const ids = design.rules.map((rule) => rule.id);
  const { metrics, facts, objectSets } = design.vocabulary;
  const read = new Set(design.rules.flatMap((rule) => Object.values(rule.values).flatMap(sourceNames)));
  const unused = [...metrics, ...facts, ...objectSets].filter((one) => one.uses.includes("rule") && !read.has(one.name));
  const decided = design.rules.flatMap((rule) => rule.decides ?? []);
  return [...repeated(ids, "규칙"), ...repeated(decided, "decides"), ...unused.map((one) => `vocabulary ${one.name}: uses에 rule이 있지만 읽는 규칙이 없다`)].concat(design.rules.flatMap((rule) => [
    ...Object.entries(rule.values).flatMap(([name, def]) => checkSource(rule, name, def, design)),
    ...checkReferences(rule), ...checkWindows(rule), ...checkLastReads(rule, design), ...checkRuleTexts(rule, design),
    ...(rule.decides ?? []).filter((kind) => !rule.scope.kinds.includes(kind)).map((kind) => `rules ${rule.id}: decides에 보지 않는 종류 ${kind}`),
    ...(rule.covers ?? []).filter((id) => !ids.includes(id)).map((id) => `rules ${rule.id}: covers에 없는 규칙 ${id}`),
    ...(typeof rule.source === "string" ? [] : rule.scope.kinds.filter((kind) => !(rule.source as Record<string, string>)[kind]).map((kind) => `rules ${rule.id}: ${kind}의 source가 없다`)),
  ]));
}

// ── 감시 항목과 점검 ──────────────────────────────────────────

/** These say what kind of project it is. They only decide whether a rule applies. */
const ONLY_KNOWN = ["supabase.plan", "supabase.has_edge_functions", "vercel.has_functions"];

/**
 * Who decides whether an item was read? A metric runs out by itself. A fact, a list or an event stays as it was,
 * so the collector that sends it has to be one of those that decide, or the old answer would go on looking like a new one.
 */
function checkReadBy({ registry, collectors, rules }: Design): string[] {
  return registry.items.flatMap(({ id, readBy }) => {
    const deciding = collectors.filter((one) => readBy.includes(one.id));
    const lasting = rules.filter((rule) => rule.source === id).flatMap((rule) => Object.values(rule.values))
      .flatMap((value) => ("fact" in value ? [value.fact] : "objects" in value ? [value.objects] : "event" in value ? [value.event] : []))
      .filter((name) => !ONLY_KNOWN.includes(name));
    const sends = (name: string) => deciding.some(({ outputs: { facts = [], objects = [], events = [] } }) => [...facts, ...objects, ...events].some((one) => one === name));
    return [
      ...(readBy.length ? [] : [`registry ${id}: no collector decides`]),
      ...readBy.filter((one) => !collectors.some((collector) => collector.id === one && collector.items.includes(id))).map((one) => `registry ${id}: ${one} does not serve it`),
      ...[...new Set(lasting)].filter((name) => !sends(name)).map((name) => `registry ${id}: ${name} would stay after its collector failed`),
    ];
  });
}

export function checkRegistry(design: Design): string[] {
  const { registry, vocabulary, texts: { ko } } = design;
  const same = (given: string[], wanted: readonly string[], what: string) =>
    given.toSorted().join() === wanted.toSorted().join() ? [] : [`registry: ${what} 목록이 common.ts와 다르다`];
  const names = new Set([...vocabulary.metrics, ...vocabulary.facts, ...vocabulary.objectSets].filter((one) => one.uses.some((use) => use !== "rule")).map((one) => one.name));
  const shown = new Set(registry.items.flatMap((item) => item.card));
  // 카드의 칸(추세, 글자, 목록)은 이름으로 정해지고, 칸마다 이름표가 있어야 보인다(10-8).
  const labels = [...vocabulary.metrics.map((one) => [one.name, `metric.${one.name}`]), ...vocabulary.facts.map((one) => [one.name, `fact.${one.name}`]), ...vocabulary.objectSets.map((one) => [one.name, `set.${one.name}`])];
  const inCards = [...vocabulary.metrics, ...vocabulary.facts, ...vocabulary.objectSets].filter((one) => one.uses.includes("card")).map((one) => one.name);
  return [
    ...checkReadBy(design),
    ...same(registry.items.map((item) => item.id), ITEM_IDS, "감시 항목"), ...same(registry.checks.map((item) => item.id), CHECK_IDS, "점검"),
    ...repeated(registry.items.flatMap((item) => item.mainFor), "대표 항목 대상"),
    ...registry.items.flatMap((item) => item.card.filter((name) => !names.has(name)).map((name) => `registry ${item.id}: 화면에 쓰지 않는 이름 ${name}`)),
    ...labels.filter(([name, key]) => shown.has(name!) && !(key! in ko)).map(([name]) => `registry ${name}: 카드에 보일 이름표가 없다`),
    ...inCards.filter((name) => !shown.has(name)).map((name) => `vocabulary ${name}: uses에 card가 있지만 어느 항목의 카드에도 없다`),
  ];
}

// ── 화면과 Rust 사이의 명령 ────────────────────────────────────

/** 서비스에 딸린 명령마다 서비스를 가리키는 칸이 있는가(10-2). source는 ipc.ts의 글이다. */
export function checkCommands(source: string): string[] {
  const body = source.split("export interface Commands")[1] ?? "";
  const commands = [...body.matchAll(/^  ([a-z_]+): Command<([\s\S]*?)>;$/gm)].map((match) => ({ name: match[1]!, args: match[2]! }));
  const known: readonly string[] = GLOBAL_COMMANDS;
  if (!commands.length) return ["ipc: 명령을 하나도 찾지 못했다"];
  return [
    ...commands.filter(({ name, args }) => !known.includes(name) && !/serviceId: string|FindingRef/.test(args)).map(({ name }) => `ipc ${name}: 어느 서비스의 것인지 가리키는 칸이 없다`),
    ...known.filter((name) => !commands.some((one) => one.name === name)).map((name) => `ipc: GLOBAL_COMMANDS에 없는 명령 ${name}`),
  ];
}
