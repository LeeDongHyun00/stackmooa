// 홈 화면에 보일 것(한 문장, 흐름, 노드 상태)을 만드는 기준 구현. 뜻은 docs/stage1/02-data-format.md 6장에 있다.

import type { Message, Severity } from "../../../docs/stage1/contracts/common.ts";
import type { FlowEdge, FlowNode } from "../../../docs/stage1/contracts/ingest.ts";
import type { ItemRegistry } from "../../../docs/stage1/contracts/registry.ts";
import type { Aggregation } from "../../../docs/stage1/contracts/rules.ts";
import type { Rule } from "../../../docs/stage1/contracts/rules.ts";
import type { EdgeFlow, Finding, Headline, Health, TargetState } from "../../../docs/stage1/contracts/screen.ts";
import { evaluate, readValues, type RuleContext } from "./conditions.ts";
import { SEVERITY_RANK, targetOf, type EngineInput, type EngineState } from "./engine.ts";
import { failingEdge, isFailingNow, isOffline, LONG_SEC, looksBad, mayStillFail, probeTrouble, seen, type Seen } from "./seen.ts";
import { lastHour, partlyUnread } from "./unread.ts";
import { isFailing, judgeTarget, unreadable, type Judged } from "./verdict.ts";
import { expireCoverage, nearest, readEvents, readMetric, targetsOf } from "./world.ts";

const HOUR = 3600;
const FLOW_WINDOW_SEC = 300;
const DEPLOY_NEWS_SEC = 600;
const FEW_REQUESTS = 100;
const SITE_OPEN_SEC = 300;
/** The only definition of "slow". Its limits stand in the rule file. */
const SLOW_RULE = "sb-4.slow";

export interface HomeInput extends EngineInput {
  registry: ItemRegistry;
  now: number;
  /** 첫 화면에 필요한 수집이 아직 모두 답하지 않았다. */
  starting?: boolean;
  /** 앱이 꺼져 있던 시간과 되짚은 결과. 사용자가 확인하면 사라진다(D-4, 1-6). */
  offGap?: { sec: number; /** 그동안 생겼다 끝난 문제 수 */ found: number; /** 되짚지 못한 대상 수 */ unseen: number };
}

function metric(input: HomeInput, name: string, target: string, agg: Aggregation, windowSec: number): number | null {
  const value = readMetric(input.world, input.vocabulary, { metric: name, target }, { agg, windowSec, offsetSec: 0, now: input.now });
  return typeof value === "number" ? value : null;
}

// ── 연결선 ────────────────────────────────────────────────

/** 연결선 자체의 값이 없으면 어느 노드의 요청 수를 빌려 올지 정한다. */
function borrowed(input: HomeInput, edge: FlowEdge): { target: string; basis: "measured" | "estimated" } | null {
  const kind = input.world.topology.nodes.find((node) => node.id === edge.to)?.kind;
  if (kind === "vercel.functions") return { target: edge.to, basis: "measured" };
  if (kind === "supabase.database") return { target: edge.from, basis: "estimated" };
  const functions = nearest(input.world, edge.to, targetsOf(input.world, "vercel.functions"))[0];
  return kind === "vercel.site" && functions ? { target: functions, basis: "estimated" } : null;
}

/**
 * A road is slow only while the place at its end has that problem open, and its answers are still slow by the limits that keep the problem open.
 * So the map never says "slow" without a sentence that says it too.
 */
function isSlow(input: HomeInput, target: string, states: TargetState[]): boolean {
  const rule = input.rules.find((one) => one.id === SLOW_RULE);
  const kind = input.world.topology.nodes.find((one) => one.id === target)?.kind;
  const isTold = states.some((state) => state.target === target && state.findingIds.includes(`${SLOW_RULE}|${target}`));
  if (!rule || !kind || !isTold) return false;
  // The same limits, but over the minutes the road shows. Otherwise it would stay slow beside a response time that is fine again.
  const now = Object.fromEntries(Object.entries(rule.values).map(([name, def]) => [name, "metric" in def ? { ...def, windowSec: FLOW_WINDOW_SEC } : def]));
  const context: RuleContext = { world: input.world, vocabulary: input.vocabulary, texts: input.texts, rule: { ...rule, values: now }, kind, target, group: null, now: input.now };
  const { values, learning } = readValues(context);
  const limits = learning ? (rule.learningLevels ?? []).map((level) => level.when) : rule.holdWhen ? [rule.holdWhen] : [];
  return limits.some((limit) => evaluate(limit, values) === true);
}

