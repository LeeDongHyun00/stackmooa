// What the timeline says when a place shows up or goes away. Compares the map before and after new messages.

import type { IsoTime } from "../../../docs/stage1/contracts/common.ts";
import type { EventKind, FlowNode, MonitorEvent } from "../../../docs/stage1/contracts/ingest.ts";
import { ROADS } from "./map.ts";

function event(kind: EventKind, message: string, target: string, at: IsoTime): MonitorEvent {
  const sourceId = `${target}@${Date.parse(at) / 1000}`;
  return {
    type: "event", id: `${kind}:${sourceId}`, kind, sourceId, at, endAt: at, target, itemId: null, severity: "info", confidence: "confirmed",
    message: { key: message, params: { node: { type: "node", value: target } } },
  };
}

/**
 * A place is new only if the app knew before that it was not there. While the app looks back for the first time it does not know yet,
 * so everything it finds then was there all along and is not news.
 */
export function placeEvents(before: FlowNode[], after: FlowNode[], asOf: IsoTime): MonitorEvent[] {
  return after.flatMap((node): MonitorEvent[] => {
    const old = before.find((one) => one.id === node.id)?.presence;
    if (old === "absent" && node.presence === "present") {
      const byRequest = ROADS.places.find((one) => one.kind === node.kind)?.decidedBy === "request";
      return [byRequest ? event("place.first_seen", "event.place.first_seen", node.id, node.firstSeenAt!) : event("place.first_seen", "event.place.added", node.id, node.lastSeenAt!)];
    }
    return old === "present" && node.presence === "absent" ? [event("place.gone", "event.place.gone", node.id, asOf)] : [];
  });
}
