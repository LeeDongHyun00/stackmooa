import type { TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";

const WEIGHT = { critical: 2, warning: 1, info: 0 } as const;

/** The order in which events give up their place in the line: the least serious first, of those the oldest. The newest of all goes last. */
export function leavingOrder(events: readonly TimelineEntry[]): string[] {
  const [newest, ...rest] = events;
  return newest ? [...rest.toReversed().toSorted((a, b) => WEIGHT[a.severity] - WEIGHT[b.severity]).map((one) => one.id), newest.id] : [];
}

/** Which events stay in a line of this width. `restWidth` is kept free for the count as soon as one has to go, or when others were `leftOut` before. */
export function fitting(events: readonly TimelineEntry[], widthOf: (id: string) => number, room: number, restWidth: number, leftOut = 0): Set<string> {
  const stay = new Set(events.map((one) => one.id));
  const total = (): number => [...stay].reduce((sum, id) => sum + widthOf(id), leftOut > 0 || stay.size < events.length ? restWidth : 0);
  for (const id of leavingOrder(events)) {
    if (stay.size <= 1 || total() <= room) break;
    stay.delete(id);
  }
  return stay;
}
