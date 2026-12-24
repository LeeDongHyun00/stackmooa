// Works out the map (places and roads) from what the collectors have seen. The rules are data: docs/stage1/registry/roads.json.
// The result depends only on the set of messages. Parts, late messages, repeats and any order give the same map.

import type { IsoTime, Label, NodeId } from "../../../docs/stage1/contracts/common.ts";
import type { Caller, FlowEdge, FlowGroup, FlowNode, NodeKind, Presence, Provider, TopologyUpdate } from "../../../docs/stage1/contracts/ingest.ts";
import type { PlaceEntry, RoadEntry, RoadRegistry } from "../../../docs/stage1/contracts/registry.ts";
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

export function remembered(memory: MapMemory, message: TopologyUpdate): MapMemory {
  const { group, collector, asOf, complete } = message;
  const before: GroupMemory = memory[group.id] ?? { id: group.id, provider: group.provider, named: null, places: {}, calls: {}, reads: {} };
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

function presenceOf(group: GroupMemory, { kind, decidedBy, collectors }: PlaceEntry): Presence {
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

function nodeOf(group: GroupMemory, place: PlaceEntry): FlowNode {
  const seen = seenSpan(group, place.kind);
  return {
    id: idOf(place.kind, group.id), kind: place.kind, groupId: group.id, label: { key: `node.${place.kind}` }, presence: presenceOf(group, place),
    ...(seen ? { firstSeenAt: seen.first, lastSeenAt: seen.last } : {}),
  };
}

const groupOf = ({ id, provider, named }: GroupMemory): FlowGroup =>
  ({ id, provider, label: named?.label ?? { key: `node.group.${provider}` }, ...(named?.region ? { region: named.region } : {}) });

// ── Roads ───────────────────────────────────────────────────────────

const isOnMap = ({ presence }: FlowNode): boolean => presence !== "absent";

const kindOfCaller = (caller: Caller): NodeKind | null => ROADS.callers.find((one) => one.caller === caller)?.place ?? null;
/** The kinds of place that run the owner's code. A caller without a label must be one of them. */
const PROGRAMS = [...new Set(ROADS.callers.flatMap(({ place }) => (place && place !== CLIENT ? [place] : [])))];

/** Where a caller without a label may come from: the kinds of functions that are on the map. */
export const programsOn = (nodes: FlowNode[]): NodeKind[] => PROGRAMS.filter((kind) => nodes.some((node) => node.kind === kind && isOnMap(node)));

/** The callers whose requests travel on roads that start at this kind of place. */
export function callersFrom(nodes: FlowNode[], from: NodeKind): Caller[] {
  const programs = programsOn(nodes);
  const labelled = ROADS.callers.map(({ caller }) => caller).filter((caller) => kindOfCaller(caller) === from);
  return programs.length === 1 && programs[0] === from ? [...labelled, "unknown"] : labelled;
}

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
  if (seen) return { evidence: "observed", firstSeenAt: seen.first, lastSeenAt: seen.last };
  if (calls.unknown && programsOn(nodes).includes(from.kind)) return { evidence: "assumed", firstSeenAt: calls.unknown.first, lastSeenAt: calls.unknown.last };
  // The place is in use but the log that says who asked has not answered for that time: most likely the users. Withdrawn when the log answers.
  const read = group.reads[ROADS.callsFrom]?.newest;
  const isLogMissing = !read || (to.lastSeenAt !== undefined && isAfter(to.lastSeenAt, read));
  return from.kind === CLIENT && to.presence === "present" && !Object.keys(calls).length && isLogMissing ? { evidence: "assumed" } : null;
}

function edgeOf(memory: MapMemory, nodes: FlowNode[], road: RoadEntry, from: FlowNode, to: FlowNode): FlowEdge[] {
  const found = road.when === "always" ? { evidence: road.evidence } : calledRoad(memory, nodes, from, to);
  if (!found) return [];
  const isSure = from.presence === "present" && to.presence === "present";
  return [{ id: `${from.id}>${to.id}`, from: from.id, to: to.id, ...found, evidence: isSure ? found.evidence : "assumed" }];
}

/** Two projects of the same provider do not share roads. */
const canMeet = (memory: MapMemory, from: FlowNode, to: FlowNode): boolean =>
  !from.groupId || !to.groupId || from.groupId === to.groupId || memory[from.groupId]!.provider !== memory[to.groupId]!.provider;

export function mapOf(memory: MapMemory): FlowMap {
  const groups = Object.values(memory).toSorted((a, b) => PROVIDERS.indexOf(a.provider) - PROVIDERS.indexOf(b.provider) || (a.id < b.id ? -1 : 1));
  const client: FlowNode = { id: CLIENT, kind: CLIENT, groupId: null, label: { key: `node.${CLIENT}` }, presence: "present" };
  const nodes = [client, ...groups.flatMap((group) => ROADS.places.filter((place) => place.provider === group.provider).map((place) => nodeOf(group, place)))];
  const shown = nodes.filter(isOnMap);
  const edges = ROADS.roads.flatMap((road) => shown.filter((one) => one.kind === road.from).flatMap((from) =>
    shown.filter((one) => one.kind === road.to && canMeet(memory, from, one)).flatMap((to) => edgeOf(memory, nodes, road, from, to))));
  return { groups: groups.map(groupOf), nodes, edges };
}
