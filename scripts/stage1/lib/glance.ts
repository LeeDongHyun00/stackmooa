// What may be said beside the headline: how many places are watched, which of them are fine, what could not be read,
// and the last hour of one place. The screen works out none of it by itself. Its meaning stands in docs/stage1/02-data-format.md, chapter 6.

import type { NodeKind } from "../../../docs/stage1/contracts/ingest.ts";
import type { CountedHour, Finding, Glance, Headline, PlaceHour, TargetState, UnreadPlace } from "../../../docs/stage1/contracts/screen.ts";
import { evaluate, readValues } from "./conditions.ts";
import { flowOf } from "./flow.ts";
import { readUpTo } from "./unread.ts";
import { isUnknownPlace, unreadable, unreadSince, type VerdictInput } from "./verdict.ts";
import { expireCoverage, longestStep, readKnown, readUntil, readUsual, type MetricQuery } from "./world.ts";

const HOUR = 3600;
const HALF_HOUR = 1800;
const MINUTE = 60;
/** The place whose hour is shown. The order is fixed, so the chart does not jump from place to place. */
const HOUR_OF: NodeKind[] = ["supabase.data_api", "vercel.functions", "supabase.edge_functions", "supabase.auth"];
/** The rules that know what is too much or too little. Their limits stand in the rule files only. */
const USUAL_RULES = ["sb-4.traffic-up", "sb-4.traffic-down"];
/** Below this those rules have no opinion, and neither has the app. */
const ENOUGH_TO_COMPARE = 100;
/** The place was read, but it can't be judged yet. */
const READ_BUT_UNDECIDED = ["requests_stopped", "no_rule", "warming_up", "not_checked_yet"];

/** Judged, and nothing is wrong or needs a look. */
export const isFine = ({ health, verdict }: TargetState): boolean => health === "ok" && verdict === "clear";

/** The visitors are on the map too, but no rule decides about them. */
const isPlace = ({ world, rules }: Pick<VerdictInput, "world" | "rules">, target: string): boolean =>
  world.topology.nodes.some((node) => node.id === target && rules.some((rule) => rule.decides?.includes(node.kind)));

/** Places with a rule that decides about them. A place that may not exist is not watched. */
export const watchedPlaces = (input: VerdictInput, states: TargetState[]): TargetState[] =>
  states.filter((state) => isPlace(input, state.target) && state.verdict !== "not_applicable" && !isUnknownPlace(input, state.target));

export function unreadPlaces(input: VerdictInput, states: TargetState[]): UnreadPlace[] {
  const isUnread = (state: TargetState) => state.verdict === "unavailable" && (isUnknownPlace(input, state.target) || !READ_BUT_UNDECIDED.includes(state.reason!));
  const kindOf = (target: string) => input.world.topology.nodes.find((node) => node.id === target)!.kind;
  return states.filter((state) => isPlace(input, state.target) && isUnread(state)).map(({ target, reason }) => ({ place: target, reason: reason!, since: unreadSince(input, target, kindOf(target)) }));
}

/** Was the half hour before this time within the limits of the rules that watch for too many and too few requests? */
function isUsual(input: VerdictInput, target: string, kind: NodeKind, now: number): boolean {
  return USUAL_RULES.every((id) => {
    const rule = input.rules.find((one) => one.id === id);
    if (!rule) return false;
    const { values, learning } = readValues({ world: input.world, vocabulary: input.vocabulary, texts: input.texts, rule, kind, target, group: null, now });
    const isEnough = [values["requests"], values["usualRequests"]].every((value) => typeof value === "number" && value >= ENOUGH_TO_COMPARE);
    return !learning && isEnough && rule.levels.every((level) => evaluate(level.when, values) === false);
  });
}

/** The sums of a span cell by cell. Null where not all of a cell was read. */
function readCells({ world, vocabulary }: VerdictInput, asked: MetricQuery, { start, stepSec, count }: { start: number; stepSec: number; count: number }): (number | null)[] {
  return Array.from({ length: count }, (_, i): number | null => {
    const { sum, knownSec } = readKnown(world, vocabulary, asked, start + i * stepSec, start + (i + 1) * stepSec);
    return knownSec >= stepSec ? Math.round(sum) : null;
  });
}

type Node = VerdictInput["world"]["topology"]["nodes"][number];
const stamp = (time: number): string => new Date(time * 1000).toISOString().replace(".000Z", "Z");

/** The first in the fixed order that can be read now */
function firstReadable(input: VerdictInput): Node | undefined {
  const { nodes } = input.world.topology;
  return HOUR_OF.flatMap((kind) => nodes.filter((one) => one.kind === kind && one.presence === "present")).find((one) => unreadable(input, one.id, one.kind) === null);
}

