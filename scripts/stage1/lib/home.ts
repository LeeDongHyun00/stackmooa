// 홈 화면에 보일 것(한 문장, 흐름, 노드 상태)을 만드는 기준 구현. 뜻은 docs/stage1/02-data-format.md 6장에 있다.

import type { Message, Severity } from "../../../docs/stage1/contracts/common.ts";
import type { FlowNode } from "../../../docs/stage1/contracts/ingest.ts";
import type { ItemRegistry } from "../../../docs/stage1/contracts/registry.ts";
import type { Aggregation } from "../../../docs/stage1/contracts/rules.ts";
import type { Rule } from "../../../docs/stage1/contracts/rules.ts";
import type { Finding, Headline, Health, TargetState, UnreadPlace } from "../../../docs/stage1/contracts/screen.ts";
import { SEVERITY_RANK, targetOf, type EngineInput, type EngineState } from "./engine.ts";
import { FLOW_WINDOW_SEC } from "./flow.ts";
import { isFine, unreadPlaces, watchedPlaces } from "./glance.ts";
import { justOver, NEWS_SEC, overHeadline, sameAsBefore } from "./news.ts";
import { hasFailingCaller, isOffline, LONG_SEC, mayStillFail, probeTrouble, seen, troubleNow, type Seen, type Trouble } from "./seen.ts";
import { lastHour, missesFailures, partlyUnread } from "./unread.ts";
import { isJudgedByRequests, isUnknownPlace, judgeTarget, troubleOf, unreadable, type Judged } from "./verdict.ts";
import { expireCoverage, readEvents, readMetric, seconds, targetsOf } from "./world.ts";

const HOUR = 3600;
const FEW_REQUESTS = 100;
const SITE_OPEN_SEC = 300;

export interface HomeInput extends EngineInput {
  registry: ItemRegistry;
  now: number;
  /** When the user's day began. Without it nothing is said to have happened "today". */
  dayStart?: number;
  /** 첫 화면에 필요한 수집이 아직 모두 답하지 않았다. */
  starting?: boolean;
  /** 앱이 꺼져 있던 시간과 되짚은 결과. 사용자가 확인하면 사라진다(D-4, 1-6). */
  offGap?: { sec: number; /** 그동안 생겼다 끝난 문제 수 */ found: number; /** 되짚지 못한 대상 수 */ unseen: number };
}

