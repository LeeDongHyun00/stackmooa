// How the map comes: the small ring from the corner lies down and becomes the ring of its place, the other rings come out of it, things rise and roads run.
// What moves and when stands in arrival.css. Here is only where the rings start, and for how long the map is on its way.

import { type CSSProperties, useEffect, useState } from "react";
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

/**
 * Each arrival is played once, as long as it stays the same object. null: the map simply stands.
 * hasRing: a place on the map has the ring that the small one shows. If it only gets one later, the window has long been open and nothing moves any more.
 */
export function useArrival(arrival: Arrival | null, hasRing: boolean): Stage | null {
  const [over, setOver] = useState<Arrival | null>(null);
  const isOver = arrival === null || over === arrival;
  if (!isOver && !hasRing && !arrival.isWaiting) setOver(arrival);
  useEffect(() => {
    if (isOver || arrival.isWaiting) return undefined;
    // What moves stands still by then. The mark is taken away, so that what is drawn later doesn't wait for its turn again.
    const end = setTimeout(() => setOver(arrival), lastsMs(arrival) + 100);
    return () => clearTimeout(end);
  }, [arrival, isOver]);
  if (isOver || !hasRing) return null;
  return arrival.isWaiting ? "waiting" : "coming";
}

/** From where a ring that lies at a place comes: as far away, as large and as upright as the small one */
export function flightOf({ x, y, R: before }: RingAt, spot: { x: number; y: number }, R: number): CSSProperties {
  const size = before / R;
  return { transformOrigin: `${spot.x}px ${spot.y}px`, "--away": `${x - spot.x}px ${y - spot.y}px`, "--size": `${size} ${size / FLAT}` } as CSSProperties;
}