/** 연결선의 값을 준 노드를 지금 읽고 있는가. 읽지 못하면 끊기기 전의 값이 남아 있어도 지금의 값이 아니다. */
function isReadable(input: HomeInput, place: string): boolean {
  const kind = input.world.topology.nodes.find((one) => one.id === place)?.kind;
  return !kind || unreadable(input, place, kind) === null;
}

/** 선을 실패로 칠하는 데 드는 실패의 수. 한두 건은 실패율에만 남긴다. */
const FAILURES_TO_PAINT = 3;

/** states: 노드의 판단. 값을 준 곳에 벌어진 문제가 있으면 한두 건의 실패로도 선을 칠한다. */
export function flowOf(given: HomeInput, edge: FlowEdge, states: TargetState[]): EdgeFlow {
  const input = { ...given, world: expireCoverage(given.world, given.now) };
  const own = metric(input, "http.requests", edge.id, "sum", FLOW_WINDOW_SEC);
  const found = own === null ? borrowed(input, edge) : { target: edge.id, basis: "measured" as const };
  const source = found && isReadable(input, found.target === edge.id ? edge.to : found.target) ? found : null;
  const requests = source && metric(input, "http.requests", source.target, "sum", FLOW_WINDOW_SEC);
  if (!source || requests === null) return { edge: edge.id, perMinute: null, errorRatio: null, latencyMs: null, windowSec: FLOW_WINDOW_SEC, failing: false, slow: false, basis: "unknown" };
  const errors = metric(input, "http.server_errors", source.target, "sum", FLOW_WINDOW_SEC);
  const place = source.target === edge.id ? edge.to : source.target;
  const isFiring = states.some((state) => state.target === place && state.verdict === "firing");
  // 요청이 없으면 실패율도 응답 시간도 잴 것이 없다. "0%"나 앞서 잰 시간을 적으면 괜찮다는 말이 된다.
  const latency = requests > 0 && isReadable(input, edge.to) ? metric(input, "http.latency_ms", edge.to, "avg", FLOW_WINDOW_SEC) : null;
  return {
    edge: edge.id,
    perMinute: Math.round((requests * 600) / FLOW_WINDOW_SEC) / 10,
    errorRatio: errors === null || requests === 0 ? null : Math.round((errors / requests) * 1000) / 1000,
    latencyMs: latency === null ? null : Math.round(latency),
    windowSec: FLOW_WINDOW_SEC,
    failing: errors !== null && looksBad(requests, errors) && (errors >= FAILURES_TO_PAINT || isFiring),
    slow: latency !== null && isSlow(input, edge.to, states),
    basis: source.basis,
  };
}

// ── 노드와 묶음 ─────────────────────────────────────────────

/** 미리 챙길 일(주의)은 노드를 물들이지 않는다. 홈은 "지금 괜찮은가"에 답하기 때문이다. */
const levelOf = ({ nature, severity }: Finding): Severity => (nature === "preventive" && severity === "warning" ? "info" : severity);

/** The most serious one. Of two that are as serious: the one about self, then one about a place inside it, and last one that only touches them. */
function worstOf(findings: Finding[], self: string, inside: string[] = []): Finding | undefined {
  const closeness = (finding: Finding) => (targetOf(finding) === self ? 2 : Number(inside.includes(targetOf(finding))));
  return findings.toSorted((a, b) => SEVERITY_RANK[levelOf(b)] - SEVERITY_RANK[levelOf(a)] || closeness(b) - closeness(a))[0];
}

function healthOf(findings: Finding[], isUnsure: boolean, hasFailures: boolean): Health {
  const levels = findings.map(levelOf);
  const worst = levels.toSorted((a, b) => SEVERITY_RANK[b] - SEVERITY_RANK[a])[0];
  if (worst === "critical" || worst === "warning") return worst;
  return isUnsure ? "unknown" : (worst ?? (hasFailures ? "info" : "ok"));
}

const isUnsure = ({ verdict }: Judged): boolean => ["unavailable", "insufficient", "learning"].includes(verdict);

function counted(key: string, value: number): Message {
  return { key, params: { count: { type: "count", value } } };
}

