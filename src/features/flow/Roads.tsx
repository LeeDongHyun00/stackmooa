import { type MapLayout, type PlacedRoad } from "./layout.ts";
import { at, pathOf } from "./geometry.ts";
import { lineHeight } from "./labels.ts";
import type { RoadContent, RoadLook } from "./roads.ts";
import { isMoving, signShapes } from "./signs.ts";
import { BEAD } from "./beads.ts";

const DEGREES = 180 / Math.PI;
/** Roads are laid in this order: trouble is never covered, and a doubtful road never covers a certain one. */
const DEPTH: RoadLook[] = ["unsure", "blind", "plain", "slow", "failing"];
const EDGE = 2.6;
const FADE_POINTS = 11;
/** Points on a road are 4 px apart. */
const SAME_PIECE = 5;

export type Laid = PlacedRoad & { content: RoadContent };
interface RoadsProps { map: MapLayout; roads: Laid[]; /** Weakened while another place or road is pointed at */ isFar: (road: string) => boolean }

/** Index of the point where a road leaves the piece it shares with the healthy ones. The colour of trouble starts there. */
function ownStart(road: Laid, roads: Laid[], roadWidth: number): number {
  const others = roads.filter((one) => one !== road && one.from === road.from && !["slow", "failing"].includes(one.content.look));
  return Math.max(0, road.points.findIndex(([x, y]) => !others.some((one) => one.points.some(([a, b]) => Math.hypot(x - a, y - b) < roadWidth * 0.45))));
}

function Trouble({ road, roads, width }: { road: Laid; roads: Laid[]; width: number }) {
  const from = ownStart(road, roads, width);
  const own = road.points.slice(from);
  const look = road.content.look;
  if (from === 0) return <path className="road-bed" data-look={look} d={pathOf(own)} strokeWidth={width} />;
  const id = `fade ${road.id}`.replaceAll(/[^\w]/g, "-");
  const [[x1, y1], [x2, y2]] = [at(own, 0), at(own, Math.min(own.length - 1, FADE_POINTS))];
  return (
    <>
      <linearGradient id={id} gradientUnits="userSpaceOnUse" x1={x1} y1={y1} x2={x2} y2={y2} className="road-fade" data-look={look}><stop offset={0} stopOpacity={0} /><stop offset={1} /></linearGradient>
      <path className="road-bed" data-look={look} d={pathOf(own)} strokeWidth={width} stroke={`url(#${id})`} strokeLinecap="butt" />
    </>
  );
}

/** Grounds, roads and signs as one picture. Everything it says is also said by the buttons on top of it. */
export function RoadPicture({ map, roads, isFar }: RoadsProps) {
  const { width, height, roadWidth, shared } = map;
  const laid = roads.toSorted((a, b) => DEPTH.indexOf(a.content.look) - DEPTH.indexOf(b.content.look));
  const sure = laid.filter((one) => one.content.look !== "unsure");
  // Something goes along the shared piece only if it goes on along one of its roads.
  const sharing = shared ? roads.filter((one) => isMoving(one.content.sign) && one.points.some(([x, y]) => Math.hypot(x - shared.x, y - shared.y) < SAME_PIECE)) : [];
  return (
    <svg className="flow-picture" viewBox={`0 0 ${width} ${height}`} width={width} height={height} aria-hidden="true">
      {map.groups.map(({ id, left, top, right, bottom }) => <rect key={id} className="flow-area" x={left} y={top} width={right - left} height={bottom - top} rx={28} />)}
      {laid.filter((one) => one.content.look === "unsure").map(({ id, points }) => (
        <g key={id} className="road-unsure"><path className="road-dashes" d={pathOf(points)} strokeWidth={roadWidth} /><path className="road-inside" d={pathOf(points)} strokeWidth={roadWidth - 3.4} /></g>
      ))}
      <g className="road-under">{sure.map(({ id, points }) => <path key={id} d={pathOf(points)} strokeWidth={roadWidth + EDGE} />)}</g>
      {sure.map(({ id, points, content }) => <path key={id} className="road-bed" data-look={content.look === "blind" ? "blind" : "plain"} d={pathOf(points)} strokeWidth={roadWidth} />)}
      {sure.filter((one) => one.content.look === "failing" || one.content.look === "slow").map((one) => <Trouble key={one.id} road={one} roads={roads} width={roadWidth} />)}
      {shared && sharing.length > 0 && (
        <g className="road-sign" data-shared="true" data-far={sharing.every((one) => isFar(one.id))} transform={`translate(${shared.x.toFixed(1)} ${shared.y.toFixed(1)}) rotate(${(shared.angle * DEGREES).toFixed(1)})`}>
          {signShapes("ok", shared.length).map(({ role, d }) => <path key={d} className={role} d={d} />)}
        </g>
      )}
      {roads.map(({ id, sign, content }) => sign && content.sign && (
        <g key={id} className="road-sign" data-sign={content.sign} data-far={isFar(id)} data-loud={content.isLoud} transform={`translate(${sign.x.toFixed(1)} ${sign.y.toFixed(1)}) rotate(${content.sign === "unknown" ? 0 : (sign.angle * DEGREES).toFixed(1)})`}>
          {signShapes(content.sign, sign.length).map(({ role, d }) => <path key={d} className={role} d={d} />)}
        </g>
      ))}
    </svg>
  );
}

/** The dots on the signs. Their places come from useBeads. */
export function Beads({ roads, isFar }: Omit<RoadsProps, "map">) {
  return roads.map(({ id, sign, content }) => sign && isMoving(content.sign) && (
    <span key={id} className="bead-way" data-far={isFar(id)} aria-hidden="true" style={{ left: sign.x, top: sign.y, transform: `rotate(${sign.angle.toFixed(3)}rad)` }}>
      <i className="bead" data-kind={content.sign} data-length={sign.length} data-road={id} style={{ width: BEAD, height: BEAD, left: -BEAD / 2, top: -BEAD / 2 }} />
    </span>
  ));
}

export function RoadLabels({ map: { fonts }, roads, isFar }: RoadsProps) {
  return roads.flatMap(({ id, labels, content }) => labels.map(({ lines, align, left, top, right }, part) => (
    // The width is an estimate that never falls short, so the words stand where the layout put them.
    <span key={`${id} ${part}`} className="road-label" data-road={id} data-align={align} data-far={isFar(id)} data-tone={content.sign === "failing" || content.sign === "slow" ? content.sign : "plain"} aria-hidden="true" style={{ left, top, width: right - left }}>
      {lines.map((line, i) => <span key={i} data-loud={line.isLoud} style={{ fontSize: line.isLoud ? fonts.loud : fonts.amount, lineHeight: `${lineHeight(line, fonts)}px` }}>{line.text}</span>)}
    </span>
  )));
}

