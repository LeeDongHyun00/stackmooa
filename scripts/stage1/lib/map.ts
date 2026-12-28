// Works out the map (places and roads) from what the collectors have seen. The rules are data: docs/stage1/registry/roads.json.
// The result depends only on the set of messages. Parts, late messages, repeats and any order give the same map.

import type { IsoTime, Label, NodeId } from "../../../docs/stage1/contracts/common.ts";
import type { Caller, FlowEdge, FlowGroup, FlowNode, MonitorEvent, NodeKind, Presence, Provider, TopologyUpdate } from "../../../docs/stage1/contracts/ingest.ts";
import type { PlaceEntry, RoadEntry, RoadRegistry } from "../../../docs/stage1/contracts/registry.ts";
import { TOLERATED_SEC } from "./clock.ts";
import { readJson } from "./load.ts";

export const ROADS: RoadRegistry = readJson("registry/roads.json");

export interface SeenSpan { first: IsoTime; last: IsoTime }
interface Reads { newest: IsoTime; before: IsoTime | null }
interface Named { asOf: IsoTime; label: Label; region: string | null }

/** Everything known about one project. Same content as topology_seen and topology_read in schema.sql. */
export interface GroupMemory {
  id: string;
  provider: Provider;
  named: Named | null;
  /** By place kind. */
  places: Partial<Record<NodeKind, SeenSpan>>;
  /** By place kind and caller. */
  calls: Partial<Record<NodeKind, Partial<Record<Caller, SeenSpan>>>>;
  /** The two newest complete reads of each collector. */
  reads: Record<string, Reads>;
}
export type MapMemory = Record<string, GroupMemory>;

export interface FlowMap { groups: FlowGroup[]; nodes: FlowNode[]; edges: FlowEdge[] }

const CLIENT: NodeKind = "client";
/** A log that is a little behind the counts is not missing. It will answer in a moment. */
const LOG_LATE_MS = 3600 * 1000;
/** So long after a deployment the look at it may take. Until then the answer from before it stays. */
const LOOK_SEC = 600;
const PROVIDERS: Provider[] = ["vercel", "supabase"];

// ── Merging messages ────────────────────────────────────────────────

const earlier = (a: IsoTime, b: IsoTime): IsoTime => (Date.parse(a) <= Date.parse(b) ? a : b);
const later = (a: IsoTime, b: IsoTime): IsoTime => (Date.parse(a) >= Date.parse(b) ? a : b);
const isAfter = (a: IsoTime, b: IsoTime): boolean => Date.parse(a) > Date.parse(b);

const widen = (before: SeenSpan | undefined, first: IsoTime, last: IsoTime): SeenSpan =>
  (before ? { first: earlier(before.first, first), last: later(before.last, last) } : { first, last });

function addRead(before: Reads | undefined, asOf: IsoTime): Reads {
  const times = [before?.newest, before?.before, asOf].filter((one): one is IsoTime => Boolean(one));
  const newestFirst = [...new Set(times.map((one) => Date.parse(one)))].sort((a, b) => b - a).map((time) => times.find((one) => Date.parse(one) === time)!);
  return { newest: newestFirst[0]!, before: newestFirst[1] ?? null };
}

/** The newest name wins. Two names of the same second are told apart by their text, so the order of arrival does not matter. */
function nameOf(before: Named | null, { asOf, group }: TopologyUpdate): Named | null {
  if (!group.label) return before;
  const given = { asOf, label: group.label, region: group.region ?? null };
  if (!before || isAfter(asOf, before.asOf)) return given;
  return Date.parse(asOf) === Date.parse(before.asOf) && JSON.stringify([given.label, given.region]) > JSON.stringify([before.label, before.region]) ? given : before;
}

const nothingYet = (id: string, provider: Provider): GroupMemory => ({ id, provider, named: null, places: {}, calls: {}, reads: {} });

/** A project that the user connected is on the map before anybody has read it. Otherwise nobody would miss it. */
export const withProject = (memory: MapMemory, id: string, provider: Provider): MapMemory => (memory[id] ? memory : { ...memory, [id]: nothingYet(id, provider) });

export function remembered(memory: MapMemory, message: TopologyUpdate): MapMemory {
  const { group, collector, asOf, complete } = message;
  const before: GroupMemory = memory[group.id] ?? nothingYet(group.id, group.provider);
  const byProject = ROADS.places.filter((one) => one.decidedBy === "project" && one.provider === group.provider).map(({ kind }) => ({ kind, firstSeenAt: asOf, lastSeenAt: asOf }));
  const places = [...byProject, ...message.places].reduce((all, { kind, firstSeenAt, lastSeenAt }) => ({ ...all, [kind]: widen(all[kind], firstSeenAt, lastSeenAt) }), before.places);
  const calls = message.calls.reduce((all, { caller, to, firstSeenAt, lastSeenAt }) =>
    ({ ...all, [to]: { ...all[to], [caller]: widen(all[to]?.[caller], firstSeenAt, lastSeenAt) } }), before.calls);
  const reads = complete ? { ...before.reads, [collector]: addRead(before.reads[collector], asOf) } : before.reads;
  return { ...memory, [group.id]: { ...before, named: nameOf(before.named, message), places, calls, reads } };
}