const failedSummary = ({ requests, serverErrors, clientErrors }: Seen): Message =>
  ({ key: "summary.failed", params: { count: { type: "count", value: requests }, failed: { type: "count", value: serverErrors + clientErrors } } });

/** 1시간 가운데 일부를 읽지 못했으면 읽은 시간만큼만 말한다. */
function ofLastHour(input: HomeInput, target: string, message: Message): Message {
  const { readSec, isPart } = lastHour(input, "http.requests", target);
  if (readSec === 0) return UNREAD;
  return isPart ? { key: `${message.key}_part`, params: { duration: { type: "duration", value: readSec }, ...message.params } } : message;
}

/** "문제 없어요"는 판단을 마쳤고(clear), 눈에 보이는 실패도 없을 때만 붙인다. */
function requestSummary(input: HomeInput, target: string, judged: Judged): Message {
  if (judged.reason === "requests_stopped") return { key: "summary.stopped" };
  if (judged.reason === "warming_up" || judged.reason === "not_checked_yet") return { key: "summary.warming_up" };
  const { requests, serverErrors, clientErrors, failedSignIns } = seen(input, target, HOUR);
  if (isFailing(input, target)) {
    // 노드의 수에는 실패가 없고 들어오는 연결선에만 있으면 그 연결선의 수를 적는다. "0건이 실패했어요"라고 하지 않는다.
    const edge = serverErrors + clientErrors === 0 ? failingEdge(input, target, FLOW_WINDOW_SEC) : null;
    if (edge) return ofLastHour(input, edge, failedSummary(seen(input, edge, HOUR)));
    return ofLastHour(input, target, failedSummary({ requests, serverErrors, clientErrors, failedSignIns }));
  }
  if (requests === 0) return ofLastHour(input, target, { key: "summary.quiet" });
  if (judged.verdict === "insufficient") return ofLastHour(input, target, counted("summary.undecided", requests));
  if (judged.verdict !== "clear" || requests < FEW_REQUESTS) return ofLastHour(input, target, counted("summary.few", requests));
  // 판단은 괜찮아도 실패가 한두 건 있으면 "문제 없어요" 대신 그 수를 적는다.
  const incoming = input.world.topology.edges.filter((edge) => edge.to === target).map((edge) => seen(input, edge.id, HOUR).serverErrors);
  const failed = Math.max(serverErrors, ...incoming);
  if (failed > 0) return ofLastHour(input, target, { key: "summary.requests_failed", params: { count: { type: "count", value: requests }, failed: { type: "count", value: failed } } });
  // Refused requests are ordinary answers, but the card counts them. "No problems" beside that number would contradict it.
  if (clientErrors > 0) return ofLastHour(input, target, { key: "summary.refused", params: { count: { type: "count", value: requests }, refused: { type: "count", value: clientErrors } } });
  if (failedSignIns > 0) return ofLastHour(input, target, { key: "summary.sign_ins_failed", params: { count: { type: "count", value: requests }, failed: { type: "count", value: failedSignIns } } });
  return ofLastHour(input, target, counted("summary.requests", requests));
}

function databaseSummary(input: HomeInput, target: string, judged: Judged): Message {
  if (judged.reason === "no_rule" && judged.verdict === "unavailable") return { key: "summary.database_errors" };
  const disk = metric(input, "disk.used_ratio", target, "last", 2 * 86400);
  const connections = metric(input, "db.connection_ratio", target, "last", 600);
  if (disk === null || connections === null) return UNREAD;
  return { key: "summary.database", params: { disk: { type: "percent", value: disk }, connections: { type: "percent", value: connections } } };
}

function summaryOf(input: HomeInput, node: FlowNode, judged: Judged): Message {
  if (node.kind === "client") return { key: "summary.client" };
  if (node.kind === "supabase.database") return databaseSummary(input, node.id, judged);
  if (node.kind !== "vercel.site") return requestSummary(input, node.id, judged);
  if (isOffline(input)) return UNREAD;
  const trouble = probeTrouble(input, node.id);
  if (trouble) return { key: `summary.${trouble}_failing` };
  const load = metric(input, "probe.total_ms", node.id, "last", 600);
  return load === null ? { key: "summary.probe_only" } : { key: "summary.site", params: { load: { type: "ms", value: load } } };
}

const UNREAD: Message = { key: "summary.unavailable" };
const saysUnread = ({ key }: Message): boolean => key === UNREAD.key;

