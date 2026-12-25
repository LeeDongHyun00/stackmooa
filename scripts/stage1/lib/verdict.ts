// 대상 하나가 괜찮은지 판단했는가. "문제 없어요"와 "지금은 괜찮아요"를 붙일 조건을 이 파일 한 곳에서 정한다(1-2, 1-3, 1-5).
// 뜻은 docs/stage1/03-rules.md 2장에 있다. 숫자는 모두 가정이고 4단계의 실제 자료로 다시 정한다.

import type { StatusReason, Verdict } from "../../../docs/stage1/contracts/common.ts";
import type { Rule } from "../../../docs/stage1/contracts/rules.ts";
import { isOff, type EngineInput, type EngineState } from "./engine.ts";
import { ROADS } from "./map.ts";
import { allRejected, hasFailingCaller, seen, share, troubleIn, worstOf, type Trouble } from "./seen.ts";
import { lastSeenAt, nearest, readKnown, readUntil, readUsual } from "./world.ts";

const HOUR = 3600;
const DAY = 86400;
const RECENT_SEC = 600;
/** 이만큼 왔어야 하는데 하나도 오지 않았으면 끊긴 것으로 본다. */
const EXPECTED_BEFORE_SILENCE = 20;
/** 이만큼 끊겨 있으면 이제 쓰지 않는 곳으로 본다. 5분 값을 보관하는 기간과 같다. */
const FORGET_SEC = 14 * DAY;
const SILENCE_WINDOWS_SEC = [600, 1800];
const MIN_KNOWN = 0.8;

export interface Judged { verdict: Verdict; reason: StatusReason | null }
export interface VerdictInput extends EngineInput {
  registry: { items: { id: string; mainFor: string[] }[] };
  now: number;
}

/** "문제 없어요"라고 적으면 숫자나 들어오는 연결선의 색과 어긋나는가 */
export function troubleOf(input: VerdictInput, target: string): Trouble | null {
  return worstOf([
    hasFailingCaller(input, target, 300) ? "failed" : null,
    allRejected(seen(input, target, HOUR)) ? "refused" : null,
    ...[300, HOUR].map((windowSec) => troubleIn(seen(input, target, windowSec))),
  ]);
}

/** 실패는 뚜렷한데 그것을 판단할 규칙이 아직 없는가(3-1, 3-2, 3-3). */
function hasUnruledFailure(input: VerdictInput, target: string, kind: string): boolean {
  if (kind === "supabase.database") return hasDatabaseErrors(input, target);
  if (allRejected(seen(input, target, HOUR))) return true;
  const isCounted = isJudgedByRequests(input, kind);
  return [RECENT_SEC, HOUR].some((windowSec) => {
    const { requests, serverErrors, clientErrors } = seen(input, target, windowSec);
    return (clientErrors >= 5 && share(clientErrors, requests) >= 0.5) || (!isCounted && serverErrors >= 5 && share(serverErrors, requests) >= 0.05);
  });
}

/** 중복 저장(23505)은 PC-5가 본다. 나머지 DB 에러를 읽는 규칙은 4단계에 생긴다. */
function hasDatabaseErrors(input: VerdictInput, target: string): boolean {
  const end = readUntil(input.world, input.vocabulary, { metric: "db.errors", target }, input.now);
  const sum = (windowSec: number, dims?: Record<string, string>) => {
    const query = { metric: "db.errors", target, dims };
    return dims ? sumOf(input, query, end - windowSec, end) : readKnown(input.world, input.vocabulary, query, end - windowSec, end).sum;
  };
  const others = (windowSec: number) => sum(windowSec) - sum(windowSec, { sqlstate: "23505" });
  return others(RECENT_SEC) >= 50 || others(HOUR) >= 300;
}

function sumOf(input: VerdictInput, query: { metric: string; target: string; dims?: Record<string, string> | undefined }, from: number, to: number): number {
  const matches = input.world.series.filter((one) => one.metric === query.metric && one.target === query.target
    && Object.entries(query.dims ?? {}).every(([name, value]) => one.dims?.[name] === value));
  const cells = matches.flatMap((one) => one.values.map((value, i) => ({ at: Date.parse(one.start) / 1000 + i * one.stepSec, step: one.stepSec, value: value ?? 0 })));
  return cells.filter((cell) => cell.at >= from && cell.at + cell.step <= to).reduce((total, cell) => total + cell.value, 0);
}

/**
 * 꾸준히 오던 요청이 뚝 끊겼는가(3-6). 평소에도 뜸한 시간이면 끊긴 것이 아니다.
 * 원래 얼마나 오던 곳인지는 마지막 요청이 온 때의 앞 하루로 본다. 끊긴 시간을 넣으면 오래 끊길수록 "원래 뜸한 곳"이 된다.
 */
