import { type CSSProperties, memo } from "react";
import type { CountedHour } from "../../../docs/stage1/contracts/screen.ts";
import type { Plate } from "./content.ts";
import { FLAT } from "./path.ts";
import { radiiOf, shapesOf, ticksOf } from "./ring.ts";

interface RingProps {
  x: number;
  y: number;
  R: number;
  /** Undefined where requests are not counted: then a plain rim says that there is nothing to count. */
  hour: CountedHour | undefined;
  plate: Plate;
  /** It can't be read now, so what is missing at the end is lost. */
  isUnread: boolean;
  /** Up to when it had been read before. What came later draws itself once. */
  readBefore: number | undefined;
}

/** The last hour of one place, lying around its thing */
export const Ring = memo(function Ring({ x, y, R, hour, plate, isUnread, readBefore }: RingProps) {
  const ticks = hour ? ticksOf(hour, isUnread) : [];
  const width = Math.max(1.6, Math.min(3, R * 0.032));
  return (
    <g className="town-ring" data-plate={plate} transform={`translate(${x} ${y}) scale(1 ${FLAT})`}>
      {/* Whole: not counted. In pieces: it can't be read. Dotted: counted, and its first hour is on the way. */}
      {ticks.length === 0
        ? <circle className="rim" data-kind={isUnread ? "lost" : hour ? "wait" : "none"} r={radiiOf(R).middle} strokeWidth={width} />
        : ticks.map((tick) => (
          <g key={tick.time} className="town-tick" data-kind={tick.kind} data-new={readBefore !== undefined && tick.until > readBefore} style={{ "--age": tick.age } as CSSProperties}>
            {shapesOf(tick, R).map(({ kind, d, width }) => <path key={kind} className={kind} d={d} strokeWidth={width || undefined} />)}
          </g>
        ))}
    </g>
  );
});