/** 규칙은 괜찮다고 해도 화면에 적을 값을 읽지 못했으면 괜찮다고 하지 않는다. 인터넷이 끊긴 동안의 사이트가 그렇다. */
const unlessUnread = (input: HomeInput, judged: Judged, calm: Message): Judged =>
  (judged.verdict === "clear" && saysUnread(calm) ? { verdict: "unavailable", reason: isOffline(input) ? "network_down" : "no_new_data" } : judged);

const isAlarm = ({ nature, severity }: Finding): boolean => nature === "incident" || severity === "critical";

/** 묶음(프로젝트)은 제 항목을 읽지 못하면 그 까닭을, 아니면 안에 있는 것 가운데 가장 못 미더운 판단을 따른다. */
function groupVerdict(own: Judged, parts: TargetState[]): Judged {
  if (own.verdict === "unavailable") return own;
  const worst = parts.find((part) => part.verdict === "firing") ?? parts.find((part) => part.verdict === "unavailable")
    ?? parts.find((part) => part.verdict === "insufficient") ?? parts.find((part) => part.verdict === "clear");
  return worst ? { verdict: worst.verdict, reason: worst.reason } : { verdict: "insufficient", reason: "low_traffic" };
}

/**
 * A group says the most serious thing that is open on it or inside it: a problem, a security finding or something to take care of in time.
 * findings: the open ones on the group or a place inside it. A folded one is put away by the user and stays out, as everywhere else.
 */
function likeWorst(group: TargetState, findings: Finding[], inside: string[]): TargetState {
  const isCalmText = group.summary.key === "summary.group";
  const worst = worstOf(findings.filter((one) => one.unconfirmedSince === null), group.target, inside);
  if (!worst) return isCalmText && findings.length ? { ...group, health: "unknown", summary: { key: "summary.unconfirmed" } } : group;
  const health = levelOf(worst);
  // Something to take care of in time does not hide that the group can't be read.
  if (health === "info" && !isCalmText && saysUnread(group.summary)) return group;
  return { ...group, health: health === "info" && group.verdict === "unavailable" ? "unknown" : health, summary: worst.title, confidence: worst.confidence };
}

export function statesOf(given: HomeInput, findings: Finding[], state: EngineState): TargetState[] {
  const input = { ...given, world: expireCoverage(given.world, given.now) };
  const { groups, nodes } = input.world.topology;
  const shown = nodes.filter((node) => node.presence !== "absent");
  const stateFor = (target: string, judged: Judged, calm: Message): TargetState => {
    const mine = findings.filter((finding) => finding.status === "open" && finding.targets.includes(target));
    const loud = worstOf(mine.filter((finding) => isAlarm(finding) && finding.unconfirmedSince === null), target);
    const old = mine.find((finding) => isAlarm(finding) && finding.unconfirmedSince !== null);
    const isFiring = mine.some((finding) => finding.nature === "incident" && finding.unconfirmedSince === null);
    const final: Judged = isFiring ? { verdict: "firing", reason: null }
      : old && !isUnsure(judged) ? { verdict: "unavailable", reason: "warming_up" } : unlessUnread(input, judged, calm);
    const isUnread = final.verdict === "unavailable" && !["requests_stopped", "no_rule", "warming_up", "not_checked_yet"].includes(final.reason!);
    const summary = loud?.title ?? (isUnread ? UNREAD : old ? { key: "summary.unconfirmed" } : calm);
    return {
      target,
      health: healthOf(mine.filter((finding) => finding.foldedAt === null && finding.unconfirmedSince === null), isUnsure(final) || saysUnread(summary), isFailing(input, target) || probeTrouble(input, target) !== null),
      verdict: final.verdict,
      reason: final.reason,
      confidence: loud?.confidence ?? "confirmed",
      summary,
      findingIds: mine.map((finding) => finding.id),
    };
  };
  const parts = shown.map((node) => {
    const judged = judgeTarget(input, state, node.id, node.kind);
    return stateFor(node.id, judged, summaryOf(input, node, judged));
  });
  const tops = groups.map((group) => {
    const inside = parts.filter((part) => shown.some((node) => node.id === part.target && node.groupId === group.id));
    const own = stateFor(group.id, groupVerdict(judgeTarget(input, state, group.id, `group.${group.provider}`), inside), counted("summary.group", inside.length));
    const places = inside.map((part) => part.target);
    return likeWorst(own, findings.filter((one) => one.status === "open" && one.foldedAt === null && one.targets.some((target) => target === group.id || places.includes(target))), places);
  });
  return [...tops, ...parts];
}

