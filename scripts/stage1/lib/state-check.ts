// 상태 한 줄의 앞뒤가 맞는지 본다. 장면 도구(scenes.ts)와 validate.ts가 함께 쓴다.

import type { DemoDetail } from "../../../docs/stage1/contracts/demo.ts";
import type { ItemRegistry } from "../../../docs/stage1/contracts/registry.ts";
import type { CoverageRow, EdgeFlow, Finding, Headline, TargetState } from "../../../docs/stage1/contracts/screen.ts";
import type { EngineInput, EngineState } from "./engine.ts";
import { readsRequests } from "./verdict.ts";
import { readKnown, readUntil, seconds } from "./world.ts";
import type { FlowMap } from "./map.ts";

const SAYS_UNKNOWN = new Set(["summary.unavailable", "summary.place_unknown"]);

/** 글로는 확인하지 못했다고 하면서 상태나 판단으로는 괜찮다고 하는 곳. 화면이 "정상"이라고 읽게 된다. */
export const falselyFine = (states: TargetState[]): string[] =>
  states.filter(({ summary, health, verdict }) => SAYS_UNKNOWN.has(summary.key) && (health !== "unknown" || verdict === "clear"))
    .map(({ target, health, verdict }) => `${target}: 확인하지 못했다고 하면서 health는 ${health}, verdict는 ${verdict}다`);

/** Read, but too little to judge. The map has a mark of its own for these (src/features/state/placeState.ts). */
const READ_BUT_UNDECIDED = ["requests_stopped", "no_rule", "warming_up", "not_checked_yet"];

/** The places the map marks as "couldn't be checked", as placeState.ts decides it */
export function markedUnread(states: TargetState[], nodes: FlowMap["nodes"]): string[] {
  const isMarked = (state: TargetState | undefined): boolean => {
    if (!state) return true;
    const { health, verdict, reason, summary } = state;
    if (health === "critical" || health === "warning") return false;
    if (SAYS_UNKNOWN.has(summary.key)) return true;
    if (verdict === "insufficient" || verdict === "learning" || (verdict === "unavailable" && READ_BUT_UNDECIDED.includes(reason!))) return false;
    return verdict === "unavailable" || health === "unknown";
  };
  return nodes.filter((node) => node.presence !== "absent" && node.kind !== "client" && isMarked(states.find((one) => one.target === node.id))).map((node) => node.id);
}

/** Does the headline name another number of unread places than the map shows, or say so of all of them? */
export function miscountedUnread({ message: { key, params } }: Headline, states: TargetState[], { nodes }: Pick<FlowMap, "nodes">): string[] {
  if (key !== "headline.some_unread") return [];
  const [said, all, marked] = [Number(params!["unread"]!.value), Number(params!["count"]!.value), markedUnread(states, nodes).length];
  return said === marked && said < all ? [] : [`the headline says ${said} of ${all} places, the map marks ${marked}`];
}

/** Requests a place needs in one of these spans to be called fine. The site is judged by opening it, so it needs none. */
const FINE_REQUESTS = 10;
const FINE_SPANS_SEC = [600, 3600, 10800];

/** Is a place called fine with too few requests to tell? isClosing: only because its problem closes in this very minute. */
export function fineWithFew(input: EngineInput & { now: number }, states: TargetState[], state: EngineState): { target: string; isClosing: boolean }[] {
  const { world, vocabulary, rules, now } = input;
  const byRequests = rules.filter((rule) => rule.decides && readsRequests(rule));
  return states.flatMap(({ target, verdict }) => {
    const kind = world.topology.nodes.find((node) => node.id === target)?.kind;
    const mine = byRequests.filter((rule) => (rule.decides as (string | undefined)[]).includes(kind));
    if (verdict !== "clear" || !mine.length) return [];
    const query = { metric: "http.requests", target };
    const end = readUntil(world, vocabulary, query, now);
    if (FINE_SPANS_SEC.some((span) => readKnown(world, vocabulary, query, end - span, end).sum >= FINE_REQUESTS)) return [];
    const isClosing = mine.some(({ id }) => { const at = state[`${id}|${target}`]?.finding?.resolvedAt; return Boolean(at) && seconds(at!) === now; });
    return [{ target, isClosing }];
  });
}