// ── Places ──────────────────────────────────────────────────────────

/** A place that was called is there, even if only the call was reported. */
function seenSpan({ places, calls }: GroupMemory, kind: NodeKind): SeenSpan | undefined {
  return Object.values(calls[kind] ?? {}).reduce<SeenSpan | undefined>((all, one) => widen(all, one.first, one.last), places[kind]);
}

/** now in seconds. "Not in use" is an answer from the past: if nobody could look again for too long, it is not known any more. */
function presenceOf(group: GroupMemory, place: PlaceEntry, now: number | null, events: MonitorEvent[]): Presence {
  const found = presenceSeen(group, place);
  return found === "absent" && now !== null && isTooOld(group, place, now, events) ? "unknown" : found;
}

const aliasOf = (id: string): string | undefined => id.split("@").at(-1);

/** What was read of a deployment says nothing about the next one. If nobody could look at that one, it is not known what it has. */
function isTooOld({ id, reads }: GroupMemory, { collectors, absentForSec, absentUntil, absentWhile }: PlaceEntry, now: number, events: MonitorEvent[]): boolean {
  const readAt = (collector: string | null): number[] => (collector && reads[collector] ? [Date.parse(reads[collector].newest) / 1000] : []);
  const changes = events.filter((one) => one.kind === absentUntil && aliasOf(one.target) === aliasOf(id)).map((one) => Date.parse(one.at) / 1000);
  // Whoever reads the project hears of the next deployment. If nobody can read that either, there may have been one.
  const isForgotten = (read: number) => absentForSec !== null && now - Math.max(read, ...readAt(absentWhile)) > absentForSec;
  // A time ahead of the clock was written by a wrong one, and says nothing about how long ago it was.
  const isAhead = (read: number) => read - now > TOLERATED_SEC;
  return collectors.flatMap(readAt).some((read) => isForgotten(read) || isAhead(read) || changes.some((at) => at > read && now - at > LOOK_SEC));
}

function presenceSeen(group: GroupMemory, { kind, decidedBy, collectors }: PlaceEntry): Presence {
  if (decidedBy === "always" || decidedBy === "project") return "present";
  const seen = seenSpan(group, kind);
  const reads = collectors.map((collector) => group.reads[collector]);
  if (!seen) return reads.every(Boolean) ? "absent" : "unknown";
  // Silence never takes a place away. Only the provider's own list can, when two complete reads in a row miss it.
  const isGone = decidedBy === "list" && reads.every((one) => one?.before && isAfter(one.before, seen.last));
  return isGone ? "absent" : "present";
}

/** "vercel@r1" and "supabase.data_api" give "data_api@r1". */
const idOf = (kind: NodeKind, groupId: string): NodeId => `${kind.split(".").at(-1)}@${groupId.split("@").at(-1)}`;

function nodeOf(group: GroupMemory, place: PlaceEntry, now: number | null, events: MonitorEvent[]): FlowNode {
  const seen = seenSpan(group, place.kind);
  return {
    id: idOf(place.kind, group.id), kind: place.kind, groupId: group.id, label: { key: `node.${place.kind}` }, presence: presenceOf(group, place, now, events),
    ...(seen ? { firstSeenAt: seen.first, lastSeenAt: seen.last } : {}),
  };
}

const groupOf = ({ id, provider, named }: GroupMemory): FlowGroup =>
  ({ id, provider, label: named?.label ?? { key: `node.group.${provider}` }, ...(named?.region ? { region: named.region } : {}) });

// ── Roads ───────────────────────────────────────────────────────────

const isOnMap = ({ presence }: FlowNode): boolean => presence !== "absent";

const kindOfCaller = (caller: Caller): NodeKind | null => ROADS.callers.find((one) => one.caller === caller)?.place ?? null;
/** The kinds of place that run the owner's code. A caller without a label must be one of them. */
const PROGRAMS: NodeKind[] = [...new Set(ROADS.callers.flatMap(({ place }) => (place && place !== CLIENT ? [place] : [])))];

const providerOf = (kind: NodeKind): Provider | null => ROADS.places.find((one) => one.kind === kind)?.provider ?? null;

/** Two projects of the same provider do not share roads. */
const canMeet = (from: FlowNode, to: FlowNode): boolean =>
  !from.groupId || !to.groupId || from.groupId === to.groupId || providerOf(from.kind) !== providerOf(to.kind);

/** Where a request without a label may come from: every place with the owner's code that may exist and can reach this one. */
export const programsFor = (nodes: FlowNode[], to: FlowNode): FlowNode[] =>
  nodes.filter((node) => PROGRAMS.includes(node.kind) && isOnMap(node) && canMeet(node, to));

/** The only place such a request can come from. Null if there are more, or if it is not known whether that place exists. */
function onlyProgram(nodes: FlowNode[], to: FlowNode): FlowNode | null {
  const programs = programsFor(nodes, to);
  return programs.length === 1 && programs[0]!.presence === "present" ? programs[0]! : null;
}