// ── 한 문장(H-1) ────────────────────────────────────────────

const node = (value: string) => ({ node: { type: "node" as const, value } });

/** 같은 이름의 문제가 다시 열릴 수 있어 처음 열린 시각을 함께 적는다(9-5). */
const linkTo = ({ id, startedAt }: Finding): Headline["link"] => ({ kind: "finding", id, openedAt: startedAt });

/** 판단하지 못했다는 문장. 무엇 때문인지 까닭마다 다르게 말한다. */
function unsureHeadline(message: string, detail: Message | null, link: Headline["link"] = null): Headline {
  return { tone: "unknown", message: { key: message }, detail, link };
}

const OFFLINE = unsureHeadline("headline.offline", { key: "headline.offline_detail" });

function blindHeadline(blind: TargetState): Headline {
  if (blind.reason === "network_down") return OFFLINE;
  if (blind.reason === "requests_stopped") return unsureHeadline("headline.undecided", { key: "headline.stopped_where", params: node(blind.target) });
  if (blind.reason === "no_rule") return unsureHeadline("headline.undecided", { key: "headline.failing_where", params: node(blind.target) });
  if (blind.reason === "warming_up" || blind.reason === "not_checked_yet") return unsureHeadline("headline.undecided", { key: "headline.warming_up_where", params: node(blind.target) });
  return unsureHeadline("headline.unknown", { key: "headline.unknown_where", params: node(blind.target) });
}

function isSiteOpen(input: HomeInput): boolean {
  const sites = targetsOf(input.world, "vercel.site");
  return sites.length > 0 && sites.every((site) => metric(input, "probe.ok", site, "min", SITE_OPEN_SEC) === 1);
}

const fewOf = (input: HomeInput, states: TargetState[]): TargetState[] =>
  states.filter((state) => state.verdict === "insufficient" && input.world.topology.nodes.some((one) => one.id === state.target));

/** 요청이 적은 곳에서 본 실패를 몇 건인지 수로 말한다. windowSec: 그 말을 하게 된 구간. 노드에 없으면 들어오는 연결선의 수를 쓴다. */
function failingFew(input: HomeInput, target: string, windowSec: number): Headline {
  const places = [target, failingEdge(input, target, FLOW_WINDOW_SEC)].flatMap((place) => (place ? [seen(input, place, windowSec)] : []));
  // 4xx는 잘못 들어온 요청 한 건일 수 있어 서버의 실패가 없을 때만 센다.
  const failed = places.map((one) => one.serverErrors).find((count) => count > 0) ?? places.map((one) => one.clientErrors).find((count) => count > 0) ?? 0;
  if (failed === 0) return unsureHeadline("headline.undecided", { key: "headline.few_requests" });
  return unsureHeadline("headline.undecided", { key: "headline.failing_few_where", params: { ...node(target), failed: { type: "count", value: failed } } });
}

/** 요청이 적어 판단하지 못하는데 그 적은 요청이 실패하고 있다 */
function fewFailingHeadline(input: HomeInput, states: TargetState[]): Headline | null {
  const failing = fewOf(input, states).find((state) => isFailing(input, state.target));
  return failing ? failingFew(input, failing.target, HOUR) : null;
}

/** 요청이 적어 판단한 곳이 하나도 없다. 보이는 실패나 열린 문제가 없을 때만 부른다. */
function fewHeadline(input: HomeInput, states: TargetState[]): Headline | null {
  const kindOf = (target: string) => input.world.topology.nodes.find((one) => one.id === target)?.kind;
  const isJudged = states.some((state) => state.verdict === "clear" && kindOf(state.target) !== undefined && kindOf(state.target) !== "vercel.site");
  if (!fewOf(input, states).length || isJudged) return null;
  // 사이트가 열리는 것은 알고 있다. 아는 것을 먼저 말하고, 모르는 것은 모른다고 덧붙인다.
  return isSiteOpen(input) ? unsureHeadline("headline.site_only", { key: "headline.few_requests_rest" }) : unsureHeadline("headline.undecided", { key: "headline.few_requests" });
}

const FAILURE_METRICS = ["http.server_errors", "http.timeouts", "db.errors", "probe.ok", "probe.health_ok"];