function hourOf(input: VerdictInput, findings: Finding[], node: Node): PlaceHour | null {
  const asked = { metric: "http.requests", target: node.id };
  const newest = readUntil(input.world, input.vocabulary, asked, input.now);
  // After a look back in time the hour holds longer cells beside the minutes. They can't be cut, so all are as long as the longest.
  const stepSec = Math.min(HOUR, Math.max(MINUTE, longestStep(input.world, input.vocabulary, asked, newest - HOUR, newest) ?? MINUTE));
  const end = Math.floor(newest / stepSec) * stepSec;
  const start = end - HOUR;
  const cellsOf = (metric: string) => readCells(input, { metric, target: node.id }, { start, stepSec, count: Math.floor(HOUR / stepSec) });
  const requests = cellsOf("http.requests");
  if (requests.every((value) => value === null)) return null;
  // Requests and failures can come from different reads. A number of failures belongs beside the requests only if it was read for the same time.
  const failed = cellsOf("http.server_errors").filter((_, i) => requests[i] !== null);
  const usual = readUsual(input.world, input.vocabulary, asked, { windowSec: HALF_HOUR, now: end });
  const isTold = findings.some((one) => one.status === "open" && USUAL_RULES.includes(one.ruleId) && one.targets.includes(node.id));
  return {
    place: node.id, start: stamp(start), stepSec, requests,
    failures: failed.includes(null) ? null : failed.reduce<number>((sum, one) => sum + one!, 0),
    usualPerMinute: usual === "learning" ? null : Math.round((usual.value * 10 * MINUTE) / HALF_HOUR) / 10,
    isAsUsual: !isTold && !requests.includes(null) && [end, end - HALF_HOUR].every((time) => isUsual(input, node.id, node.kind, time)),
  };
}

/** The hour up to now. What nobody read stays null; `readTo` tells what can still come. */
function countedHour(input: VerdictInput, findings: Finding[], node: Node): CountedHour | null {
  const { world, vocabulary, now } = input;
  const asked = { metric: "http.requests", target: node.id };
  const readTo = readUpTo(input, asked.metric, node.id);
  if (readTo === -Infinity) return null;
  // The cells can't be cut, so all are as long as the longest. The last one holds now.
  const stepSec = Math.min(HOUR, Math.max(MINUTE, longestStep(world, vocabulary, asked, now - HOUR, now) ?? MINUTE));
  const count = Math.max(2, Math.floor(HOUR / stepSec));
  const start = (Math.ceil(now / stepSec) - count) * stepSec;
  const cellsOf = (metric: string) => readCells(input, { metric, target: node.id }, { start, stepSec, count }).map((one, i) => (start + (i + 1) * stepSec <= readTo ? one : null));
  const requests = cellsOf("http.requests");
  const { usualPerMinute, isAsUsual } = hourOf(input, findings, node) ?? { usualPerMinute: null, isAsUsual: false };
  return { place: node.id, start: stamp(start), stepSec, requests, failed: cellsOf("http.server_errors").map((one, i) => (requests[i] === null ? null : one)), readTo: stamp(readTo), usualPerMinute, isAsUsual };
}

function hoursOf(input: VerdictInput, findings: Finding[]): CountedHour[] {
  const { on } = input.vocabulary.metrics.find((one) => one.name === "http.requests")!;
  return input.world.topology.nodes.filter((node) => node.presence === "present" && on.includes(node.kind)).flatMap((node) => countedHour(input, findings, node) ?? []);
}

/** The places a headline speaks of: those of its problem, or the one it names. */
function spokenOf({ message, detail, link }: Headline, findings: Finding[]): string[] {
  const linked = link?.kind === "finding" ? findings.find((one) => one.id === link.id && one.startedAt === link.openedAt)?.targets ?? [] : link ? [link.target] : [];
  const named = [message, detail].flatMap((one) => Object.values(one?.params ?? {})).flatMap((param) => (param.type === "node" ? [param.value] : []));
  return [...linked, ...named];
}

function ringOf(input: VerdictInput, hours: CountedHour[], headline: Headline, findings: Finding[]): string | null {
  const { nodes } = input.world.topology;
  const inOrder = HOUR_OF.flatMap((kind) => nodes.filter((one) => one.kind === kind).map(({ id }) => id));
  const first = firstReadable(input);
  return [...spokenOf(headline, findings), ...(first ? [first.id] : []), ...inOrder, ...hours.map(({ place }) => place)].find((id) => hours.some(({ place }) => place === id)) ?? null;
}

export function glanceOf(given: VerdictInput, states: TargetState[], findings: Finding[], headline: Headline): Glance {
  const input = { ...given, world: expireCoverage(given.world, given.now) };
  const { edges, nodes } = input.world.topology;
  // The site opens, but the requests that follow fail behind it.
  const onlyOpens = (target: string): boolean => nodes.some((node) => node.id === target && node.kind === "vercel.site")
    && edges.some((edge) => edge.to === target && flowOf(input, edge, states, findings).failing);
  const watched = watchedPlaces(input, states);
  const fine = watched.filter(isFine).map(({ target }) => target);
  const first = firstReadable(input);
  const hours = hoursOf(input, findings);
  return {
    watched: watched.length, fine: fine.filter((target) => !onlyOpens(target)), opens: fine.filter(onlyOpens),
    unread: unreadPlaces(input, states), hour: first ? hourOf(input, findings, first) : null, hours, ring: ringOf(input, hours, headline, findings),
  };
}