const labelledFrom = (kind: NodeKind): Caller[] => ROADS.callers.map(({ caller }) => caller).filter((caller) => kindOfCaller(caller) === kind);

/** The callers whose requests travel on the road between these places. */
export const callersFrom = (nodes: FlowNode[], from: FlowNode, to: FlowNode): Caller[] =>
  (onlyProgram(nodes, to)?.id === from.id ? [...labelledFrom(from.kind), "unknown"] : labelledFrom(from.kind));

/** All callers of a place, those of one kind of sender together. */
export function callerGroups(nodes: FlowNode[], to: FlowNode): Caller[][] {
  const only = onlyProgram(nodes, to)?.kind;
  const kinds = [...new Set(ROADS.callers.flatMap(({ place }) => place ?? []))];
  return [...kinds.map((kind): Caller[] => (kind === only ? [...labelledFrom(kind), "unknown"] : labelledFrom(kind))), ...(only ? [] : [["unknown"] as Caller[]])];
}

/** Two projects with functions carry the same label. The log does not say which of them asked. */
export const hasTwin = (nodes: FlowNode[], from: FlowNode, to: FlowNode): boolean =>
  nodes.some((node) => node.kind === from.kind && node.id !== from.id && isOnMap(node) && canMeet(node, to));

export const roadEntry = (nodes: FlowNode[], edge: Pick<FlowEdge, "from" | "to">): RoadEntry | undefined => {
  const kindOf = (id: string) => nodes.find((node) => node.id === id)?.kind;
  return ROADS.roads.find((road) => road.from === kindOf(edge.from) && road.to === kindOf(edge.to));
};

type Found = Pick<FlowEdge, "evidence" | "firstSeenAt" | "lastSeenAt">;

/** A road that needs a request to be seen. Null if nothing speaks for it. */
function calledRoad(memory: MapMemory, nodes: FlowNode[], from: FlowNode, to: FlowNode): Found | null {
  const group = memory[to.groupId!]!;
  const calls = group.calls[to.kind] ?? {};
  const mine = ROADS.callers.filter(({ place }) => place === from.kind).flatMap(({ caller }) => calls[caller] ?? []);
  const seen = mine.reduce<SeenSpan | undefined>((all, one) => widen(all, one.first, one.last), undefined);
  if (seen) return { evidence: hasTwin(nodes, from, to) ? "assumed" : "observed", firstSeenAt: seen.first, lastSeenAt: seen.last };
  if (calls.unknown && programsFor(nodes, to).includes(from)) return { evidence: "assumed", firstSeenAt: calls.unknown.first, lastSeenAt: calls.unknown.last };
  // The place is in use but the log that says who asked has not answered for that time: most likely the users. Withdrawn when the log answers.
  const read = group.reads[ROADS.callsFrom]?.newest;
  const isLogMissing = !read || (to.lastSeenAt !== undefined && Date.parse(to.lastSeenAt) - Date.parse(read) > LOG_LATE_MS);
  return from.kind === CLIENT && to.presence === "present" && !Object.keys(calls).length && isLogMissing ? { evidence: "assumed" } : null;
}

function edgeOf(memory: MapMemory, nodes: FlowNode[], road: RoadEntry, from: FlowNode, to: FlowNode): FlowEdge[] {
  const found = road.when === "always" ? { evidence: road.evidence } : calledRoad(memory, nodes, from, to);
  if (!found) return [];
  const isSure = from.presence === "present" && to.presence === "present";
  return [{ id: `${from.id}>${to.id}`, from: from.id, to: to.id, ...found, evidence: isSure ? found.evidence : "assumed" }];
}

/** Has any "not in use" become too old at this time? */
export const isMapOld = (memory: MapMemory, now: number, events: MonitorEvent[]): boolean =>
  Object.values(memory).some((group) => ROADS.places.some((place) => place.provider === group.provider && isTooOld(group, place, now, events)));

/** now: the time of the screen, in seconds. Without it "not in use" is taken as it was read. */
export function mapOf(memory: MapMemory, now: number | null = null, events: MonitorEvent[] = []): FlowMap {
  const groups = Object.values(memory).toSorted((a, b) => PROVIDERS.indexOf(a.provider) - PROVIDERS.indexOf(b.provider) || (a.id < b.id ? -1 : 1));
  const client: FlowNode = { id: CLIENT, kind: CLIENT, groupId: null, label: { key: `node.${CLIENT}` }, presence: "present" };
  const nodes = [client, ...groups.flatMap((group) => ROADS.places.filter((place) => place.provider === group.provider).map((place) => nodeOf(group, place, now, events)))];
  const shown = nodes.filter(isOnMap);
  const edges = ROADS.roads.flatMap((road) => shown.filter((one) => one.kind === road.from).flatMap((from) =>
    shown.filter((one) => one.kind === road.to && canMeet(from, one)).flatMap((to) => edgeOf(memory, nodes, road, from, to))));
  return { groups: groups.map(groupOf), nodes, edges };
}