/** 이 규칙의 문제에 답하면 그곳의 실패도 아는 일인가. 느려지거나 요청이 준 것에 답한 것은 실패에 대한 답이 아니다. */
function speaksOfFailure(rules: Rule[], { ruleId, severity }: Finding, metrics = FAILURE_METRICS): boolean {
  const rule = rules.find((one) => one.id === ruleId);
  const readsFailure = (one: Rule) => Object.values(one.values).some((value) => "metric" in value && metrics.includes(value.metric));
  if (!rule || readsFailure(rule)) return rule !== undefined;
  // 실패를 직접 보지 않고 덮기만 하는 규칙은 위험일 때만 그렇다. 도메인 주소 경고(주의)는 사이트가 잘 열려도 뜬다.
  return severity === "critical" && rules.some((one) => rule.covers?.includes(one.id) && readsFailure(one));
}

/** 실패에 답한 문제가 걸린 곳들. 프로젝트의 문제에 답했으면, 그 문제가 덮는 규칙으로 보는 안쪽의 곳도 넣는다. */
function answeredPlaces(input: HomeInput, open: Finding[]): Set<string> {
  const answered = open.filter((finding) => finding.acknowledgedAt !== null && finding.nature === "incident");
  return new Set(answered.flatMap((finding) => {
    const self = finding.id.split("|")[1]!;
    const mine = input.rules.find((rule) => rule.id === finding.ruleId);
    if (!mine || !speaksOfFailure(input.rules, finding)) return [];
    const covers = mine.covers ?? [];
    const kinds = input.rules.filter((rule) => rule.decides && covers.includes(rule.id)).flatMap((rule) => rule.scope.kinds as string[]);
    return [self, ...input.world.topology.nodes.filter((one) => one.groupId === self && kinds.includes(one.kind)).map((one) => one.id)];
  }));
}

/** 앱이 직접 연 주소의 실패 가운데 아직 답하지 않은 것. 헬스 주소에 답했어도 첫 화면의 실패는 새 일이다. */
function newProbeTrouble(input: HomeInput, states: TargetState[], open: Finding[], answered: Set<string>): "site" | "health" | null {
  const isSiteKnown = open.some((finding) => finding.acknowledgedAt !== null && speaksOfFailure(input.rules, finding, ["probe.ok"]));
  const found = states.map((state) => ({ target: state.target, trouble: probeTrouble(input, state.target) }));
  return found.find((one) => one.trouble && (!answered.has(one.target) || (one.trouble === "site" && !isSiteKnown)))?.trouble ?? null;
}

/**
 * 답하지 않은 곳에 보이는 실패. 규칙이 문제라고 할 만큼은 아니어도 이것이 보이는 동안에는 "괜찮아요"도 "새로운 문제가 없어요"도 하지 않는다.
 * 끈 규칙이 볼 문제나 규칙이 없는 곳의 실패도 마찬가지라, 판단이 무엇이든 숫자를 본다.
 */
function visibleHeadline(input: HomeInput, states: TargetState[], open: Finding[], later: Message | null): Headline | null {
  const answered = answeredPlaces(input, open);
  const others = states.filter((state) => !answered.has(state.target));
  const fewFailing = fewFailingHeadline(input, others);
  if (fewFailing) return fewFailing;
  const news = open.find((finding) => finding.nature === "incident" && finding.acknowledgedAt === null);
  if (news) return { tone: "change", message: news.title, detail: later, link: linkTo(news) };
  const trouble = newProbeTrouble(input, states, open, answered);
  if (trouble) return { tone: "change", message: { key: `headline.${trouble}_failing` }, detail: later, link: null };
  const failing = others.find((state) => isFailingNow(input, state.target) || failingEdge(input, state.target, FLOW_WINDOW_SEC) !== null);
  if (failing) return { tone: "change", message: { key: "headline.some_failing", params: node(failing.target) }, detail: later, link: null };
  const unsure = others.find((state) => mayStillFail(input, state.target));
  return unsure ? failingFew(input, unsure.target, LONG_SEC) : null;
}

/** 로그인 벽에 막혀 첫 화면을 못 볼 뿐이고 다른 값은 읽고 있는가 */
const isOnlyWalled = (blind: TargetState[]): boolean =>
  blind.every((state) => state.reason === "site_blocks_probe" || blindHeadline(state).message.key === "headline.undecided");

