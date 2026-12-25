// What a road says: its look, its sign, the words beside it and its values in full. Knows nothing about positions.
// The map, the opened road and the table all read it from here, so they cannot disagree.

import type { EdgeFlow, HomeSnapshot, RoadProblem } from "../../../docs/stage1/contracts/screen.ts";
import type { FlowEdge } from "../../../docs/stage1/contracts/ingest.ts";
import type { Speech } from "../../i18n/texts.ts";
import { placeState } from "../state/placeState.ts";
import type { LabelLine } from "./labels.ts";
import type { SignKind } from "./signs.ts";

/** unsure: may not exist. blind: nothing at all could be read. */
export type RoadLook = "unsure" | "blind" | "plain" | "slow" | "failing";

export interface RoadContent {
  id: string;
  from: string;
  to: string;
  look: RoadLook;
  sign: SignKind | null;
  label: LabelLine[];
  /** What is wrong on it, for a list. A problem has its own period, so its number carries it. */
  trouble: string | null;
  /** Something is wrong on it, so the others step back. */
  isLoud: boolean;
  /** "Users → Site" */
  name: string;
  volume: string;
  failed: string;
  latency: string;
  /** Said when the road is only our best guess */
  assumed: string | null;
  /** Where the requests of this road fail, if not at its own end */
  failedWhere: string | null;
  /** How long the values were counted, in seconds */
  windowSec: number;
}

/** Nothing could be read, so every road looks the same and says so once. */
export const isBlind = ({ nodes, states }: HomeSnapshot): boolean => {
  const judged = nodes.filter((one) => one.kind !== "client" && one.presence !== "absent");
  return judged.length > 0 && judged.every((one) => placeState(one.kind, states.find((state) => state.target === one.id)).mark === "unknown");
};

const quiet = (text: string): LabelLine => ({ text, isLoud: false });
const loud = (text: string): LabelLine => ({ text, isLoud: true });

const over = ({ t }: Speech, value: string, windowSec: number | null): string =>
  windowSec === null ? value : t("home.value_over", { value: { type: "text", value }, duration: { type: "duration", value: windowSec } });

/** Shares are written as a share. A count needs the name of what was counted. */
function problemWords(snapshot: HomeSnapshot, { findingId, value }: RoadProblem, speech: Speech): { short: string; long: string } {
  const { t, say, show } = speech;
  if (value.type === "percent") return { short: t("home.road_failed", { ratio: value }), long: show(value) };
  const evidence = snapshot.findings.find((one) => one.id === findingId && one.status === "open")?.evidence[0];
  const words = evidence ? `${say(evidence.label)} ${show(value)}` : show(value);
  return { short: words, long: words };
}

/** A road that stays open carries no number, so only its basis tells whether it could be read. */
const isUnreadLasting = ({ lasting, basis }: EdgeFlow): boolean => lasting === true && basis === "unknown";

function volumeOf(flow: EdgeFlow, { t }: Speech): string {
  const { perMinute, basis, lasting } = flow;
  if (isUnreadLasting(flow)) return t("home.road_unknown");
  if (lasting) return t("home.guide_open");
  if (perMinute === null) return t("home.count_unknown");
  return t(basis === "estimated" ? "home.per_minute_estimated" : "ui.per_minute", { count: { type: "count", value: perMinute } });
}

function failedOf(snapshot: HomeSnapshot, { failing, problem, errorRatio, counts }: EdgeFlow, speech: Speech): string {
  const { t, show } = speech;
  if (failing && problem) {
    const long = over(speech, problemWords(snapshot, problem, speech).long, problem.windowSec);
    return problem.counts ? `${long} · ${countsText(problem.counts, speech)}` : long;
  }
  if (errorRatio === null) return t(failing ? "home.road_some_failed" : "home.road_unknown");
  const share = show({ type: "percent", value: errorRatio });
  return counts && counts.part > 0 ? `${share} · ${countsText(counts, speech)}` : share;
}

export const countsText = ({ part, of }: { part: number; of: number }, { t }: Speech): string =>
  t("home.counts", { failed: { type: "count", value: part }, count: { type: "count", value: of } });

function latencyOf({ slow, problem, latencyMs }: EdgeFlow, speech: Speech): string {
  if (slow && problem?.value.type === "ms") return over(speech, speech.show(problem.value), problem.windowSec);
  return latencyMs === null ? speech.t("home.road_unknown") : speech.show({ type: "ms", value: latencyMs });
}

/** The place behind this one where its requests fail. Only a site passes them on. */
function failingBehind({ edges, flows }: HomeSnapshot, { to }: FlowEdge): string | null {
  return edges.find((one) => one.from === to && flows.some((flow) => flow.edge === one.id && flow.failing))?.to ?? null;
}

