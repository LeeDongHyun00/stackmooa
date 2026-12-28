// How the map comes: the small ring from the corner lies down and becomes the ring of its place, the other rings come out of it, things rise and roads run.
// What moves and when stands in arrival.css. Here is only where the rings start, and for how long the map is on its way.

import { type CSSProperties, type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import { FLAT } from "./path.ts";

/** A ring seen from above: its middle from the top left of the map, and its outer radius, in CSS pixels */
export interface RingAt { x: number; y: number; R: number }

export interface Arrival {
  ring: RingAt;
  /** The first time ever the rings may take a second. Afterwards nobody waits for them. */
  isFirst: boolean;
  /** The window isn't seen yet: the ring stands where the small one is and nothing else has come. */
  isWaiting: boolean;
}
export type Stage = "waiting" | "coming";

const [FIRST_MS, AGAIN_MS] = [1000, 400];
export const lastsMs = ({ isFirst }: Arrival): number => (isFirst ? FIRST_MS : AGAIN_MS);

/** What has begun is not played again, also when the map was built anew in between. */
const begun = new WeakSet<Arrival>();

/**
 * Each arrival is played once, as long as it stays the same object. null: the map simply stands.
 * canPlay: the small ring can be seen, and a place on the map has the ring that it shows. If a place only gets one later, the window has long been open and nothing moves any more.
 */
export function useArrival(arrival: Arrival | null, canPlay: boolean, host: RefObject<HTMLElement | null>): Stage | null {
  const [over, setOver] = useState<Arrival | null>(() => (arrival && begun.has(arrival) ? arrival : null));
  const isOver = arrival === null || over === arrival;
  if (!isOver && !canPlay && !arrival.isWaiting) setOver(arrival);
  const stage = isOver || !canPlay ? null : arrival.isWaiting ? "waiting" : "coming";
  const before = useRef<{ arrival: Arrival | null; stage: Stage | null }>({ arrival: null, stage: null });
  useLayoutEffect(() => {
    const last = before.current;
    before.current = { arrival, stage };
    // One that waited goes on from its first frame. Any other that comes while the map is still on its way begins from the start.
    if (stage && last.stage && last.arrival !== arrival && !(last.stage === "waiting" && stage === "coming")) startAnew(host.current);
  }, [arrival, stage, host]);
  useEffect(() => {
    if (!arrival || stage !== "coming") return undefined;
    begun.add(arrival);
    // What moves stands still by then. The mark is taken away, so that what is drawn later doesn't wait for its turn again.
    const end = setTimeout(() => setOver(arrival), lastsMs(arrival) + 100);
    return () => clearTimeout(end);
  }, [arrival, stage]);
  return stage;
}

/** CSS starts an animation again only after it was gone for a moment, and has to be asked for its styles in that moment. */
function startAnew(town: HTMLElement | null): void {
  const stage = town?.getAttribute("data-arriving");
  if (!town || !stage) return;
  town.removeAttribute("data-arriving");
  town.getBoundingClientRect();
  town.setAttribute("data-arriving", stage);
}

/** From where a ring that lies at a place comes: as far away, as large and as upright as the small one */
export function flightOf({ x, y, R: before }: RingAt, spot: { x: number; y: number }, R: number): CSSProperties {
  const size = before / R;
  return { transformOrigin: `${spot.x}px ${spot.y}px`, "--away": `${x - spot.x}px ${y - spot.y}px`, "--size": `${size} ${size / FLAT}` } as CSSProperties;
}