function quietHeadline(input: HomeInput, states: TargetState[], open: Finding[], later: Message | null): Headline {
  if (input.starting) return { tone: "starting", message: { key: "headline.starting" }, detail: null, link: null };
  if (isOffline(input)) return OFFLINE;
  const old = open.find((finding) => isAlarm(finding) && finding.unconfirmedSince !== null);
  const blind = states.filter((state) => state.verdict === "unavailable");
  const unread = blind.map(blindHeadline).find((one) => one.message.key !== "headline.undecided");
  if (unread?.message.key === "headline.offline") return unread;
  if (old) return unsureHeadline("headline.unconfirmed", old.title, linkTo(old));
  const visible = visibleHeadline(input, states, open, later);
  if (unread) return visible && isOnlyWalled(blind) ? visible : unread;
  if (blind[0]) return blindHeadline(blind.find((state) => state.reason !== "warming_up" && state.reason !== "not_checked_yet") ?? blind[0]);
  if (visible) return visible;
  const known = open.find((finding) => finding.acknowledgedAt !== null && isAlarm(finding));
  if (known) return { tone: "change", message: { key: "headline.acknowledged" }, detail: known.title, link: linkTo(known) };
  const few = fewHeadline(input, states);
  if (few) return few;
  const deploy = targetsOf(input.world, "vercel.site")
    .flatMap((site) => readEvents(input.world, "deployment.live", site, DEPLOY_NEWS_SEC, input.now)).at(-1);
  if (deploy) return { tone: "change", message: { key: "headline.deployed" }, detail: later, link: { kind: "time", at: deploy.at, target: deploy.target } };
  return { tone: "calm", message: { key: "headline.calm" }, detail: later, link: null };
}

/** 꺼져 있던 시간: 그동안 끝난 문제가 있으면 그것을, 되짚지 못한 곳이 있으면 못 봤다고, 다 봤으면 아무 일 없었다고 말한다. */
function gapMessage({ offGap }: HomeInput): Message | null {
  if (!offGap) return null;
  const duration = { type: "duration" as const, value: offGap.sec };
  if (offGap.found) return { key: "headline.off_gap_found", params: { duration, count: { type: "count", value: offGap.found } } };
  return { key: offGap.unseen ? "headline.off_gap" : "headline.off_gap_clear", params: { duration } };
}

/** 판단하지 못한 까닭만 말하면 챙길 일이 있는 줄 모른다. 까닭 뒤에 그 수를 함께 적는다. */
const REASONS_WITH_TODO = new Set(["few_requests", "few_requests_rest", "failing_few_where", "failing_where", "stopped_where", "warming_up_where"].map((name) => `headline.${name}`));

function withTodo(headline: Headline, count: number): Headline {
  const { detail } = headline;
  if (!count || !detail || !REASONS_WITH_TODO.has(detail.key)) return headline;
  return { ...headline, detail: { key: `${detail.key}_todo`, params: { ...detail.params, count: { type: "count", value: count } } } };
}

export function headlineOf(given: HomeInput, findings: Finding[], states: TargetState[]): Headline {
  const input = { ...given, world: expireCoverage(given.world, given.now) };
  const open = findings.filter((finding) => finding.status === "open" && finding.foldedAt === null);
  const loud = open.filter((finding) => finding.acknowledgedAt === null && finding.unconfirmedSince === null
    && (finding.severity === "critical" || (finding.severity === "warning" && finding.nature === "incident")));
  const todo = open.filter((finding) => finding.nature === "preventive" && finding.severity !== "critical");
  // 꺼져 있던 시간, 그다음 못 읽은 시간. 둘 다 "괜찮아요"가 어디까지 맞는 말인지를 정하므로 미리 챙길 일보다 먼저 적는다.
  const later = gapMessage(input) ?? partlyUnread(input) ?? (todo.length ? counted("headline.todo", todo.length) : null);
  const top = loud[0];
  if (!top) {
    const quiet = withTodo(quietHeadline(input, states, open, later), todo.length);
    // 꺼져 있던 동안 찾은 문제는 지금 무엇을 못 읽는지보다 먼저 알아야 한다.
    return input.offGap?.found && quiet.tone === "unknown" ? { ...quiet, detail: gapMessage(input) } : quiet;
  }
  const detail = loud.length > 1 ? counted("headline.more", loud.length - 1) : later;
  return { tone: top.severity === "critical" ? "critical" : "warning", message: top.title, detail, link: linkTo(top) };
}