function metric(input: HomeInput, name: string, target: string, agg: Aggregation, windowSec: number): number | null {
  const value = readMetric(input.world, input.vocabulary, { metric: name, target }, { agg, windowSec, offsetSec: 0, now: input.now });
  return typeof value === "number" ? value : null;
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

/** Refused requests (400-499) are not failures. A wrong password is refused, and nothing is broken. */
const troubleSummary = (trouble: Trouble, { requests, serverErrors, clientErrors }: Seen): Message =>
  (trouble === "failed" ? { key: "summary.failed", params: { count: { type: "count", value: requests }, failed: { type: "count", value: serverErrors } } }
    : { key: "summary.refused", params: { count: { type: "count", value: requests }, refused: { type: "count", value: clientErrors } } });

/** The first request came today, and the app knows that there was none before. */
function firstRequest(input: HomeInput, target: string): Message | null {
  if (input.dayStart === undefined) return null;
  const event = input.world.events.find((one) => one.message.key === "event.place.first_seen" && one.target === target);
  return event && seconds(event.at) >= input.dayStart && seconds(event.at) <= input.now ? { key: "summary.first_request", params: { time: { type: "time", value: event.at } } } : null;
}

/** 1시간 가운데 일부를 읽지 못했으면 읽은 시간만큼만 말한다. */
function ofLastHour(input: HomeInput, target: string, message: Message): Message {
  const { readSec, isPart } = lastHour(input, "http.requests", target);
  if (readSec === 0) return UNREAD;
  return isPart ? { key: `${message.key}_part`, params: { duration: { type: "duration", value: readSec }, ...message.params } } : message;
}

/** "문제 없어요"는 판단을 마쳤고(clear), 눈에 보이는 실패도 없을 때만 붙인다. */
function requestSummary(input: HomeInput, { id: target, kind }: FlowNode, judged: Judged): Message {
  if (judged.reason === "requests_stopped") return { key: "summary.stopped" };
  const hour = seen(input, target, HOUR);
  const { requests, serverErrors: failed, clientErrors, failedSignIns } = hour;
  const trouble = troubleOf(input, target);
  if (trouble) return ofLastHour(input, target, troubleSummary(trouble, hour));
  // 실패가 한두 건이라도 있으면 판단이 어떻든 그 수를 적는다. "문제 없어요"나 요청 수만 적으면 실패를 숨기는 말이 된다.
  if (failed > 0) return ofLastHour(input, target, { key: "summary.requests_failed", params: { count: { type: "count", value: requests }, failed: { type: "count", value: failed } } });
  if (missesFailures(input, target)) return UNREAD;
  // Only now: failures that can be seen already are told while the rest is still being collected.
  if (judged.reason === "warming_up" || judged.reason === "not_checked_yet") return { key: "summary.warming_up" };
  const first = judged.verdict === "clear" && isJudgedByRequests(input, kind) ? null : firstRequest(input, target);
  if (first) return first;
  if (requests === 0) return ofLastHour(input, target, { key: "summary.quiet" });
  if (judged.verdict === "insufficient") return ofLastHour(input, target, counted("summary.undecided", requests));
  if (judged.verdict !== "clear" || requests < FEW_REQUESTS) return ofLastHour(input, target, counted("summary.few", requests));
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
  if (node.presence === "unknown") return PLACE_UNKNOWN;
  if (node.kind === "client") return { key: "summary.client" };
  if (node.kind === "supabase.database") return databaseSummary(input, node.id, judged);
  if (node.kind !== "vercel.site") return requestSummary(input, node, judged);
  if (isOffline(input)) return UNREAD;
  const trouble = probeTrouble(input, node.id);
  if (trouble) return { key: `summary.${trouble}_failing` };
  const load = metric(input, "probe.total_ms", node.id, "last", 600);
  return load === null ? { key: "summary.probe_only" } : { key: "summary.site", params: { load: { type: "ms", value: load } } };
}

const UNREAD: Message = { key: "summary.unavailable" };
/** Not "can't check right now": the app does not even know whether the place exists. */
const PLACE_UNKNOWN: Message = { key: "summary.place_unknown" };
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
    const summary = loud?.title ?? (isUnread && calm !== PLACE_UNKNOWN ? UNREAD : old ? { key: "summary.unconfirmed" } : calm);
    return {
      target,
      health: healthOf(mine.filter((finding) => finding.foldedAt === null && finding.unconfirmedSince === null), isUnsure(final) || saysUnread(summary), troubleOf(input, target) !== null || probeTrouble(input, target) !== null),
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
    // Nobody watches a place that may not exist. It is not counted and does not make the project unsure.
    const known = inside.filter((part) => !isUnknownPlace(input, part.target));
    const own = stateFor(group.id, groupVerdict(judgeTarget(input, state, group.id, `group.${group.provider}`), known), counted("summary.group", known.filter((part) => part.verdict !== "not_applicable").length));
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

function blindHeadline(input: HomeInput, blind: TargetState): Headline {
  if (blind.reason === "network_down") return OFFLINE;
  if (blind.reason === "requests_stopped") return unsureHeadline("headline.undecided", { key: "headline.stopped_where", params: node(blind.target) });
  if (blind.reason === "no_rule") return unsureHeadline("headline.undecided", { key: troubleOf(input, blind.target) === "refused" ? "headline.refused_where" : "headline.failing_where", params: node(blind.target) });
  if (blind.reason === "warming_up" || blind.reason === "not_checked_yet") return unsureHeadline("headline.undecided", { key: "headline.warming_up_where", params: node(blind.target) });
  // Nobody tried to read these. "We couldn't read" would say that something went wrong.
  const isNotTried = blind.reason === "not_built" || blind.reason === "not_connected";
  if (isNotTried) return unsureHeadline("headline.unknown", { key: "headline.partly_unread", params: { ...node(blind.target), reason: { type: "message", value: { key: `reason.${blind.reason}` } } } });
  return unsureHeadline("headline.unknown", { key: "headline.unknown_where", params: node(blind.target) });
}

/** All that can't be read belongs to one project, and for one reason. Then the title names that reason. "No answer" is only said if no place of the project answers. The site stands apart: the app opens it itself, without the provider. */
function oneReason(input: HomeInput, states: TargetState[], unread: UnreadPlace[]): Message | null {
  const groupOf = (target: string) => input.world.topology.nodes.find((one) => one.id === target && one.kind !== "vercel.site")?.groupId;
  const group = groupOf(unread[0]!.place);
  const isAll = (reason: UnreadPlace["reason"]) => unread.every((one) => one.reason === reason && groupOf(one.place) === group);
  if (!group) return null;
  if (isAll("missing_permission")) return { key: "headline.no_permission", params: node(group) };
  const inside = watchedPlaces(input, states).filter(({ target }) => groupOf(target) === group);
  return isAll("timeout") && inside.length && inside.every(({ target }) => unread.some((one) => one.place === target)) ? { key: "headline.silent", params: node(group) } : null;
}

/** Names the first place that can't be read, with its reason, and how many more there are. */
function firstUnread([first, ...more]: UnreadPlace[]): Message | null {
  if (!first) return null;
  const params = { ...node(first.place), reason: { type: "message" as const, value: { key: `reason.${first.reason}` } } };
  return more.length ? { key: "headline.partly_unread_more", params: { ...params, count: { type: "count", value: more.length } } } : { key: "headline.partly_unread", params };
}

/** Everything that could be read is fine, but that is for the marks on the map to say. The headline says how many places nobody can check, and names the first with its reason. */
function someUnread(input: HomeInput, states: TargetState[], open: Finding[]): Headline | null {
  // That something can't be read is what this sentence says. Any other problem that is open, or a failure that is plain to see, contradicts it.
  const others = open.filter((finding) => finding.source !== "A-6");
  if (others.some(isAlarm) || visibleHeadline(input, states, others, null)) return null;
  const unread = unreadPlaces(input, states);
  const [first] = unread;
  const read = watchedPlaces(input, states).filter(({ target }) => !unread.some((one) => one.place === target));
  if (!first) return null;
  const counted: Message = { key: "headline.some_unread", params: { count: { type: "count", value: read.length + unread.length }, unread: { type: "count", value: unread.length } } };
  const told = oneReason(input, states, unread);
  if (told) return { tone: "unknown", message: told, detail: counted, link: null };
  if (!read.length || !read.every(isFine)) return null;
  return { tone: "unknown", message: counted, detail: firstUnread(unread), link: null };
}

function isSiteOpen(input: HomeInput): boolean {
  const sites = targetsOf(input.world, "vercel.site");
  return sites.length > 0 && sites.every((site) => metric(input, "probe.ok", site, "min", SITE_OPEN_SEC) === 1);
}

const fewOf = (input: HomeInput, states: TargetState[]): TargetState[] =>
  states.filter((state) => state.verdict === "insufficient" && input.world.topology.nodes.some((one) => one.id === state.target));

/** 요청이 적은 곳에서 본 실패를 몇 건인지 수로 말한다. windowSec: 그 말을 하게 된 구간 */
function failingFew(input: HomeInput, target: string, windowSec: number): Headline {
  const { serverErrors: failed, clientErrors: refused } = seen(input, target, windowSec);
  // 4xx는 잘못 들어온 요청 한 건일 수 있어 서버의 실패가 없을 때만 센다.
  if (failed === 0 && refused === 0) return unsureHeadline("headline.undecided", { key: "headline.few_requests" });
  if (failed === 0) return unsureHeadline("headline.undecided", { key: "headline.refused_few_where", params: { ...node(target), refused: { type: "count", value: refused } } });
  return unsureHeadline("headline.undecided", { key: "headline.failing_few_where", params: { ...node(target), failed: { type: "count", value: failed } } });
}

/** 요청이 적어 판단하지 못하는데 그 적은 요청이 실패하고 있다 */
function fewFailingHeadline(input: HomeInput, states: TargetState[]): Headline | null {
  const failing = fewOf(input, states).find((state) => troubleOf(input, state.target));
  return failing ? failingFew(input, failing.target, HOUR) : null;
}

/** 요청이 적어 판단한 곳이 하나도 없다. 보이는 실패나 열린 문제가 없을 때만 부른다. */
function fewHeadline(input: HomeInput, states: TargetState[]): Headline | null {
  const kindOf = (target: string) => input.world.topology.nodes.find((one) => one.id === target)?.kind;
  // That the site opens and that the database answers does not tell whether requests succeed.
  const isJudged = states.some((state) => state.verdict === "clear" && isJudgedByRequests(input, kindOf(state.target) ?? ""));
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

/** The places whose failures, as these metrics show them, the user answered. With the problem of a project come the places inside it that are judged by the rules it covers. */
function answeredPlaces(input: HomeInput, answered: Finding[], metrics = FAILURE_METRICS): Set<string> {
  return new Set(answered.filter((finding) => finding.acknowledgedAt !== null).flatMap((finding) => {
    const self = finding.id.split("|")[1]!;
    const mine = input.rules.find((rule) => rule.id === finding.ruleId);
    if (!mine || !speaksOfFailure(input.rules, finding, metrics)) return [];
    const covers = mine.covers ?? [];
    const kinds = input.rules.filter((rule) => rule.decides && covers.includes(rule.id)).flatMap((rule) => rule.decides as string[]);
    return [self, ...input.world.topology.nodes.filter((one) => one.groupId === self && kinds.includes(one.kind)).map((one) => one.id)];
  }));
}

/** 앱이 직접 연 주소의 실패 가운데 아직 답하지 않은 것. 헬스 주소에 답했어도 첫 화면의 실패는 새 일이다. 다른 사이트에 답한 것은 이 사이트의 답이 아니다. */
function newProbeTrouble(input: HomeInput, states: TargetState[], open: Finding[], answered: Set<string>): "site" | "health" | null {
  const knownSites = answeredPlaces(input, open, ["probe.ok"]);
  const found = states.map((state) => ({ target: state.target, trouble: probeTrouble(input, state.target) }));
  return found.find((one) => one.trouble && (!answered.has(one.target) || (one.trouble === "site" && !knownSites.has(one.target))))?.trouble ?? null;
}

/**
 * 답하지 않은 곳에 보이는 실패. 규칙이 문제라고 할 만큼은 아니어도 이것이 보이는 동안에는 "괜찮아요"도 "새로운 문제가 없어요"도 하지 않는다.
 * 끈 규칙이 볼 문제나 규칙이 없는 곳의 실패도 마찬가지라, 판단이 무엇이든 숫자를 본다.
 */
function visibleHeadline(input: HomeInput, states: TargetState[], open: Finding[], later: Message | null): Headline | null {
  const answered = answeredPlaces(input, open.filter((finding) => finding.nature === "incident"));
  const others = states.filter((state) => !answered.has(state.target));
  const fewFailing = fewFailingHeadline(input, others);
  if (fewFailing) return fewFailing;
  const news = open.find((finding) => finding.nature === "incident" && finding.acknowledgedAt === null);
  if (news) return { tone: "change", message: news.title, detail: later, link: linkTo(news) };
  const trouble = newProbeTrouble(input, states, open, answered);
  if (trouble) return { tone: "change", message: { key: `headline.${trouble}_failing` }, detail: later, link: null };
  const troubles = others.map(({ target }) => ({ target, trouble: hasFailingCaller(input, target, FLOW_WINDOW_SEC) ? "failed" as const : troubleNow(input, target) }));
  const failing = troubles.find((one) => one.trouble === "failed") ?? troubles.find((one) => one.trouble === "refused");
  if (failing) return { tone: "change", message: { key: failing.trouble === "failed" ? "headline.some_failing" : "headline.some_refused", params: node(failing.target) }, detail: later, link: null };
  const unsure = others.find((state) => mayStillFail(input, state.target));
  return unsure ? failingFew(input, unsure.target, LONG_SEC) : null;
}

/**
 * A failure that shows now and that nobody answered: the first page, the health address, failed requests. Only places that are read now count.
 * What a place showed before it went silent is not now. Refused requests are left out: many services have them every day.
 * `missing` says what can't be read or confirmed. It stays in the second line, and the tone doesn't claim to know more.
 */
function failingNow(input: HomeInput, states: TargetState[], open: Finding[], missing: Message): Headline | null {
  const places = states.flatMap((state) => {
    const kind = input.world.topology.nodes.find((one) => one.id === state.target)?.kind;
    return kind ? [{ state, unread: unreadable(input, state.target, kind) }] : [];
  });
  const answered = answeredPlaces(input, open.filter((finding) => finding.nature === "incident"));
  const say = (message: Message, link: Headline["link"] = null): Headline => ({ tone: "unknown", message, detail: missing, link });
  // Behind a login wall the first page can't be seen, but the health address can.
  const opened = places.filter(({ state, unread }) => !unread || (unread === "site_blocks_probe" && probeTrouble(input, state.target) === "health"));
  const trouble = newProbeTrouble(input, opened.map(({ state }) => state), open, answered);
  if (trouble) return say({ key: `headline.${trouble}_failing` });
  const read = places.filter(({ state, unread }) => !unread && !answered.has(state.target)).map(({ state }) => state);
  const news = open.find((finding) => finding.nature === "incident" && finding.acknowledgedAt === null && finding.unconfirmedSince === null
    && speaksOfFailure(input.rules, finding) && read.some((one) => one.target === finding.id.split("|")[1]));
  if (news) return say(news.title, linkTo(news));
  const few = fewOf(input, read);
  const failing = read.find((state) => !few.includes(state) && (hasFailingCaller(input, state.target, FLOW_WINDOW_SEC) || troubleNow(input, state.target) === "failed"));
  if (failing) return say({ key: "headline.some_failing", params: node(failing.target) });
  // This one says in its own second line how many of the few failed.
  const failingFewAt = few.find((state) => troubleOf(input, state.target) === "failed");
  return failingFewAt ? failingFew(input, failingFewAt.target, HOUR) : null;
}

/** 로그인 벽에 막혀 첫 화면을 못 볼 뿐이고 다른 값은 읽고 있는가 */
const isOnlyWalled = (input: HomeInput, blind: TargetState[]): boolean =>
  blind.every((state) => state.reason === "site_blocks_probe" || blindHeadline(input, state).message.key === "headline.undecided");

/** A project that was read and is unsure only because of places in it. Those are named, not the project. */
function isOnlyInside(input: HomeInput, { target }: TargetState, unjudged: TargetState[]): boolean {
  const { groups, nodes } = input.world.topology;
  const group = groups.find((one) => one.id === target);
  if (!group || unreadable(input, target, `group.${group.provider}`)) return false;
  return nodes.some((one) => one.groupId === target && unjudged.some((state) => state.target === one.id));
}

function quietHeadline(input: HomeInput, states: TargetState[], open: Finding[], later: Message | null, over: Finding | null): Headline {
  if (input.starting) return { tone: "starting", message: { key: "headline.starting" }, detail: null, link: null };
  if (isOffline(input)) return OFFLINE;
  const old = open.find((finding) => isAlarm(finding) && finding.unconfirmedSince !== null);
  const unknownPlaces = states.filter((state) => isUnknownPlace(input, state.target)).length;
  const unjudged = states.filter((state) => state.verdict === "unavailable" && !isUnknownPlace(input, state.target));
  const blind = unjudged.filter((state) => !isOnlyInside(input, state, unjudged));
  const unread = blind.map((state) => blindHeadline(input, state)).find((one) => one.message.key !== "headline.undecided");
  if (unread?.message.key === "headline.offline") return unread;
  // Where a failure shows but no rule is there to judge it, that sentence tells of the failure itself.
  const undecided = blind.find((state) => state.reason !== "no_rule");
  const missing = old ? { key: "headline.unconfirmed" } : firstUnread(unreadPlaces(input, states)) ?? unread?.detail ?? (undecided ? blindHeadline(input, undecided).detail : null);
  const failing = missing && failingNow(input, states, open, missing);
  if (failing) return failing;
  if (old) return unsureHeadline("headline.unconfirmed", old.title, linkTo(old));
  // 아직 어느 프로젝트도 읽지 못했다. 볼 곳이 하나도 없는 것은 모두 괜찮은 것이 아니다.
  if (!input.world.topology.groups.length) return unsureHeadline("headline.undecided", { key: "reason.not_checked_yet" });
  const visible = visibleHeadline(input, states, open, later);
  if (unread) return visible && isOnlyWalled(input, blind) ? visible : (someUnread(input, states, open) ?? unread);
  if (blind[0]) return blindHeadline(input, blind.find((state) => state.reason !== "warming_up" && state.reason !== "not_checked_yet") ?? blind[0]);
  if (visible) return visible;
  if (unknownPlaces) return someUnread(input, states, open) ?? unsureHeadline("headline.unknown", counted("headline.places_unknown", unknownPlaces));
  const known = open.find((finding) => finding.acknowledgedAt !== null && isAlarm(finding));
  if (known) return { tone: "change", message: { key: "headline.acknowledged" }, detail: known.title, link: linkTo(known) };
  const few = fewHeadline(input, states);
  if (few) return few;
  const deploy = targetsOf(input.world, "vercel.site")
    .flatMap((site) => readEvents(input.world, "deployment.live", site, NEWS_SEC, input.now)).at(-1);
  // Good news speaks for all the time since. What was not read in it stays in the second line, under the sentence of before.
  const isAllRead = later === null || later.key === "headline.todo";
  if (over && isAllRead) return overHeadline(over);
  if (deploy) {
    const link: Headline["link"] = { kind: "time", at: deploy.at, target: deploy.target };
    const same = isAllRead ? sameAsBefore(input, seconds(deploy.at)) : 0;
    return { tone: "change", ...(same ? { message: { key: "headline.as_before" }, detail: { key: "headline.as_before_where", params: { places: { type: "count", value: same } } } } : { message: { key: "headline.deployed" }, detail: later }), link };
  }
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
const REASONS_WITH_TODO = new Set(["few_requests", "few_requests_rest", "failing_few_where", "failing_where", "refused_few_where", "refused_where", "stopped_where", "warming_up_where", "as_before_where", "over_what"].map((name) => `headline.${name}`));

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
    const quiet = withTodo(quietHeadline(input, states, open, later, justOver(findings, input.now)), todo.length);
    // 꺼져 있던 동안 찾은 문제는 지금 무엇을 못 읽는지보다 먼저 알아야 한다.
    return input.offGap?.found && quiet.tone === "unknown" ? { ...quiet, detail: gapMessage(input) } : quiet;
  }
  // What nobody can see for want of a key stands below a failure that shows, even one no rule names.
  if (top.source === "A-6" && !input.starting && !isOffline(input)) {
    const failing = failingNow(input, states, open, top.title);
    // Where few requests come nothing can be decided, so the warning stays above and the line below holds how many failed.
    if (failing?.message.key === "headline.undecided") return { tone: "warning", message: top.title, detail: failing.detail, link: linkTo(top) };
    if (failing) return { ...failing, tone: "warning", link: failing.link ?? linkTo(top) };
  }
  const detail = loud.length > 1 ? counted("headline.more", loud.length - 1) : later;
  return { tone: top.severity === "critical" ? "critical" : "warning", message: top.title, detail, link: linkTo(top) };
}