function signOf(flow: EdgeFlow | undefined, blind: boolean, isAsking: boolean): SignKind | null {
  if (blind) return null;
  if (!flow || isUnreadLasting(flow) || (flow.perMinute === null && !flow.lasting)) return isAsking ? "unknown" : null;
  if (flow.failing) return "failing";
  if (flow.lasting) return "lasting";
  if (flow.slow) return "slow";
  // Nobody came: a road without a sign.
  return flow.perMinute === 0 ? null : "ok";
}

function roadOf(snapshot: HomeSnapshot, edge: FlowEdge, blind: boolean, speech: Speech): RoadContent {
  const { t, nameOf } = speech;
  const flow = snapshot.flows.find((one) => one.edge === edge.id);
  const isThere = (id: string): boolean => snapshot.nodes.find((one) => one.id === id)?.presence === "present";
  const isUnsure = edge.evidence === "assumed" || !isThere(edge.from) || !isThere(edge.to);
  const hasCount = flow !== undefined && flow.perMinute !== null;
  // A doubtful road into a place that is there: what comes from it is missing in the sum, so it says so.
  const isAsking = !blind && (!isUnsure || (isThere(edge.to) && snapshot.nodes.find((one) => one.id === edge.from)?.kind !== "client"));
  const behind = flow?.failing && flow.errorRatio === null ? failingBehind(snapshot, edge) : null;
  const node = behind === null ? null : ({ node: { type: "node", value: behind } } as const);
  const volume = flow ? volumeOf(flow, speech) : t("home.count_unknown");
  const wrong = (): LabelLine[] => {
    if (blind || !flow || (!flow.failing && !flow.slow)) return [];
    if (flow.failing && flow.problem) return [loud(problemWords(snapshot, flow.problem, speech).short)];
    if (flow.failing && flow.errorRatio !== null) return [loud(t("home.road_failed", { ratio: { type: "percent", value: flow.errorRatio } }))];
    if (flow.failing) return [loud(t("home.road_some_failed")), ...(node ? [quiet(t("home.road_failed_at", node))] : [])];
    const latency = flow.problem?.value.type === "ms" ? flow.problem.value : flow.latencyMs === null ? null : ({ type: "ms", value: flow.latencyMs } as const);
    return latency ? [loud(t("home.road_slow", { latency }))] : [];
  };
  const troubles = wrong();
  const worst = troubles.find((line) => line.isLoud)?.text;
  // The road's own latency is counted as long as the road. Only a number of the problem has the period of the problem.
  const ofProblem = flow?.failing || flow?.problem?.value.type === "ms" ? flow.problem : null;
  // An open connection that was read needs no words: its sign says it.
  const isOpen = flow?.lasting === true && !isUnreadLasting(flow);
  const said = blind ? t("home.road_unknown") : !isOpen && (hasCount || isAsking) ? volume : null;
  return {
    id: edge.id, from: edge.from, to: edge.to,
    look: blind && !isUnsure ? "blind" : isUnsure ? "unsure" : flow?.failing && (flow.errorRatio !== null || flow.lasting) ? "failing" : flow?.slow ? "slow" : "plain",
    sign: signOf(flow, blind, isAsking),
    label: [...troubles, ...(said ? [quiet(said)] : [])],
    trouble: worst === undefined ? null : over(speech, worst, ofProblem?.windowSec ?? null),
    isLoud: Boolean(flow?.failing || flow?.slow),
    name: `${nameOf(edge.from)} → ${nameOf(edge.to)}`,
    volume: blind ? t("home.road_unknown") : volume,
    failed: flow ? failedOf(snapshot, flow, speech) : t("home.road_unknown"),
    latency: flow ? latencyOf(flow, speech) : t("home.road_unknown"),
    assumed: isUnsure ? t("flow.assumed") : null,
    failedWhere: node ? t("home.failed_from", node) : null,
    windowSec: flow?.windowSec ?? 300,
  };
}

export function roadsOf(snapshot: HomeSnapshot, speech: Speech): RoadContent[] {
  const blind = isBlind(snapshot);
  const shown = new Set(snapshot.nodes.filter((one) => one.presence !== "absent").map((one) => one.id));
  const roads = snapshot.edges.filter(({ from, to }) => shown.has(from) && shown.has(to)).map((edge) => roadOf(snapshot, edge, blind, speech));
  // Two roads into one slow place share its value. The first one says it, the others keep their own number.
  return roads.map((road, i) => (road.look === "slow" && roads.findIndex((one) => one.look === "slow" && one.to === road.to) < i ? { ...road, label: road.label.filter((one) => !one.isLoud) } : road));
}

/** A road for the ear: from where to where, then every value with its name. */
export const roadWords = ({ name, volume, failed, failedWhere, latency, assumed }: RoadContent, { t }: Speech): string =>
  [name, `${t("flow.column.volume")}: ${volume}`, `${t("flow.column.failed")}: ${failed}`, failedWhere, `${t("flow.column.latency")}: ${latency}`, assumed].filter(Boolean).join(", ");