function hasStopped(input: VerdictInput, target: string): boolean {
  const query = { metric: "http.requests", target };
  const end = readUntil(input.world, input.vocabulary, query, input.now);
  return SILENCE_WINDOWS_SEC.some((windowSec) => {
    const recent = readKnown(input.world, input.vocabulary, query, end - windowSec, end);
    if (recent.sum > 0 || recent.knownSec < windowSec * MIN_KNOWN) return false;
    const usual = readUsual(input.world, input.vocabulary, query, { windowSec, now: input.now, pick: "min" });
    const last = lastSeenAt(input.world, input.vocabulary, query, input.now);
    if (last === null || input.now - last > FORGET_SEC) return false;
    const before = readKnown(input.world, input.vocabulary, query, last - DAY, last);
    const isUsedToBeBusy = share(before.sum, before.knownSec) * windowSec >= EXPECTED_BEFORE_SILENCE;
    // 하루 넘게 끊기면 평소값에도 끊긴 날이 섞이므로 믿지 않는다.
    return usual === "learning" || input.now - last >= DAY ? isUsedToBeBusy : usual.value >= EXPECTED_BEFORE_SILENCE;
  });
}

/** 이 대상의 대표 항목을 지금 읽고 있는가. 읽지 못하면 까닭을 돌려준다. */
export function unreadable(input: VerdictInput, target: string, kind: string): StatusReason | null {
  const main = input.registry.items.find((item) => item.mainFor.includes(kind));
  if (!main) return null;
  const rows = input.world.coverage.filter((one) => one.itemId === main.id);
  const near = nearest(input.world, target, rows.map((one) => one.target))[0];
  const row = rows.find((one) => one.target === near);
  if (!row) return "not_checked_yet";
  const isFine = row.capability === "on" ? row.reading === "ok" : row.capability === "not_applicable";
  return isFine ? null : (row.reason ?? "not_checked_yet");
}

/** Nobody could tell yet whether this place exists. */
export const isUnknownPlace = ({ world }: Pick<VerdictInput, "world">, target: string): boolean =>
  world.topology.nodes.some((node) => node.id === target && node.presence === "unknown");

/** A place that a request decides is looked for in the same log as the Data API. If that can't be read, this is why nobody knows. */
export function whyUnknownPlace(input: VerdictInput, target: string, kind: string): StatusReason {
  const byRequest = ROADS.places.some((one) => one.kind === kind && one.decidedBy === "request");
  return unreadable(input, target, kind) ?? (byRequest ? unreadable(input, target, "supabase.data_api") : null) ?? "not_checked_yet";
}

const rulesFor = (input: VerdictInput, kind: string): Rule[] => input.rules.filter((rule) => (rule.scope.kinds as string[]).includes(kind));
const deciderOf = (input: EngineInput, kind: string): Rule | undefined => input.rules.find((rule) => (rule.decides as string[] | undefined)?.includes(kind));
export const readsRequests = (rule: Rule): boolean => Object.values(rule.values).some((value) => "metric" in value && value.metric === "http.requests");
/**
 * Does the rule that decides about this kind count its requests? A health check only tells that the place answers:
 * it explains no failed request, and it does not tell that people get what they ask for.
 */
export const isJudgedByRequests = (input: EngineInput, kind: string): boolean => {
  const decider = deciderOf(input, kind);
  return decider !== undefined && readsRequests(decider);
};

/** 열린 문제가 없을 때의 판단. 앞의 것이 하나라도 걸리면 clear가 아니다. */
export function judgeTarget(input: VerdictInput, state: EngineState, target: string, kind: string): Judged {
  const unread = unreadable(input, target, kind);
  if (isUnknownPlace(input, target)) return { verdict: "unavailable", reason: whyUnknownPlace(input, target, kind) };
  if (unread) return { verdict: "unavailable", reason: unread };
  if (kind === "client") return { verdict: "not_applicable", reason: "no_rule" };
  if (hasUnruledFailure(input, target, kind)) return { verdict: "unavailable", reason: "no_rule" };
  if (hasStopped(input, target)) return { verdict: "unavailable", reason: "requests_stopped" };
  if (rulesFor(input, kind).some((rule) => isOff(input, rule))) return { verdict: "not_applicable", reason: "rule_off" };
  const decider = deciderOf(input, kind);
  if (!decider) return { verdict: "not_applicable", reason: "no_rule" };
  const entry = state[`${decider.id}|${target}`];
  if (!entry) return { verdict: "unavailable", reason: "not_checked_yet" };
  // firing인데 화면에 문제가 없으면 다른 문제가 덮은 것이다. 이때도 "이상 없음"이라고 하지 않는다.
  return { verdict: entry.verdict, reason: entry.reason };
}
