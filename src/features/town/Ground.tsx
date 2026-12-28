// What lies on the ground: the fields of the providers, the roads with their plates, and what may not exist.

import { type CSSProperties, memo, useId } from "react";
import type { TownPlaceContent, TownRoadContent } from "./content.ts";
import { edgesOf, FLAT, ground, pathThrough, PLAZA, ROAD } from "./path.ts";
import type { Field, Spot, TownPlan } from "./plan.ts";

const FIELD_ROUND = 22;
/** Depth of the clay, in radii */
const CLIFF = 0.045;
const BEND = 0.75;

interface GroundProps { plan: TownPlan; /** Roads whose own piece shows their trouble */ painted: ReadonlySet<string>; places: Map<string, TownPlaceContent>; roads: Map<string, TownRoadContent>; /** Places that have just become certain, and when their turn is */ risen: ReadonlyMap<string, number> }

function FieldPicture({ field: { left, right, top, bottom, wing } }: { field: Field }) {
  return (
    <g className="town-field">
      {wing && <rect x={wing.left} y={top} width={left - wing.left + 2 * FIELD_ROUND} height={wing.bottom - top} rx={FIELD_ROUND} />}
      <rect x={left} y={top} width={right - left} height={bottom - top} rx={FIELD_ROUND} />
    </g>
  );
}

/** One see-through shape with a dotted edge, however many roads meet in it */
function Maybe({ spots, roads, firm, R }: { spots: Spot[]; roads: TownPlan["roads"]; /** What is certain, as paths. No dots stand along it. */ firm: string[]; R: number }) {
  const id = useId();
  const width = ROAD * R;
  if (spots.length + roads.length === 0) return null;
  const inside = (less: number, tone: string) => (
    <>
      {roads.map((one) => <path key={one.id} d={pathThrough(one.line.map(ground), BEND * R)} fill="none" stroke={tone} strokeWidth={width - less} strokeLinejoin="round" />)}
      {spots.map(({ id: key, x, y }) => <circle key={key} cx={x} cy={y / FLAT} r={PLAZA * R - less / 2} fill={tone} />)}
    </>
  );
  return (
    <g className="town-maybe">
      <mask id={id} maskUnits="userSpaceOnUse" x="0" y="0" width="100%" height="200%">
        <rect width="100%" height="200%" fill="#fff" />{inside(2.4, "#000")}
        {firm.map((d) => <path key={d} d={d} fill="none" stroke="#000" strokeWidth={width + 6} />)}
      </mask>
      <g className="town-maybe-fill">{inside(0, "currentColor")}</g>
      <g className="town-maybe-edge" mask={`url(#${id})`}>
        {roads.flatMap((one) => edgesOf(one.line.map(ground), width, BEND * R, PLAZA * R).map((d, i) => <path key={`${one.id} ${i}`} d={d} />))}
        {spots.map(({ id: key, x, y }) => <circle key={key} cx={x} cy={y / FLAT} r={PLAZA * R} />)}
      </g>
    </g>
  );
}

/** Roads and plates are one piece of clay: first its foot, then its edge, then its top. */
export const Ground = memo(function Ground({ plan: { R, spots, roads, fields }, painted, places, roads: contents, risen }: GroundProps) {
  const width = ROAD * R;
  const isSure = ({ id }: { id: string }): boolean => contents.get(id)?.look !== "unsure";
  const isThere = ({ id }: Spot): boolean => places.get(id)?.isUnsure === false;
  const firm = roads.filter(isSure).map(({ id, line, own, from, to }) => ({ id, isNew: risen.has(from) || risen.has(to), d: pathThrough(line.map(ground), BEND * R), own: pathThrough(own.map(ground), BEND * R), paint: painted.has(id) ? contents.get(id)?.paint ?? null : null }));
  const layer = (name: string, more: number) => (
    <>
      {firm.map(({ id, d, isNew }) => <path key={id} className={`town-road ${name}`} data-risen={isNew} pathLength={1} d={d} strokeWidth={width + 2 * more} />)}
      {name === "top" && firm.filter(({ paint, own }) => paint && own).map(({ id, own, paint }) => <path key={`own ${id}`} className="town-road paint" data-paint={paint} d={own} strokeWidth={width + 2 * more} />)}
      {spots.filter(isThere).map(({ id, x, y }) => <circle key={id} className={`town-plate ${name}`} data-plate={places.get(id)?.plate} data-risen={risen.has(id)} style={{ "--turn": risen.get(id) ?? 0 } as CSSProperties} cx={x} cy={y / FLAT} r={PLAZA * R + more} />)}
    </>
  );
  // What has just become certain keeps its dots until its own clay covers them.
  const [newSpots, newRoads] = [spots.filter(({ id }) => risen.has(id)), roads.filter(({ from, to }) => risen.has(from) || risen.has(to))];
  return (
    <>
      {fields.map((one) => <FieldPicture key={one.id} field={one} />)}
      <g transform={`scale(1 ${FLAT})`}><Maybe spots={spots.filter((one) => !isThere(one))} roads={roads.filter((one) => !isSure(one))} firm={firm.map(({ d }) => d)} R={R} /></g>
      {newSpots.length > 0 && <g className="town-leaving" transform={`scale(1 ${FLAT})`}><Maybe spots={newSpots} roads={newRoads} firm={[]} R={R} /></g>}
      <g transform={`translate(0 ${CLIFF * R}) scale(1 ${FLAT})`}>{layer("foot", 1.2)}</g>
      <g transform={`scale(1 ${FLAT})`}>{layer("edge", 0.8)}</g>
      <g transform={`scale(1 ${FLAT})`}>{layer("top", -0.6)}</g>
    </>
  );
});
