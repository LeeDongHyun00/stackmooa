// The arrows of a road: the request goes, turns at the far end and comes back as the answer.

import type { Point } from "../flow/geometry.ts";
import { LANE, type SignKind, signShapes, TURN } from "../flow/signs.ts";
import { FLAT, ground } from "./path.ts";

/** Half the length of a sign and half the way between its two lanes, in radii of a ring. Upright roads are pressed flat, so there it is longer. */
const LEVEL = { half: 0.38, lane: 0.135 };
const LEVEL_ODD = { half: 0.46, lane: 0.15 };
const UPRIGHT = { half: 0.62, lane: 0.085 };
/** A shorter piece of road has no room for a sign. */
const SHORTEST = 0.5;
const CROSS = 6;

interface TripProps {
  /** The road it speaks of */
  road: string | null;
  kind: SignKind;
  /** The piece of road it stands on, on the screen */
  piece: readonly [Point, Point];
  R: number;
  paint: "failing" | "slow" | null;
  /** A new minute was read: the arrows run once. */
  isRunning: boolean;
  /** Its road was only a guess until now, so it comes after the road. */
  isNew: boolean;
}

export function Trip({ road, kind, piece, R, paint, isRunning, isNew }: TripProps) {
  const [[ax, ay], [bx, by]] = [ground(piece[0]), ground(piece[1])];
  const length = Math.hypot(bx - ax, by - ay);
  if (length < SHORTEST * R) return null;
  const [x, y] = [(ax + bx) / 2, (ay + by) / 2];
  if (kind === "unknown") {
    const size = Math.max(14, Math.min(20, R * 0.24)) / 14;
    return <g className="town-trip" data-road={road} data-kind="unknown" data-risen={isNew} transform={`translate(${x} ${y * FLAT}) scale(${size})`}>{signShapes(kind, 0).map(({ d }) => <path key={d} d={d} />)}</g>;
  }
  const isUpright = Math.abs(by - ay) > Math.abs(bx - ax);
  const shape = isUpright ? UPRIGHT : kind === "ok" ? LEVEL : LEVEL_ODD;
  const scale = (shape.lane * R) / LANE;
  const long = (2 * Math.min(shape.half * R, length * 0.42)) / scale;
  const angle = Math.atan2(by - ay, bx - ax);
  const strokes = signShapes(kind, long);
  // The cross stands upright like a letter, so it isn't pressed flat with the road.
  const [u, v] = [(-TURN / 2 + 0.9) * scale, LANE * scale];
  const cross = kind === "failing" ? [x + Math.cos(angle) * u - Math.sin(angle) * v, (y + Math.sin(angle) * u + Math.cos(angle) * v) * FLAT] : null;
  return (
    <g className="town-trip" data-road={road} data-kind={kind} data-paint={paint} data-running={isRunning} data-risen={isNew}>
      <g transform={`scale(1 ${FLAT}) translate(${x} ${y}) rotate(${(angle * 180) / Math.PI}) scale(${scale})`}>
        {strokes.filter(({ role }) => role !== "back cross").map(({ d, role }) => <path key={d} className={role} d={d} />)}
      </g>
      {cross && <path className="cross" d={`M${cross[0]! - CROSS} ${cross[1]! - CROSS}l${2 * CROSS} ${2 * CROSS}m0 ${-2 * CROSS}l${-2 * CROSS} ${2 * CROSS}`} />}
    </g>
  );
}
