// What the timeline says when a place shows up or goes away. Compares the map before and after new messages.

import type { IsoTime } from "../../../docs/stage1/contracts/common.ts";
import type { EventKind, FlowNode, MonitorEvent } from "../../../docs/stage1/contracts/ingest.ts";
import { ROADS, type MapMemory } from "./map.ts";

/** A request may show up in the log this much later than it came. */
const LOG_LAG_MS = 600 * 1000;

function event(kind: EventKind, message: string, target: string, at: IsoTime): MonitorEvent {
  const sourceId = `${target}@${Date.parse(at) / 1000}`;
  return {
    type: "event", id: `${kind}:${sourceId}`, kind, sourceId, at, endAt: at, target, itemId: null, severity: "info", confidence: "confirmed",
    message: { key: message, params: { node: { type: "node", value: target } } },
  };
}

const readsOf = (memory: MapMemory, node: FlowNode): IsoTime[] =>
  (ROADS.places.find((one) => one.kind === node.kind)?.collectors ?? []).flatMap((one) => memory[node.groupId!]?.reads[one]?.newest ?? []);

/** An old part of the look-back that arrives late is not news: what was read as "none" had only missed it. */
function isFromBefore(memory: MapMemory, node: FlowNode, at: IsoTime): boolean {
  return Date.parse(at) < Math.min(...readsOf(memory, node).map((one) => Date.parse(one))) - LOG_LAG_MS;
}

/** Gone since the newest list that misses it, whatever order the lists came in and whatever else came with them. */
const goneAt = (memory: MapMemory, node: FlowNode): IsoTime => readsOf(memory, node).reduce((a, b) => (Date.parse(b) > Date.parse(a) ? b : a));

interface Known { nodes: FlowNode[]; memory: MapMemory }

/**
 * A place is new only if the app knew before that it was not there. While the app looks back for the first time it does not know yet,
 * so everything it finds then was there all along and is not news.
 */
export function placeEvents(before: Known, after: Known): MonitorEvent[] {
  return after.nodes.flatMap((node): MonitorEvent[] => {
    const old = before.nodes.find((one) => one.id === node.id)?.presence;
    if (old === "absent" && node.presence === "present") {
      const byRequest = ROADS.places.find((one) => one.kind === node.kind)?.decidedBy === "request";
      const at = byRequest ? node.firstSeenAt! : node.lastSeenAt!;
      if (isFromBefore(before.memory, node, at)) return [];
      return [event("place.first_seen", byRequest ? "event.place.first_seen" : "event.place.added", node.id, at)];
    }
    return old === "present" && node.presence === "absent" ? [event("place.gone", "event.place.gone", node.id, goneAt(after.memory, node))] : [];
  });
}