/** 읽지 못하는 곳의 연결선이 앞서 읽은 요청 수나 실패율을 지금의 값처럼 보이는가 */
export function oldFlows(flows: EdgeFlow[], states: TargetState[]): string[] {
  const isUnread = (target: string) => states.some((one) => one.target === target && SAYS_UNKNOWN.has(one.summary.key));
  return flows.filter(({ edge, perMinute, errorRatio, latencyMs, basis }) => {
    const [from, to] = edge.split(">") as [string, string];
    // 추정한 값은 보내는 쪽에서 빌린 것이라, 받는 쪽만 읽지 못할 때는 지금의 값이다.
    const hasSource = basis === "measured" ? !isUnread(to) : !(isUnread(from) && isUnread(to));
    return !hasSource && [perMinute, errorRatio, latencyMs].some((value) => value !== null);
  }).map(({ edge }) => `${edge}: 읽지 못하는데 연결선에 값이 있다`);
}

/** Does a group say it is only watching while something is open on it or on a place inside it? */
export function quietGroups(states: TargetState[], findings: Finding[], { groups, nodes }: Pick<FlowMap, "groups" | "nodes">): string[] {
  return groups.filter((group) => {
    const places = [group.id, ...nodes.filter((node) => node.groupId === group.id && node.presence !== "absent").map((node) => node.id)];
    const isOpen = findings.some((one) => one.status === "open" && one.foldedAt === null && one.targets.some((target) => places.includes(target)));
    return isOpen && states.some((state) => state.target === group.id && state.summary.key === "summary.group");
  }).map(({ id }) => `${id}: 안에 열린 문제가 있는데 지켜보고 있다고만 한다`);
}

/** Is a road painted slow while no open problem says that the place at its end is slow? */
export const unsaidSlow = (flows: EdgeFlow[], findings: Finding[]): string[] =>
  flows.filter(({ edge, slow }) => slow && !findings.some((one) => one.status === "open" && one.ruleId === "sb-4.slow" && one.targets.includes(edge.split(">")[1]!)))
    .map(({ edge }) => `${edge}: 느리다는 문제가 없는데 연결선은 느리다`);

/** 읽지 못하는 항목의 값이 카드에 지금의 값으로 있는가 */
export function oldCardValues({ target, trends, facts, lists, coverage }: DemoDetail, { items }: ItemRegistry): string[] {
  const isRead = ({ capability, reading }: CoverageRow): boolean => capability === "on" && reading === "ok";
  const namesOf = (rows: CoverageRow[]) => items.filter((item) => rows.some((row) => row.itemId === item.id)).flatMap((item) => item.card);
  // 같은 값을 다른 항목으로 읽고 있으면 지금의 값이다.
  const read = namesOf(coverage.filter(isRead));
  const names = namesOf(coverage.filter((row) => row.capability !== "not_applicable" && !isRead(row))).filter((name) => !read.includes(name));
  const shown = [
    ...trends.filter((one) => one.current !== null).map((one) => one.metric), ...facts.filter((one) => one.value !== null).map((one) => one.fact),
    ...lists.filter((one) => one.groups !== null).map((one) => one.set),
  ];
  return shown.filter((name) => names.includes(name)).map((name) => `${target}: 읽지 못하는데 ${name}의 값이 있다`);
}

/** 돌은 문제라고 하는데 카드의 감시 항목은 모두 괜찮다고 하는가 */
export const silentCards = (states: TargetState[], details: DemoDetail[]): string[] =>
  states.filter((state) => state.verdict === "firing" && !details.find((one) => one.target === state.target)?.coverage.some((row) => row.verdict === "firing"))
    .map(({ target }) => `${target}: 돌에는 문제가 있는데 카드의 감시 항목에는 없다`);
